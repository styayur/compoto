"""Run only the sealed-input workload. No expected labels and no solver."""
import hashlib
import json
from pathlib import Path
import platform
import subprocess as sp
import sys
import time


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(inputs, exe, out):
    if not __debug__:
        raise ValueError("enable assertions")
    out.mkdir(exist_ok=False)
    manifest=json.loads(Path(__file__).with_name("freeze.json").read_bytes())
    assert digest(inputs)==manifest["inputs"]["sha256"]
    records=[json.loads(row) for row in inputs.read_bytes().splitlines()]
    assert len(records)==manifest["inputs"]["rows"]==len({r["id"] for r in records})
    raw="".join(json.dumps(r["request"],sort_keys=True,separators=(",",":"),ensure_ascii=True)+"\n"
                for r in records).encode("ascii")
    start=time.perf_counter_ns()
    proc=sp.run([exe],input=raw,capture_output=True,timeout=120)
    elapsed=time.perf_counter_ns()-start
    path=out/"results.jsonl"
    path.write_bytes(proc.stdout)
    (out/"stderr.log").write_bytes(proc.stderr)
    assert proc.returncode==0 and len(proc.stdout.splitlines())==len(records)
    def cmd(*args):
        return sp.check_output(args,text=True).strip()
    sealed=dict(commit=cmd("git","rev-parse","HEAD"),inputSha256=digest(inputs),outputSha256=digest(path),
                streamSha256=hashlib.sha256(raw).hexdigest(),returncode=proc.returncode,
                exeSha256=digest(exe),elapsedNs=elapsed,profile="dev opt-level=2 debug=0",
                platform=platform.platform(),cpu=platform.processor(),python=platform.python_version(),
                rust=cmd("rustc","-Vv"),cargo=cmd("cargo","-V"))
    (out/"sealed.json").write_bytes((json.dumps(sealed,indent=2)+"\n").encode())
    print(sealed["commit"],sealed["inputSha256"],sealed["outputSha256"],elapsed)


if __name__=="__main__":
    run(*map(Path,sys.argv[1:]))
