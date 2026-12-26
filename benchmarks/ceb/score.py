"""Join sealed CEB outcomes against the independent, full recomputation."""
from collections import Counter
import json
from pathlib import Path
from run import digest
import sys


def score(data,run,sealed):
    if not __debug__:
        raise RuntimeError("Python checks disabled")
    freeze=json.loads(Path(__file__).with_name("freeze.json").read_bytes())
    meta=json.loads(sealed.read_bytes())
    assert sealed.read_bytes()==(run/"sealed.json").read_bytes()
    assert digest(run/"predictions.jsonl")==meta["outputSha256"]
    assert digest(data/"inputs.jsonl")==meta["inputSha256"]==freeze["inputs"]["sha256"]
    assert digest(data/"labels.jsonl")==freeze["labels"]["sha256"]
    def rows(name):
        return list(map(json.loads,name.read_bytes().splitlines()))
    inputs=rows(data/"inputs.jsonl")
    labels=rows(data/"labels.jsonl")
    predictions=rows(run/"predictions.jsonl")
    assert len(inputs)==len(labels)==len(predictions)==len({r["id"] for r in inputs})==360
    outcomes=Counter()
    discrepancies=[]
    derived=traced=wrong_negative=lost_unknown=required=filled=0
    for inp,expected,actual in zip(inputs,labels,predictions,strict=True):
        assert inp["id"]==expected["id"]==actual["id"]
        assert len(actual["decisions"])==len(expected["decisions"])==len(inp["withdraw"])+1
        required+=expected["decisions"][0]["required"]
        filled+=expected["decisions"][0]["filled"]
        ids={r["id"] for r in inp["facts"]}
        for i,(truth,pred) in enumerate(zip(expected["decisions"],actual["decisions"],strict=True)):
            outcomes[pred["state"]]+=1
            wrong_negative+=pred["state"]=="verified_local_negative" and pred["state"]!=truth["state"]
            lost_unknown+=truth["state"]=="unknown" and pred["state"]!="unknown"
            if pred!=truth:
                discrepancies.append(dict(id=inp["id"],step=i,predicted=pred,expected=truth))
            if pred["state"]!="unknown":
                derived+=1
                cited=set(pred["provenance"])
                valid=ids-set(inp["withdraw"][:i])
                traced+=bool(cited) and cited<=valid and pred["provenance"]==truth["provenance"]
    assert set(outcomes)=={"unknown","observed","contradicted","verified_local_negative"}
    assert required and derived and outcomes["verified_local_negative"]
    result=dict(cases=len(inputs),decisions=sum(outcomes.values()),states=outcomes,derived=derived,
                traceable=traced,requiredFields=required,filledFields=filled,completeness=filled/required,
                unexpectedLocalNegative=wrong_negative,lostUnknown=lost_unknown,
                mismatches=discrepancies,seal=digest(sealed))
    with (run/"results.json").open("x",encoding="utf8",newline="\n") as output:
        print(json.dumps(result,indent=2),file=output)
    print(json.dumps({k:v for k,v in result.items() if k!="mismatches"}))
    if discrepancies or lost_unknown or wrong_negative or derived!=traced:
        raise SystemExit(1)


if __name__=="__main__":
    score(*map(Path,sys.argv[1:]))
