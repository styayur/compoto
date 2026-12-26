"""Run the frozen Windows x64 test binary against inputs alone. See PROTOCOL.md."""
import ctypes as ct
from ctypes import wintypes as wt
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess as sp
import sys
from time import perf_counter_ns


class Counters(ct.Structure):
    _fields_ = [("cb", wt.DWORD), ("faults", wt.DWORD)] + [
        (key, ct.c_size_t) for key in ("peak", "now", "p0", "p1", "p2", "p3", "p4", "p5")
    ]


def command(*args):
    return sp.check_output(args, encoding="utf8").strip()


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def main(input_file, output):
    if sys.platform != "win32" or ct.sizeof(ct.c_void_p) != 8 or not __debug__:
        raise RuntimeError("Use Windows x64 with Python checks enabled")
    source = Path(__file__).resolve().parent
    data = json.loads((source / "freeze.json").read_bytes())["files"]["inputs"]
    assert digest(input_file) == data["sha256"]
    assert not command("git", "status", "--porcelain", "--untracked-files=no")
    build = command("cargo", "test", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
                    "--lib", "--no-run", "--message-format=json")
    exe, = [Path(item["executable"]) for item in map(json.loads, build.splitlines())
            if item.get("executable") and item["profile"]["test"]]
    output.mkdir(parents=True, exist_ok=False)
    scratch = output / "isolated"
    scratch.mkdir()
    (scratch / "inputs.jsonl").write_bytes(input_file.read_bytes())
    meta = dict(commit=command("git","rev-parse","HEAD"), cpu=platform.processor(),
                platform=platform.platform(), python=platform.python_version(),
                rust=command("rustc","-Vv"), cargo=command("cargo","-V"),
                evaluator=digest(exe), buildProfile="test", inputs=digest(input_file),
                procedure="python benchmarks/cib/measure.py INPUTS_JSONL NEW_DIRECTORY",
                runs=[])
    args = ["--ignored", "--exact", "cib_eval::predict_frozen_cases", "--nocapture"]
    for factor in (1, 10, 100):
        dest = output / f"predictions-{factor}.jsonl"
        env = {k: os.environ[k] for k in ("SYSTEMROOT","PATH","TEMP","TMP")}
        env.update(CIB_INPUT="inputs.jsonl", CIB_OUTPUT=str(dest), CIB_SCALE=str(factor))
        start = perf_counter_ns()
        with sp.Popen([str(exe), *args], cwd=scratch, env=env, stdout=sp.PIPE,
                      stderr=sp.STDOUT, creationflags=sp.CREATE_NO_WINDOW) as p:
            try:
                log, _ = p.communicate(timeout=600)
            except sp.TimeoutExpired:
                p.kill()
                log, _ = p.communicate()
                (output / f"log-{factor}.txt").write_bytes(log)
                raise
            elapsed = perf_counter_ns() - start
            c = Counters(cb=ct.sizeof(Counters))
            if not ct.windll.psapi.GetProcessMemoryInfo(wt.HANDLE(int(p._handle)), ct.byref(c), c.cb):
                raise ct.WinError()
            (output / f"log-{factor}.txt").write_bytes(log)
            assert p.returncode == 0 and c.peak > 0
        n = factor * data["rows"]
        assert len(dest.read_bytes().splitlines()) == n
        assert f"evaluated={n}" in log.decode()
        meta["runs"].append(dict(factor=factor, rows=n, arguments=args, elapsedNs=elapsed,
                                 peakWorkingSetBytes=c.peak, sha256=digest(dest)))
        print(meta["runs"][-1], flush=True)
    with (output / "predictions.json").open("x", encoding="utf8", newline="\n") as file:
        print(json.dumps(meta, indent=2), file=file)


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
