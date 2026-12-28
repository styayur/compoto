"""Reject incomplete CCB records. Preserve the input series without modification."""
from pathlib import Path
import hashlib
import json
import math
import sys


def percentiles(sample, key):
    values = sorted(row[key] for row in sample)
    return [values[math.ceil(len(values)*p/100)-1] for p in (50,95,99)]


def summarize(folder, mode):
    if mode not in {"matrix","soak","quick"} or not __debug__:
        raise RuntimeError("Invalid collection mode or Python assertions disabled")
    document = dict(mode=mode, sizes={}, gatesMeasured=mode!="quick")
    for n in ([10_000] if mode=="soak" else [1_000,10_000,100_000]):
        raw = (folder / f"{mode}-{n}.jsonl").read_bytes()
        rows = list(map(json.loads,raw.splitlines()))
        assert rows and rows[0]["snapshotChecked"]
        checks = 0
        rule = 0
        last = 0
        sizes = dict(cold=0,one=1,percent=n//100,quarter=n//4,full=n,rule=0)
        for i,row in enumerate(rows,1):
            assert row["n"]==n and row["revision"]==i and row["mode"]==mode
            assert row["equal"] is True and row["graphNs"]>0 and row["oracleNs"]>0
            assert row["peakWorkingSet"]>0 and row["diskBytes"]==24+33*n
            assert row["elapsedActiveMs"]>=last
            last = row["elapsedActiveMs"]
            k = row["label"]
            rule += k=="rule"
            assert row["rule"]==rule and row["changed"]==sizes[k]
            assert row["recomputed"]+row["reused"]==n and row["changed"]<=row["recomputed"]<=n
            if k in {"cold","full","rule"}:
                assert row["reused"]==0
            if i%120==0:
                assert row["snapshotChecked"]
            checks += row["snapshotChecked"]
        if mode=="soak":
            assert len(rows)>=16_000 and last>=86_400_000 and rule>=33 and checks>=134
        else:
            assert len(rows)==6*(100 if mode=="matrix" else 2)
        cells = {}
        for k in sizes:
            sample = [r for r in rows if r["label"]==k]
            if mode=="soak" and k in {"full","cold"}:
                continue
            assert len(sample)>0
            if mode!="soak":
                assert len(sample)==(100 if mode=="matrix" else 2)
            cells[k] = dict(count=len(sample), graphNs=percentiles(sample,"graphNs"),
                            oracleNs=percentiles(sample,"oracleNs"),
                            reuse=sum(r["reused"] for r in sample)/(n*len(sample)),
                            peakWorkingSet=max(r["peakWorkingSet"] for r in sample),
                            diskBytes=max(r["diskBytes"] for r in sample))
        faster = cells["one"]["graphNs"][1]<cells["one"]["oracleNs"][1]
        document["sizes"][n] = dict(samples=len(rows), snapshotChecks=checks, activeMs=last,
            allEqual=True, singleFasterP95=faster, cells=cells, sha256=hashlib.sha256(raw).hexdigest())
    with (folder/f"{mode}-summary.json").open("x",encoding="utf8",newline="\n") as out:
        print(json.dumps(document,indent=2),file=out)
    for n,s in document["sizes"].items():
        print(n,s["samples"],s["activeMs"],s["snapshotChecks"],s["cells"]["one"])
    if mode!="quick" and not all(s["singleFasterP95"] for s in document["sizes"].values()):
        raise SystemExit(1)


if __name__=="__main__":
    summarize(Path(sys.argv[1]),sys.argv[2])
