"""Only prediction data enters the Rust example. Preserve the result digest before scoring."""
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def execute(source, binary, out):
    if not __debug__:
        raise RuntimeError("Python checks disabled")
    freeze=json.loads(Path(__file__).with_name("freeze.json").read_bytes())
    assert digest(source)==freeze["inputs"]["sha256"]
    out.mkdir(parents=True,exist_ok=False)
    prediction=out/"predictions.jsonl"
    extra={} if sys.platform!="win32" else {"creationflags":subprocess.CREATE_NO_WINDOW}
    start=time.perf_counter_ns()
    with source.open("rb") as inp, prediction.open("xb") as stdout, (out/"run.log").open("xb") as log:
        child=subprocess.run([str(binary.resolve())],cwd=out,stdin=inp,stdout=stdout,stderr=log,
                             timeout=60,check=True,**extra)
    elapsed=time.perf_counter_ns()-start
    assert len(prediction.read_bytes().splitlines())==freeze["inputs"]["rows"]
    def command(*args):
        return subprocess.check_output(args,text=True).strip()
    meta=dict(commit=command("git","rev-parse","HEAD"),profile="dev opt-level=2 debug=0",
              rust=command("rustc","-Vv"),cargo=command("cargo","-V"),compiler=platform.python_compiler(),
              cpu=platform.processor(),platform=platform.platform(),python=platform.python_version(),
              inputSha256=digest(source),exeSha256=digest(binary),outputSha256=digest(prediction),
              elapsedNs=elapsed,returncode=child.returncode)
    (out/"sealed.json").write_bytes((json.dumps(meta,indent=2)+"\n").encode())
    print(meta["commit"],meta["outputSha256"],elapsed)


if __name__=="__main__":
    execute(*map(Path,sys.argv[1:]))
