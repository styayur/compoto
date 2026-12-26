"""CIB development comparisons, limited to two-operand JavaScript guards.

No source execution, real vulnerabilities or changes to a Compoto database.
Algorithm output is a proposal only. All original pair labels stay fixed.
"""
from collections import Counter
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import sys
from time import perf_counter_ns
import tracemalloc

from tree_sitter import Language, Parser
import tree_sitter_javascript

PARSER = Parser(Language(tree_sitter_javascript.language()))


def digest(*parts):
    return hashlib.sha256(json.dumps(parts, separators=(",", ":")).encode("utf8")).hexdigest()


def syntax(code):
    raw = code.encode("utf8")
    if not raw or len(raw) > 512:
        return None
    root = PARSER.parse(raw).root_node
    if root.has_error or root.child_count != 1 or root.children[0].type != "expression_statement":
        return None
    statement = root.children[0]
    if statement.named_child_count != 1:
        return None
    node = statement.named_children[0]
    if node.type != "binary_expression" or len(node.children) != 3:
        return None
    left, op, right = node.children
    if left.type != "identifier" or right.type != "identifier" or op.type not in {"&&", "||"}:
        return None
    return tuple(n.text.decode("utf8") for n in (left, op, right))


def merkle(tree):
    left, op, right = tree
    return digest("binary", digest("identifier", left), digest("op", op), digest("identifier", right))


def edit(tree, other):
    # GumTree-inspired unique subtree anchors and a bottom-up parent map.
    # This tiny grammar permits a direct edit count, no general GumTree claim.
    def leaves(nodes):
        return [digest("op" if i == 1 else "identifier", text) for i, text in enumerate(nodes)]
    a, b = leaves(tree), leaves(other)
    anchors = {v for v in a if a.count(v) == b.count(v) == 1}
    moved = sum(a.index(v) != b.index(v) for v in anchors)
    return {"anchors": len(anchors), "moves": moved, "updates": len(a) - len(anchors),
            "mapped_parent": len(anchors) >= 2}


def bands(tree):
    shingles = set(zip(tree, tree[1:]))
    signatures = [min(digest(i, a, b) for a, b in shingles) for i in range(32)]
    return {(i//4, *signatures[i:i+4]) for i in range(0, 32, 4)}


def wl(tree):
    # Directed, ordered syntax neighbourhood. Preserve operator and operand labels.
    labels = [digest("root", tree[1]), digest("id", tree[0]), digest("id", tree[2])]
    edges = [[("left", 1), ("right", 2)], [("lhs", 0)], [("rhs", 0)]]
    for _ in range(2):
        labels = [digest(labels[i], sorted((t, labels[j]) for t, j in row))
                  for i, row in enumerate(edges)]
    return labels[0]


def assignments(scores):
    """Maximum weight one-to-one matching, including the option to decline.

    Intersect all optimal assignments. Only mandatory pairs are proposed.
    Cap both sides before exact subset DP. Zero denotes an ineligible edge.
    """
    if len(scores) > 10 or any(len(row) > 10 for row in scores):
        return None

    @lru_cache(None)
    def solve(i, used):
        if i == len(scores):
            return 0, frozenset()
        best, forced = solve(i + 1, used)
        for j, weight in enumerate(scores[i]):
            if weight <= 0 or used & (1 << j):
                continue
            score, edges = solve(i + 1, used | (1 << j))
            score += weight
            edges = edges | {(i, j)}
            if score > best:
                best, forced = score, edges
            elif score == best:
                forced = forced & edges
        return best, forced

    optimum, mandatory = solve(0, 0)
    return {"score": optimum, "mandatory": sorted(mandatory)}


def predict(pair):
    old, new = pair["old"], pair["new"]
    before, after = syntax(old["code"]), syntax(new["code"])
    if not before or not after or old["rule"] != new["rule"]:
        return {"reason": "unsupported_or_rule_changed", "proposals": dict.fromkeys("CDEFG", False)}
    diff = edit(before, after)
    root_equal = merkle(before) == merkle(after)
    duplicate = pair["duplicate"]
    # G has no positive edge without agreement on a scope anchor and the raw tree.
    weight = (int(old["path"] == new["path"]) + int(old["symbol"] == new["symbol"])) if before == after else 0
    solution = assignments([[weight] * (2 if duplicate else 1)])
    candidates = dict(
        C=root_equal,
        D=diff["mapped_parent"] and diff["moves"] == 0 and diff["updates"] == 0,
        E=bool(bands(before) & bands(after)),
        F=wl(before) == wl(after),
        G=bool(solution["mandatory"]),
    )
    return {"edit": diff, "assignment": solution,
            "proposals": {k: v and not duplicate for k, v in candidates.items()}}


def main():
    pairs = json.loads(Path(__file__).with_name("cib.json").read_text(encoding="utf8"))
    assert assignments([[5, 4], [5, 0]])["mandatory"] == [(0, 1), (1, 0)]
    assert assignments([[3, 3], [3, 3]])["mandatory"] == []
    assert assignments([[3, 3, 0], [0, 0, 2]])["mandatory"] == [(1, 2)]
    assert assignments([[1] * 11]) is None
    tracemalloc.start()
    records = []
    for pair in pairs:
        start = perf_counter_ns()
        answer = predict(pair)
        records.append({"case": pair["name"], "same": pair["same"], "elapsed_ns": perf_counter_ns() - start,
                        **answer})
    peak = tracemalloc.get_traced_memory()[1]
    truth = sum(p["same"] for p in pairs)
    summary = []
    for key in "CDEFG":
        predicted = Counter(r["same"] for r in records if r["proposals"][key])
        tp, fp = predicted[True], predicted[False]
        summary.append(dict(method=key, tp=tp, fp=fp, attempts=len(records), truth=truth,
                            precision=tp/(tp+fp) if tp+fp else None, recall=tp/truth,
                            rejections=len(records)-tp-fp))
    out = dict(python_peak_bytes=peak, totals=summary, cases=records)
    Path(sys.argv[1]).write_text(json.dumps(out, indent=2)+"\n", encoding="utf8")
    print(json.dumps(summary), peak)


if __name__ == "__main__":
    main()
