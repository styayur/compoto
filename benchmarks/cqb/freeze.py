"""Freeze CQB inputs and eager truth sets without importing the Rust evaluator."""
import hashlib
import json
from pathlib import Path
import random
import subprocess
import sys


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def variable(name):
    return ["var", name]


def both(a, b):
    return ["and", a, b]


def either(a, b):
    return ["or", a, b]


def negate(a):
    return ["not", a]


def historical():
    before = "6f3009c60b5ebc0062f068680317e5076934c89f"
    after = "10376a9dee60d9843fdd7a62173bebbae4340705"
    path = ".github/workflows/release.yml"
    def blob(ref):
        return subprocess.check_output(["git", "show", ref+":"+path])
    old, new = blob(before), blob(after)
    assert b"workflow_dispatch:" in old and b"trusted-source" not in old
    for token in [b"needs: trusted-source", b'[[ "$sha" == "$event_sha" ]]',
                  b'[[ "$GITHUB_REF" == refs/heads/main ]]', b'[[ "$sha" == "$(git rev-parse refs/remotes/origin/main)" ]]',
                  b'-f head_sha="$sha" -f branch=main -f event=push -f status=success', b'[[ "$runs" =~ ^[1-9][0-9]*$ ]]']:
        assert token in new, token
    return dict(path=path, before=before, after=after, priorSha256=sha(old), revisedSha256=sha(new),
                scope="manual dispatch, successful checkout, other job predicates held constant")


def cases():
    records = []
    def add(group, a, b, *, forbidden=None, reject=None, **limits):
        item = dict(before=a, after=b, **limits)
        if forbidden is not None:
            item["forbidden"] = forbidden
        records.append((group,item,reject))

    a,b,c,d = map(variable, ["enabled","editor","owner","revoked"])
    prior = either(b,c)
    guard = both(negate(d),prior)
    add("targeted",prior,guard,forbidden=d)
    add("cosmetic",prior,negate(both(negate(b),negate(c))),forbidden=d)
    add("overrestrict",prior,False,forbidden=d)
    add("unrelated",prior,both(a,prior),forbidden=d)
    add("identical",guard,guard,forbidden=d)
    add("demorgan_error",negate(both(a,b)),both(negate(a),negate(b)))
    add("short_circuit",either(both(False,a),a),a)
    add("short_circuit",both(either(True,b),a),a)
    add("nested",both(a,both(b,c)),both(both(c,b),a))
    add("contradiction",both(d,negate(d)),False)
    add("constant",True,False)
    add("constant",False,False)
    add("empty_variable",variable(""),False,reject="unsupported_semantics")
    add("unbound_syntax",variable("bad name"),False,reject="unsupported_semantics")
    add("long_identifier",variable("y"*49),False,reject="unsupported_semantics")
    add("exact_limit",variable("X"*48),variable("X"*48))
    add("type",0,False,reject="unsupported_semantics")
    add("overflow",["add_u8",255,1],0,reject="unsupported_semantics")
    add("integer_min",["neg_i32",-2147483648],False,reject="unsupported_semantics")
    add("unknown_syntax",["xor",a,b],a,reject="unsupported_semantics")
    add("effect",both(False,["assign","flag",True]),False,reject="unsupported_semantics")
    add("effect",either(True,["call","side_effect"]),True,reject="unsupported_semantics")
    add("effect",False,False,forbidden=["call","side_effect"],reject="unsupported_semantics")
    add("missing",None,a,reject="insufficient_evidence")
    add("malformed",["and",a],True,reject="unsupported_semantics")
    add("extra_argument",["not",True,b],False,reject="unsupported_semantics")
    add("no_steps",a,a,steps=0,reject="budget_exceeded")
    add("partial_witness",a,negate(a),steps=3,reject="budget_exceeded")
    add("timeout",True,True,deadlineMs=0,reject="timeout")
    add("timeout",True,False,deadlineMs=0,reject="timeout")
    add("steps_exact",either(True,False),True,steps=3)
    t=a
    for _ in range(32):
        t=negate(t)
    add("max_depth",t,a)
    add("depth_over",negate(t),a,reject="budget_exceeded")
    tree=a
    for _ in range(8):
        tree=both(tree,tree)
    add("node_limit",tree,True)
    add("node_over",tree,negate(True),reject="budget_exceeded")
    t=True
    for j in range(12):
        t=both(t,variable(f"v{j}"))
    add("all_bits",t,either(False,t))
    add("var_over",t,variable("v12"),reject="budget_exceeded")
    add("too_expensive",t,both(t,True),steps=100,reject="budget_exceeded")

    event,ref,tip,ci=map(variable,["event_revision","main_ref","main_tip","push_ci"])
    gate=both(both(event,ref),both(tip,ci))
    forbidden=either(either(negate(tip),negate(ref)),either(negate(ci),negate(event)))
    add("history_repair",True,gate,forbidden=forbidden)
    add("history_cosmetic",True,either(event,negate(event)),forbidden=forbidden)
    add("history_partial",True,both(event,both(tip,ref)),forbidden=forbidden)
    add("history_refactor",gate,both(ci,both(tip,both(ref,event))),forbidden=forbidden)

    rng = random.Random(3389051)
    atoms=[a,b,c,d,variable("reviewed"),variable("active"),True,False]
    def build(depth):
        if not depth or rng.randrange(8)==0:
            return rng.choice(atoms)
        op=rng.choice([negate,both,either])
        if op==negate:
            return op(build(depth-1))
        return op(build(depth-1),build(depth-1))
    for _ in range(64):
        x,y=build(4),build(3)
        add("commute",either(x,y),either(y,x))
        add("distribute",both(x,either(y,d)),either(both(x,y),both(x,d)))
        add("mutation",both(x,y),either(x,y))
        add("mutation",both(x,y),both(x,negate(y)))
        add("mutation",x,negate(x))
        add("generated_guard",x,both(x,negate(d)),forbidden=d)
    return records


