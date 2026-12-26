"""Independent replay of all assignment planes, including target-specific changes."""
from collections import Counter
import json
from pathlib import Path
from run import digest
import sys


def read(p):
    return [json.loads(line) for line in p.read_bytes().splitlines()]


def evaluate(expr,values):
    if type(expr) is bool:
        return expr
    op,*args=expr
    if op=="var":
        return values[args[0]]
    if op=="not":
        return not evaluate(args[0],values)
    if op=="and":
        return evaluate(args[0],values) and evaluate(args[1],values)
    if op=="or":
        return evaluate(args[0],values) or evaluate(args[1],values)
    raise ValueError(op)


def score(folder, results, sealed, destination):
    if not __debug__:
        raise ValueError("enable assertions")
    frozen=json.loads(Path(__file__).with_name("freeze.json").read_bytes())
    meta=json.loads(sealed.read_bytes())
    assert sealed.read_bytes()==(results/"sealed.json").read_bytes()
    assert digest(folder/"inputs.jsonl")==meta["inputSha256"]==frozen["inputs"]["sha256"]
    assert digest(folder/"labels.jsonl")==frozen["labels"]["sha256"]
    assert digest(results/"results.jsonl")==meta["outputSha256"]
    inputs=read(folder/"inputs.jsonl")
    labels=read(folder/"labels.jsonl")
    predictions=read(results/"results.jsonl")
    assert len(inputs)==len(labels)==len(predictions)==frozen["inputs"]["rows"]
    stats=Counter()
    reasons=Counter()
    groups={}
    discrepancies=[]
    history={}
    for item,label,row in zip(inputs,labels,predictions,strict=True):
        assert item["id"]==label["id"]
        x=item["request"]
        group=label["group"]
        actual=row["result"]
        expected=label["expected"]
        stats[actual["status"]]+=1
        groups.setdefault(group,Counter())[actual["status"]]+=1
        if actual["status"]=="equivalent" and expected["status"]!="equivalent":
            stats["unsound"]+=1
        try:
            assert all(len(h)==64 for h in [row["inputBlake3"],row["rulesBlake3"],*row["sourceBlake3"]])
            assert len(row["sourceBlake3"])==2+("forbidden" in x)
            assert row["stepsUsed"]<=row["budget"]["steps"]<=1_000_000
            assert row["budget"]["deadlineMs"]<=250
            assert actual["status"]==expected["status"]
            if expected["status"]=="unknown":
                reasons[actual["reason"]]+=1
                assert actual==expected
                continue
            fields=["variables","truth"]
            if "forbidden" in x:
                fields+=["forbiddenGrants","otherChanges"]
            assert all(actual[k]==expected[k] for k in fields)
            assert row["assignments"]==expected["assignments"]
            stats["assignments"]+=row["assignments"]
            syntax=x["before"]==x["after"]
            assert actual["sameSyntax"]==syntax
            stats["structural"]+=syntax
            before,after,*_=map(lambda s:int.from_bytes(bytes.fromhex(s),"little"),actual["truth"])
            assert (before^after).bit_count()==actual["differences"]
            if actual["status"]=="not_equivalent":
                w=actual["counterexample"]
                env=w["environment"]
                assert sorted(env)==actual["variables"]
                assert w["assignment"]==sum(1<<i for i,k in enumerate(sorted(env)) if env[k])
                assert w["before"]==evaluate(x["before"],env) and w["after"]==evaluate(x["after"],env)
                assert w["before"]!=w["after"]
                stats["replayed"]+=1
            else:
                assert actual["counterexample"] is None
            if "forbidden" in x:
                stats["scopedGuards"]+=1
                for name,count,env in zip(["before","after"],actual["forbiddenGrants"],actual["forbiddenWitnesses"],strict=True):
                    assert bool(count)==(env is not None)
                    if count:
                        assert evaluate(x["forbidden"],env) and evaluate(x[name],env)
                        stats["forbiddenReplayed"]+=1
                if group.startswith("history_") or group in ["overrestrict","cosmetic","targeted","unrelated"]:
                    history[group]=dict(grants=actual["forbiddenGrants"],outside=actual["otherChanges"],
                                        assignments=row["assignments"],status=actual["status"])
        except (AssertionError, KeyError, TypeError, ValueError) as e:
            discrepancies.append(dict(id=item["id"],group=group,expected=expected,actual=actual,error=type(e).__name__))
    stats.setdefault("unsound",0)
    report=dict(cases=len(inputs),summary=stats,rejections=reasons,groups=groups,targetExamples=history,
                mismatches=discrepancies,seal=digest(sealed))
    with destination.open("x",encoding="utf8",newline="\n") as out:
        print(json.dumps(report,indent=2),file=out)
    print(json.dumps(dict(stats=stats,reasons=reasons,mismatches=len(discrepancies))))
    assert not discrepancies and stats["unsound"]==0
    assert stats["equivalent"]>stats["structural"]>0
    assert stats["not_equivalent"]==stats["replayed"]>0 and reasons["timeout"]>0


if __name__=="__main__":
    score(*map(Path,sys.argv[1:]))
