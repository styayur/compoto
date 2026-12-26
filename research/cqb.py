"""Replay the finite Boolean experiment with a second (eager) oracle. No eval."""
from itertools import product
import json
from pathlib import Path
import subprocess
import sys
import time

A = ["var", "member"]
B = ["var", "admin"]
C = ["var", "suspended"]
D = ["var", "owner"]
CASES = [
    ("commute", ["and", A, B], ["and", B, A], "equivalent"),
    ("de_morgan", ["not", ["or", A, B]], ["and", ["not", A], ["not", B]], "equivalent"),
    ("distribute", ["and", A, ["or", B, C]], ["or", ["and", A, B], ["and", A, C]], "equivalent"),
    ("short_circuit", ["or", True, A], True, "equivalent"),
    ("changed_guard", ["or", A, B], ["and", A, B], "not_equivalent"),
    ("faulty_rewrite", ["not", ["and", A, B]], ["and", ["not", A], ["not", B]], "not_equivalent"),
    ("guard_fix", ["or", B, D], ["and", ["not", C], ["or", B, D]], "not_equivalent"),
    ("cosmetic_fix", ["or", B, D], ["or", D, B], "equivalent"),
    ("type", A, 1, "unsupported_semantics"),
    ("overflow", ["add_u8", 255, 1], False, "unsupported_semantics"),
    ("effects", ["and", False, ["call", "side_effect"]], False, "unsupported_semantics"),
    ("unsupported", ["while", A], A, "unsupported_semantics"),
    ("missing", None, False, "insufficient_evidence"),
    ("steps", ["and", A, A], A, "budget_exceeded"),
]
for operator in ("or", "and"):
    for left, right in product([A, B, C, False, True], repeat=2):
        original = [operator, left, right]
        flipped = ["and" if operator == "or" else "or", left, right]
        CASES.append((f"mutant-{len(CASES)}", original, flipped, "oracle"))


def truth(node, env):
    if isinstance(node, bool):
        return node
    if node[0] == "var":
        return env[node[1]]
    args = [truth(child, env) for child in node[1:]]
    return {"and": all, "or": any, "not": lambda values: not values[0]}[node[0]](args)


def valuations():
    keys = ["member", "admin", "suspended", "owner"]
    return [dict(zip(keys, bits)) for bits in product([False, True], repeat=len(keys))]


def run(binary):
    results = []
    for label, left, right, expected in CASES:
        request = dict(before=left, after=right, steps=1 if label == "steps" else 1000000)
        encoded = json.dumps(request, separators=(",", ":"))
        start = time.perf_counter_ns()
        process = subprocess.run([binary], input=encoded, text=True, capture_output=True, check=True, timeout=15)
        elapsed = time.perf_counter_ns() - start
        record = json.loads(process.stdout)
        decision = record["result"]
        if expected in {"equivalent", "not_equivalent", "oracle"}:
            differing = [v for v in valuations() if truth(left, v) != truth(right, v)]
            oracle = "not_equivalent" if differing else "equivalent"
            if expected == "oracle":
                expected = oracle
            assert expected == oracle
        if decision["verdict"] == "not_equivalent":
            witness = decision["counterexample"]
            assert truth(left, witness) == decision["before"]
            assert truth(right, witness) == decision["after"]
            assert decision["before"] != decision["after"]
        if label in {"guard_fix", "cosmetic_fix"}:
            # Evaluate the policy itself, since a difference alone cannot verify a fix.
            violations = [v for v in valuations() if v["suspended"] and truth(right, v)]
            assert bool(violations) == (label == "cosmetic_fix")
            record["suspended_access_violations"] = len(violations)
        actual = decision.get("reason", decision["verdict"])
        results.append(dict(case=label, input=encoded, expected=expected, matches=actual == expected,
                            exact_ast=left == right, process_ns=elapsed, record=record))
    return results


if __name__ == "__main__":
    records = run(sys.argv[1])
    out = Path(sys.argv[2])
    out.write_text("\n".join(json.dumps(row, separators=(",", ":")) for row in records) + "\n", encoding="utf8")
    print(json.dumps(dict(cases=len(records), disagreements=sum(not r["matches"] for r in records),
                          equivalent=sum(r["expected"] == "equivalent" for r in records),
                          exact_ast_equal=sum(r["exact_ast"] for r in records),
                          different=sum(r["expected"] == "not_equivalent" for r in records))))
    assert all(r["matches"] for r in records)
