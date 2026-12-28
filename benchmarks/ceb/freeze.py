"""CEB synthetic corpus and full set-based oracle. No third-party dependencies."""
import hashlib
import itertools
import json
from pathlib import Path
import sys

FIELDS = ("id","subject","revision","digest","scope","producer","kind","seen","until","complete")


def inputs():
    for block in range(4):
        claim = dict(subject=f"guard-{block}", revision=f"rev-{block}", scope=f"request-{block}",
                     digest=hashlib.sha256(f"recorded source {block}".encode()).hexdigest(), now=50)
        def record(i,kind,producer,**patch):
            data={k:claim[k] for k in ("subject","revision","scope","digest")}
            data.update(id=i,kind=kind,producer=producer,seen=10,until=80,complete=True,requires=[])
            data.update(patch)
            return data
        source=record("source","source","editor")
        build=record("build","build","builder",requires=["source"])
        repro=record("repro","reproduced","test",requires=["build"])
        negative=record("test","negative_regression","test",requires=["build"])
        scope=record("scope","target_covered","coverage",requires=["source"])
        advisory=record("advisory","advisory","inventory")
        silent=record("omission","not_reported","scanner")
        # Six independent availability switches, followed by three retractions.
        for bits in itertools.product((False,True),repeat=6):
            facts=[r for r,on in zip([source,build,repro,negative,scope,silent],bits,strict=True) if on]
            yield claim,"combination",facts,["scope","build","source"]
        common=[source,build]
        for desc,extra in [
            ("historical disposition",[record("old","false_positive","investigator")]),
            ("partial negative",[dict(negative,complete=False),scope]),
            ("incomplete reachability",[record("package","present","bom"),advisory,record("edge","reachable","flow",complete=False)]),
            ("claimed fix",[record("patch","fix_claimed","patch"),silent]),
            ("cosmetic fix",[repro,record("patch","fix_claimed","patch"),silent]),
            ("duplicate signal",[repro,repro,silent]),
            ("conflict",[repro,negative,scope]),
            ("single producer",[negative,dict(scope,producer="test")]),
            ("two covering sources",[negative,scope,dict(scope,id="backup",producer="manual")]),
            ("expired at boundary",[negative,dict(scope,until=50)]),
            ("future observation",[dict(negative,seen=51),scope]),
            ("wrong subject",[dict(negative,subject="unrelated"),scope]),
            ("other scope",[negative,dict(scope,scope="different")]),
            ("old revision",[dict(repro,revision="past"),negative]),
            ("expired source",[negative,dict(scope,digest="0"*64)]),
            ("multiple positives",[repro,dict(repro,id="more"),negative,scope]),
            ("unproven VEX",[record("vex","not_affected","vendor"),advisory]),
        ]:
            yield claim,desc,common+extra,["scope","repro","source"]
        for field in FIELDS:
            if field=="id":
                # Node IDs are syntactically mandatory. Test invalid IDs separately.
                continue
            yield claim,"missing "+field,common+[negative,{**scope,field:None}],["test","source"]


def full(claim, submitted, removed):
    unique={row["id"]:row for row in submitted if row["id"] not in removed}
    present=sum(row[k] is not None for row in submitted for k in FIELDS)
    def valid(row):
        return (all(row[k] is not None for k in FIELDS) and row["complete"]
                and all(row[k]==claim[k] for k in ("subject","revision","digest","scope"))
                and row["seen"]<=claim["now"]<row["until"])
    # Least fixed point without relying on insertion order.
    accepted=set()
    while True:
        nxt={key for key,row in unique.items() if valid(row) and set(row["requires"])<=accepted}
        if nxt==accepted:break
        accepted=nxt
    ids=lambda kind: sorted(i for i in accepted if unique[i]["kind"]==kind)
    support=ids("reproduced")
    refute=[[a,b] for a in ids("negative_regression") for b in ids("target_covered")
            if unique[a]["producer"]!=unique[b]["producer"]]
    state=("contradicted" if refute else "observed") if support else ("verified_local_negative" if refute else "unknown")
    cited=set(support)|set(itertools.chain.from_iterable(refute))
    while True:
        nxt=cited|{p for fact in cited for p in unique[fact]["requires"]}
        if nxt==cited:break
        cited=nxt
    return dict(state=state,support=support,refute=refute,provenance=sorted(cited),
                active=len(accepted),filled=present,required=len(FIELDS)*len(submitted))


def generate(folder):
    folder.mkdir(parents=True,exist_ok=False)
    records=[]
    labels=[]
    for ix,(claim,kind,facts,steps) in enumerate(inputs()):
        key=f"c{ix:04d}"
        if ix%2:facts=facts[::-1]
        records.append(dict(id=key,claim=claim,facts=facts,withdraw=steps))
        decisions=[full(claim,facts,set(steps[:n])) for n in range(len(steps)+1)]
        labels.append(dict(id=key,kind=kind,decisions=decisions))
    digests={}
    for name,series in (("inputs",records),("labels",labels)):
        data="".join(json.dumps(r,sort_keys=True,separators=(",",":"))+"\n" for r in series).encode()
        (folder/(name+".jsonl")).write_bytes(data)
        digests[name]=dict(sha256=hashlib.sha256(data).hexdigest(),rows=len(series))
    data=(json.dumps(digests,indent=2)+"\n").encode()
    (folder/"freeze.json").write_bytes(data)
    print(data.decode())


if __name__=="__main__":
    generate(Path(sys.argv[1]))
