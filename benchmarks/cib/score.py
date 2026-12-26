"""Join only after the immutable prediction record is published."""
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import sys


def load(path, record):
    raw = path.read_bytes()
    assert sha256(raw).hexdigest() == record["sha256"]
    rows = list(map(json.loads, raw.splitlines()))
    assert len(rows) == record["rows"]
    return rows


def metrics(rows):
    results = {}
    for name in ("exact", "legacy", "proposal"):
        tp = fp = positive = 0
        for pred, label in rows:
            link = pred["decision"]["index"] if name == "proposal" else pred[name]
            truth = label["target"]
            positive += truth is not None
            tp += link is not None and link == truth
            fp += link is not None and link != truth
        attempts, links = len(rows), tp + fp
        assert positive and attempts and links
        results[name] = dict(attempts=attempts, positives=positive, proposed=links, correct=tp,
                             falseLinks=fp, misses=positive-tp, rejected=attempts-links,
                             precision=tp/links, recall=tp/positive, falseProposalRate=fp/links,
                             rejectionRate=(attempts-links)/attempts)
    return results


def main(data, output, record):
    if not __debug__:
        raise RuntimeError("Python checks must be enabled")
    freeze = json.loads(Path(__file__).with_name("freeze.json").read_bytes())["files"]
    inputs, labels = (load(data/(k+".jsonl"), freeze[k]) for k in ("inputs","labels"))
    frozen = record.read_bytes()
    assert (output / "predictions.json").read_bytes() == frozen
    meta = json.loads(frozen)
    assert meta["inputs"] == freeze["inputs"]["sha256"]
    assert [r["factor"] for r in meta["runs"]] == [1,10,100]
    estimates = []
    base = []
    for r in meta["runs"]:
        rows = load(output / f"predictions-{r['factor']}.jsonl", r)
        assert len(rows) == r["factor"] * len(inputs)
        times = [row.pop("timeNs") for row in rows]
        if not base:
            base = rows
        assert rows == base * r["factor"]
        measurements = {}
        for key in times[0]:
            values = sorted(t[key] for t in times)
            measurements[key] = [values[math.ceil(p*len(values)/100)-1] for p in (50,95,99)]
        estimates.append(dict(factor=r["factor"], p50p95p99Ns=measurements))
    by_id = {label["id"]: label for label in labels}
    assert len(by_id) == len(base) == len({x["id"] for x in base}) == 388
    joined = []
    for row, source in zip(base, inputs, strict=True):
        assert row["id"] == source["id"]
        label = by_id[row["id"]]
        d = row["decision"]
        assert d["state"] in {"verified","candidate","unknown","ambiguous","conflict"}
        assert (d["index"] is not None) == (d["state"] in {"candidate","verified"})
        for idx in (d["index"], row["exact"], row["legacy"], label["target"]):
            assert idx is None or type(idx) is int and 0 <= idx < len(source["current"])
        joined.append((row,label))
    pooled = metrics(joined)
    strata = {key:metrics([(x,y) for x,y in joined if y["stratum"] == key])
              for key in ("history","synthetic")}
    false_verified = sum(x["decision"]["state"] == "verified" and
                         x["decision"]["index"] != y["target"] for x,y in joined)
    transfers = sum(x["decision"]["inheritDisposition"] for x in base)
    states = Counter(x["decision"]["state"] for x in base)
    better = all(pooled["proposal"]["recall"] > pooled[other]["recall"] and
                 pooled["proposal"]["precision"] >= pooled[other]["precision"]
                 for other in ("exact","legacy"))
    report = dict(pooled=pooled, strata=strata, states=states, incorrectVerified=false_verified,
                  dispositionTransfers=transfers, times=estimates, predictionRecord=sha256(frozen).hexdigest(),
                  passesPooledGate=better and transfers == 0 and false_verified == 0)
    with (output/"results.json").open("x",encoding="utf8",newline="\n") as file:
        print(json.dumps(report, indent=2),file=file)
    print(json.dumps(report))
    if not report["passesPooledGate"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
