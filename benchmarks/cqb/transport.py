"""Replay the sealed Boolean inputs through a real read-only Compoto MCP process."""
from collections import Counter
import datetime as dt
from pathlib import Path
import hashlib
import json
import os
import platform
import sqlite3
import subprocess
import sys
import tempfile


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def replay(source, executable, output):
    if not __debug__:
        raise RuntimeError("Enable Python assertions")
    home = Path(__file__).resolve().parent
    frozen = json.loads((home / "freeze.json").read_bytes())
    predictions = home / "results/results.jsonl"
    metadata = json.loads((home / "results/sealed.json").read_bytes())
    assert sha(source) == frozen["inputs"]["sha256"] == metadata["inputSha256"]
    assert sha(predictions) == metadata["outputSha256"]
    requests = [json.loads(row) for row in source.read_bytes().splitlines()]
    assert len(requests) == frozen["inputs"]["rows"]
    calls = [
        dict(jsonrpc="2.0", method="initialize", id=1, params=dict(
            protocolVersion="2025-06-18", capabilities={}, clientInfo={"name":"cqb","version":"1"})),
        dict(jsonrpc="2.0", method="notifications/initialized"),
    ]
    for row in requests:
        calls.append(dict(jsonrpc="2.0", method="tools/call", id=row["id"],
                          params=dict(name="equivalence", arguments=row["request"])))
    lines = [(json.dumps(msg, separators=(",", ":"))+"\n").encode() for msg in calls]
    assert max(map(len, lines)) <= 16384
    stream = b"".join(lines)
    output.mkdir(exist_ok=False)
    exe = executable.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "synthetic.db"
        db = sqlite3.connect(path)
        try:
            db.executescript("""
                CREATE TABLE schema_migrations(version INTEGER);
                INSERT INTO schema_migrations VALUES (2);
                CREATE TABLE projects(id TEXT PRIMARY KEY,path TEXT);
            """)
            root = str(Path(tmp).resolve())
            if os.name == "nt":
                root = chr(92)*2 + "?" + chr(92) + root
            db.execute("INSERT INTO projects VALUES ('demo',?)", (root,))
            db.commit()
        finally:
            db.close()
        original = sha(path)
        flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        run = subprocess.run([str(exe), "mcp", str(path), tmp], cwd=tmp, input=stream,
                             capture_output=True, timeout=120, creationflags=flags)
        (output / "stderr.log").write_bytes(run.stderr)
        (output / "responses.jsonl").write_bytes(run.stdout)
        assert run.returncode == 0 and not run.stderr and original == sha(path)
    init, *responses = map(json.loads, run.stdout.splitlines())
    assert init["id"] == 1 and init["result"]["protocolVersion"] == "2025-06-18"
    version = init["result"]["serverInfo"]["version"]
    expected = (json.loads(line) for line in predictions.read_bytes().splitlines())
    outcomes = Counter()
    for row, response, reference in zip(requests, responses, expected, strict=True):
        assert response["id"] == row["id"] and response["result"]["isError"] is False
        got = response["result"]["structuredContent"]
        assert got["engine"] == version and got["canClose"] is False and got["history"] is None
        assert got["requestLimits"]["bytes"] == 16384
        for key in ["analyzer", "rules", "model", "sourceBlake3", "rulesBlake3", "budget", "result"]:
            assert got[key] == reference[key], (row["id"],key)
        verdict = got["result"]["status"]
        outcomes[verdict] += 1
        if verdict == "unknown":
            assert got.get("review") is None and "truth" not in got["result"]
            continue
        assert got["assignments"] == reference["assignments"]
        review = got["review"]
        assert not review["canClose"] and not review["actualRepairVerified"]
        if verdict == "not_equivalent":
            # Independently replay every completion of the reduced witness.
            reduced = review["reducedCounterexample"]
            a, b = [int.from_bytes(bytes.fromhex(t), "little") for t in got["result"]["truth"][:2]]
            total = 0
            for i in range(got["assignments"]):
                values = {k: bool(i & (1 << j)) for j,k in enumerate(got["result"]["variables"])}
                if reduced["values"].items() <= values.items():
                    assert bool(a & (1<<i)) == reduced["before"] != reduced["after"] == bool(b & (1<<i))
                    total += 1
            assert total == reduced["completions"] > 0
    report = dict(platform=platform.platform(), python=platform.python_version(),
                  utc=dt.datetime.now(dt.timezone.utc).isoformat(), engine=version,
                  executableSha256=sha(exe), streamSha256=hashlib.sha256(stream).hexdigest(),
                  originalSha256=sha(source), referenceSha256=sha(predictions),
                  responsesSha256=sha(output/"responses.jsonl"), outcomes=outcomes,
                  exitCode=run.returncode, unchanged=True)
    (output/"transport.json").write_bytes((json.dumps(report, indent=2)+"\n").encode())
    print(json.dumps(report))


if __name__ == "__main__":
    replay(*map(Path, sys.argv[1:]))
