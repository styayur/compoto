"""Offline cross-check of CQB's fixed, synthetic two-valued sublanguage only."""
import json
from pathlib import Path
import sys
from time import perf_counter_ns

import z3
from cqb import CASES, truth


def term(node, variables):
    if type(node) is bool:
        return z3.BoolVal(node)
    if node[0] == "var":
        return variables.setdefault(node[1], z3.Bool(node[1]))
    args = [term(c, variables) for c in node[1:]]
    return {"or": z3.Or, "and": z3.And, "not": z3.Not}[node[0]](*args)


def check(case, row):
    name, before, after, expected = case
    request = json.loads(row["input"])
    assert name == row["case"] and before == request["before"] and after == request["after"]
    entry = {"case": name, "source": row["record"]["inputBlake3"]}
    if expected not in ("oracle", "equivalent", "not_equivalent"):
        return entry | {"status": "out_of_scope", "reason": expected}
    start = perf_counter_ns()
    variables = {}
    solver = z3.Solver()
    solver.set(timeout=250, rlimit=1000000)
    solver.add(z3.Xor(term(before, variables), term(after, variables)))
    result = solver.check()
    entry["solve_ns"] = perf_counter_ns() - start
    if result == z3.unknown:
        return entry | {"status": "unknown", "reason": solver.reason_unknown()}
    if result == z3.sat:
        model = solver.model()
        env = {k: z3.is_true(model.eval(v, model_completion=True)) for k, v in variables.items()}
        entry["witness"] = env
        entry["replayed"] = truth(before, env) != truth(after, env)
    verdict = "equivalent" if result == z3.unsat else "not_equivalent"
    return entry | {"status": verdict, "agrees": verdict == row["record"]["result"]["verdict"]}


if __name__ == "__main__":
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text(encoding="utf8").splitlines()]
    assert z3.get_version() == (5, 5, 0, 0)
    out = [check(case, row) for case, row in zip(CASES, rows, strict=True)]
    Path(sys.argv[2]).write_text("".join(json.dumps(v) + "\n" for v in out), encoding="utf8")
    checked = [r for r in out if r["status"] != "out_of_scope"]
    print(json.dumps(dict(version=z3.get_full_version(), total=len(out), scoped=len(checked),
                          agree=sum(bool(r.get("agrees")) for r in checked),
                          replayed=sum(bool(r.get("replayed")) for r in checked))))
    assert checked and all(r.get("agrees") and r.get("replayed", True) for r in checked)
