"""Optional offline solver cross-check for CQB. No solver library ships with Compoto."""
import json
from pathlib import Path
import sys
import time

import z3
from score import evaluate, read
from run import digest


def boolean(term, env):
    if type(term) is bool:
        return z3.BoolVal(term)
    op,*children=term
    if op=="var":
        return env[children[0]]
    args=[boolean(k,env) for k in children]
    return dict(and_=z3.And,or_=z3.Or,not_=z3.Not)[op+"_"](*args)


def compare(data,out):
    assert __debug__ and z3.get_version()==(5,5,0,0)
    manifest=json.loads(Path(__file__).with_name("freeze.json").read_bytes())
    for name in ["inputs","labels"]:
        assert digest(data/(name+".jsonl"))==manifest[name]["sha256"]
    failures=0
    with out.open("x",encoding="utf8",newline="\n") as f:
        for item,label in zip(read(data/"inputs.jsonl"),read(data/"labels.jsonl"),strict=True):
            assert item["id"]==label["id"]
            entry=dict(id=item["id"],solver=z3.get_full_version())
            req=item["request"]
            expected=label["expected"]
            if expected["status"]=="unknown":
                entry.update(status="out_of_scope",reason=expected["reason"])
            else:
                start=time.perf_counter_ns()
                env={k:z3.Bool(k) for k in expected["variables"]}
                solver=z3.Solver()
                solver.set(timeout=250, rlimit=1000000)
                solver.add(z3.Xor(boolean(req["before"],env),boolean(req["after"],env)))
                response=solver.check()
                entry["elapsedNs"]=time.perf_counter_ns()-start
                if response==z3.unknown:
                    entry.update(status="unknown",reason=solver.reason_unknown())
                elif response==z3.sat:
                    model=solver.model()
                    witness={k:z3.is_true(model.eval(v,model_completion=True)) for k,v in env.items()}
                    replayed=evaluate(req["before"],witness)!=evaluate(req["after"],witness)
                    entry.update(status="not_equivalent",counterexample=witness,replayed=replayed)
                else:
                    entry["status"]="equivalent"
                entry["agrees"]=entry["status"]==expected["status"] and entry.get("replayed",True)
                failures+=not entry["agrees"]
            print(json.dumps(entry,separators=(",",":")),file=f)
    print(z3.get_full_version(),"mismatches",failures)
    assert failures==0


if __name__=="__main__":
    if not __debug__:
        raise ValueError("enable assertions")
    compare(*map(Path,sys.argv[1:]))