def names(tree):
    if type(tree) is bool:
        return set()
    if tree[0]=="var":
        return {tree[1]}
    return set().union(*(names(t) for t in tree[1:]))


def bits(term,columns,universe):
    if type(term) is bool:
        return universe if term else 0
    op,*children=term
    if op=="var":
        return columns[children[0]]
    args=[bits(child,columns,universe) for child in children]
    if op=="not":
        return universe ^ args[0]
    if op=="and":
        return args[0] & args[1]
    if op=="or":
        return args[0] | args[1]
    raise ValueError(op)


def expected(request):
    terms=[request[k] for k in ["before","after","forbidden"] if k in request]
    keys=sorted(set().union(*(names(t) for t in terms)))
    count=2**len(keys)
    universe=2**count-1
    columns={k:sum(1<<j for j in range(count) if j&(1<<i)) for i,k in enumerate(keys)}
    planes=[bits(term,columns,universe) for term in terms]
    label="equivalent" if planes[0]==planes[1] else "not_equivalent"
    outcome=dict(status=label, variables=keys, assignments=count,
                 truth=[p.to_bytes((count+7)//8,"little").hex() for p in planes])
    if len(planes)==3:
        outcome["forbiddenGrants"]=[(planes[2]&p).bit_count() for p in planes[:2]]
        outcome["otherChanges"]=((planes[0]^planes[1]) & (universe^planes[2])).bit_count()
    return outcome


def freeze(out):
    if not __debug__:
        raise ValueError("run with assertions enabled")
    out.mkdir(exist_ok=False)
    inputs=[]
    labels=[]
    for n,(kind,request,reason) in enumerate(cases()):
        key=f"q{n:04}"
        prediction=expected(request) if reason is None else dict(status="unknown",reason=reason)
        inputs.append(dict(id=key,request=request))
        labels.append(dict(id=key,group=kind,expected=prediction))
    meta=dict(history=historical())
    for name,rows in (("inputs",inputs),("labels",labels)):
        data="".join(encode(row)+"\n" for row in rows).encode()
        (out/(name+".jsonl")).write_bytes(data)
        meta[name]=dict(rows=len(rows),sha256=sha(data))
    (out/"freeze.json").write_bytes((json.dumps(meta,indent=2)+"\n").encode())
    print(encode(meta))


if __name__=="__main__":
    freeze(Path(sys.argv[1]))
