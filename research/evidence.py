"""CEB. Scoped provenance, positive and negative support, retraction and expiry."""
from dataclasses import asdict, dataclass, replace
import json
from pathlib import Path
import sys


@dataclass(frozen=True)
class Fact:
    id: str
    producer: str
    kind: str
    subject: str = "guard"
    revision: str = "new"
    complete: bool = True
    until: int = 20
    revoked: bool = False


def evaluate(facts, now=10, subject="guard", revision="new"):
    # Derive only the proposition "the tested behavior still occurs".
    # Scanner silence or an observed package cannot establish a fix.
    by_id = {}
    stale = set()
    usable = {}
    for fact in facts:
        if fact.subject != subject:
            continue
        if fact.id in by_id and by_id[fact.id] != fact:
            raise ValueError("conflicting reuse of evidence identifier")
        by_id[fact.id] = fact
        if fact.revoked or fact.until <= now or fact.revision != revision:
            stale.add(fact.id)
        elif fact.complete:
            usable[fact.id] = fact
    observed = sorted(i for i, f in usable.items() if f.kind == "reproduced")
    # An explicit negative check with independently attested target coverage.
    refutations = sorted((i, j) for i, check in usable.items() for j, scope in usable.items()
                         if check.kind == "negative_regression" and scope.kind == "target_covered"
                         and check.producer != scope.producer)
    state = {(False, False): "unknown", (True, False): "observed",
             (False, True): "verified_local_negative", (True, True): "contradicted"}[
                 bool(observed), bool(refutations)]
    return dict(state=state, stale=sorted(stale), support=observed, refutations=refutations)


def cases():
    positive = Fact("repro", "test-runner", "reproduced")
    negative = Fact("negative", "test-runner", "negative_regression")
    covered = Fact("scope", "reviewer", "target_covered")
    clear = Fact("scan", "scanner", "not_reported")
    yield "missing", [], "unknown"
    yield "conflicting observations", [positive, negative, covered], "contradicted"
    yield "scanner silence", [clear, covered], "unknown"
    yield "stale source", [replace(positive, revision="old")], "unknown"
    yield "historic disposition", [Fact("old", "human", "false_positive")], "unknown"
    yield "partial", [negative, replace(covered, complete=False)], "unknown"
    yield "incomplete reachability", [Fact("dep", "sbom", "present"), clear], "unknown"
    yield "duplicates", [positive, positive, clear], "observed"
    yield "cosmetic fix", [positive, clear], "observed"
    yield "checked revision", [negative, covered], "verified_local_negative"
    yield "withdrawn", [negative, replace(covered, revoked=True)], "unknown"
    yield "expired", [negative, replace(covered, until=10)], "unknown"
    yield "cross-scope", [negative, replace(covered, subject="other")], "unknown"
    yield "single origin", [negative, replace(covered, producer=negative.producer)], "unknown"
    yield "alternate support", [negative, replace(covered, revoked=True),
                                replace(covered, id="fresh")], "verified_local_negative"


def run():
    rows = []
    for name, facts, expected in cases():
        result = evaluate(facts)
        assert result == evaluate(list(reversed(facts)))
        rows.append(dict(case=name, facts=[asdict(f) for f in facts], expected=expected, actual=result))
    return rows


if __name__ == "__main__":
    records = run()
    Path(sys.argv[1]).write_text("\n".join(json.dumps(row) for row in records)+"\n", encoding="utf8")
    mistakes = [row for row in records if row["expected"] != row["actual"]["state"]]
    unsafe = [r for r in mistakes if r["actual"]["state"] == "verified_local_negative"]
    derived = [r for r in records if r["actual"]["state"] != "unknown"]
    cited = [r for r in derived if r["actual"]["support"] or r["actual"]["refutations"]]
    print(json.dumps(dict(cases=len(records), errors=len(mistakes), false_negatives=len(unsafe),
                          traceable=len(cited), conclusions=len(derived))))
    assert not mistakes
