"""Instrument clean DSW and Compoto archives for query-only p95 measurements."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile

REVISIONS = ("d440d861ba6a4500667776f8971378c9760cdb15", "169e7c257bd660874b837cb02440c78f31bcf7b6")
INSTRUMENT = """
        for sample in 0..10 {
            let query=std::time::Instant::now();
            let sampled=db.finding_page(
                &FindingFilters{scan_run_id:Some(run.id.clone()), ..Default::default()},
                0,100
            ).unwrap();
            println!("query_sample pass={pass} sample={sample} us={}",query.elapsed().as_micros());
            assert_eq!(serde_json::to_vec(&page).unwrap(),serde_json::to_vec(&sampled).unwrap());
        }
"""


def run(sha, report, output):
    dest = output / sha
    dest.mkdir(parents=True, exist_ok=False)
    archive = dest / "sources.tar"
    subprocess.run(["git", "archive", sha, "-o", archive], check=True)
    with tarfile.open(archive) as bundle:
        bundle.extractall(dest, filter="data")
    test = dest / "src-tauri/src/storage/streaming_tests.rs"
    source = test.read_text(encoding="utf-8")
    anchor = "        if let Some(old) = previous {"
    assert source.count(anchor) == 1
    test.write_text(source.replace(anchor, INSTRUMENT + anchor), encoding="utf-8")
    compiled = subprocess.run(
        ["cargo", "test", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
         "--lib", "--no-run", "--message-format=json", "-j", "2"],
        cwd=dest, stdout=subprocess.PIPE, text=True, check=True)
    executables = [r["executable"] for r in map(json.loads, compiled.stdout.splitlines())
                   if r.get("executable") and r["profile"]["test"]]
    assert len(executables) == 1
    command = [sys.executable, "scripts/benchmark-low-memory.py", executables[0], report,
               dest / "samples", "512"]
    subprocess.run(command, cwd=dest, check=True)
    raw = (dest / "samples/benchmark.log").read_text()
    samples = [int(line.rsplit("=", 1)[1]) for line in raw.splitlines() if line.startswith("query_sample ")]
    assert len(samples) == 20
    return {"revision": sha, "samples_us": samples, "p95_us": sorted(samples)[18]}


if __name__ == "__main__":
    report = Path(sys.argv[1]).resolve()
    assert os.name == "nt" and hashlib.sha256(report.read_bytes()).hexdigest() == (
        "957e705ede451b3411ea35473a4df3d4ec6c6dbfcab9120148fe1f9df2041175")
    output = Path(sys.argv[2]).resolve()
    results = [run(sha, report, output) for sha in REVISIONS]
    (output / "query.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    print(results)
    if results[1]["p95_us"] > results[0]["p95_us"] * 1.2:
        raise SystemExit("query regression")
