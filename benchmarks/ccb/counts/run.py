"""Windows x64 runner and independent per-revision reconstruction for ccb-counts."""
from collections import Counter
import csv
import ctypes as ct
from ctypes import wintypes
import hashlib
import json
from pathlib import Path
import platform
import subprocess as sp
import sys
import time


class Memory(ct.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (name, ct.c_size_t)
        for name in ["peak", "working", "pp", "p", "pnp", "np", "page", "peakpage"]
    ]


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def capture(exe, dest):
    assert sys.platform == "win32" and ct.sizeof(ct.c_void_p) == 8
    mem = Memory()
    mem.cb = ct.sizeof(mem)
    watch = ct.WinDLL("psapi", use_last_error=True).GetProcessMemoryInfo
    watch.argtypes = [wintypes.HANDLE, ct.POINTER(Memory), wintypes.DWORD]
    watch.restype = wintypes.BOOL
    start = time.perf_counter_ns()
    peak = 0
    with (dest/"raw.csv").open("xb") as stream, (dest/"stderr.log").open("xb") as log:
        with sp.Popen([exe], stdout=stream, stderr=log) as proc:
            while proc.poll() is None:
                if watch(int(proc._handle), ct.byref(mem), mem.cb):
                    peak = max(peak, mem.peak)
                if time.perf_counter_ns() - start > 600_000_000_000:
                    proc.kill()
                    raise TimeoutError("600 s")
                time.sleep(.01)
    assert proc.returncode == 0 and peak
    return dict(peakObservedWorkingSetBytes=peak, processNs=time.perf_counter_ns()-start)


def summarize(path):
    with path.open(encoding="ascii", newline="") as stream:
        rows = list(csv.DictReader(stream))
    assert len(rows) == 3*401
    samples = {}
    cursor = 0
    for n in (1000, 10000, 100000):
        current = [0]*n
        for rev in range(401):
            row = rows[cursor]
            cursor += 1
            name = ["load","one","local","wide","all"][(rev+99)//100]
            total = dict(load=n, one=1, local=n//100, wide=n//4, all=n)[name]
            assert (int(row["n"]), row["kind"], int(row["revision"]), int(row["changes"])) == (n, name, rev, total)
            assert row["equal"] == "true"
            for index in range(rev*11939, rev*11939+total*997, 997):
                k = index % n
                current[k] = ((k+k//7) if rev==0 else current[k]+1+(k+rev)%4)%5
            expected = Counter(current)
            assert all(expected[b] == int(row["b"+str(b)]) for b in range(5))
            cell = samples.setdefault(str(n)+"/"+name, {})
            for method in ("full", "direct", "sqlite", "dataflow"):
                cell.setdefault(method, []).append(int(row[method+"_ns"]))
    result = {}
    for key, cell in samples.items():
        result[key] = {}
        for method, values in cell.items():
            values.sort()
            assert len(values)==(1 if key.endswith("/load") else 100)
            result[key][method] = values[0] if len(values)==1 else {
                "p"+str(q):values[q-1] for q in (50,95,99)}
    return dict(checked=cursor, rawSha256=digest(path), timeUnit="nanoseconds", cells=result)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run without -O")
    exe, dest = map(Path,sys.argv[1:])
    dest.mkdir(exist_ok=False)
    def cmd(*args):
        return sp.check_output(args, text=True).strip()
    meta = dict(commit=cmd("git","rev-parse","HEAD"), exeSha256=digest(exe),
                exeBytes=exe.stat().st_size, platform=platform.platform(), cpu=platform.processor(),
                python=platform.python_version(), rust=cmd("rustc","-Vv"), cargo=cmd("cargo","-V"),
                lockSha256=digest(Path("Cargo.lock")), profile="dev opt-level=2 debug=0")
    meta.update(capture(exe,dest))
    meta.update(summarize(dest/"raw.csv"))
    (dest/"summary.json").write_text(json.dumps(meta,indent=2)+"\n",encoding="utf8")
    print("Verified", meta["checked"], "snapshots")
    for key,v in meta["cells"].items():
        if not key.endswith("/load"):
            print(key, {k: data["p95"] for k,data in v.items()})
