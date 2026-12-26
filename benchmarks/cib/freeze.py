"""Build CIB's independent inputs from a fixed history and synthetic operations.

Usage in a full Compoto clone: python benchmarks/cib/freeze.py NEW_DIRECTORY
Only Git objects in this repository and synthetic strings are read. No project
code, package manager, scanner, advisory code, or external service is executed.
"""
import hashlib
import json
from pathlib import Path
import random
import subprocess
import sys

SEED = 20261226
PRIOR = ["35217c9ab396bb129e4a463bd0d4f1ebaeea0a42","c5dd5dceea1d1bda87e585678ea3051dfc44500e","d440d861ba6a4500667776f8971378c9760cdb15","d9ed015904070df36113f7d4be6fd9e410df307a","de627f98e29ed379eb1ac85c484d20b080eeaee6","10376a9dee60d9843fdd7a62173bebbae4340705","2f6db416f712f0758a2132ef820324ad718437fa","7be1959b4c700208dbd8abea9955cdbf9a27039e","074dca3c7a0063ed7a57c5ec489e806d1b5f32b3"]
ADVISORIES = [
    ("pnpm","GHSA-jg5c-8mvg-5wph", "12.0.0", "12.10.0"),
    ("lodash","GHSA-p6mc-m468-83gw", "3.7.0", "4.17.19"),
    ("lodash","GHSA-35jh-r3h4-6jhm", "0.0.0", "4.17.21"),
]


def git(*args):
    return subprocess.check_output(["git",*args])


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(row):
    return json.dumps(row, sort_keys=True, ensure_ascii=True, separators=(",",":"))


def observation(scanner, rule, path, symbol, code, message, version, line, native=None):
    return dict(scanner=scanner, rule=rule, path=path, symbol=symbol, code=code,
                message=message, version=version, line=line, native=native)


def real():
    inventory = []
    provenance = []
    def numbers(v):
        return tuple(map(int, v.split(".")))
    for short in PRIOR:
        sha = git("rev-parse", short+"^{commit}").decode().strip()
        license_blob = git("rev-parse",sha+":LICENSE").decode().strip()
        assert license_blob in {"0c97efd25b5974b974ed9a8a18207bc4f55bb338","4a58c382f41858a22329ac960f6ab6b2b9a4ac33"}
        files = {}
        facts = {}
        for package, rule, lo, hi in ADVISORIES:
            path = "package.json" if package=="pnpm" else "fixtures/scanner-smoke/package.json"
            blob = git("show",sha+":"+path)
            entries=json.loads(blob)
            pinned=entries["packageManager"].split("@")[1] if package=="pnpm" else entries["dependencies"][package]
            files[path] = dict(sha256=digest(blob),package=package,version=pinned)
            if numbers(lo)<=numbers(pinned)<numbers(hi):
                key = ("npm", package, path, rule)
                line = next(i for i,s in enumerate(blob.decode().splitlines(),1) if pinned in s)
                facts[key] = observation("manifest",rule,path,package,f"{package}@{pinned}",
                                         f"npm {package} {rule}", "1",line)
        inventory.append(facts)
        provenance.append(dict(sha=sha,license=license_blob,files=files))
    rows = []
    for i,(left,right) in enumerate(zip(inventory,inventory[1:])):
        for key, old in left.items():
            new = [right[key]] if key in right else []
            rows.append(("history",old,new,0 if new else None,
                         dict(pair=[provenance[i]["sha"],provenance[i+1]["sha"]],kind="adjacent")))
            for other, different in right.items():
                if key!=other:
                    rows.append(("history",old,[different],None,
                                 dict(pair=[provenance[i]["sha"],provenance[i+1]["sha"]],kind="distinct")))
    return rows,provenance


def synthetic(rng):
    # Ground truth describes observation lineage under a transformation, not safety.
    rows=[]
    for i in range(20):
        source=f'view{rng.randrange(1000,9999)}'
        verb=rng.choice(["read", "export", "approve", "unlock"])
        role=rng.choice(["owner", "manager", "auditor", "operator"])
        subject=f"item{rng.randrange(1,1000)}"
        symbol=f"{verb}_{subject}"
        folder=f"module_{i}"
        old=observation("rules","isolation",f"{folder}/{source}.ts",symbol,
                        f"{role} && {subject}","Review scope before access","3",rng.randrange(1,500))
        def pair(kind, mutation, same, *, previous=None, duplicate=False):
            a=old if previous is None else previous
            b={**a,**mutation}
            obs=[b,dict(b)] if duplicate else [b]
            rows.append(("synthetic",a,obs,0 if same else None,dict(kind=kind,group=folder)))
        pair("line shift",{"line":old["line"]+90},True)
        pair("unrelated insertion",{"line":old["line"]+1,"message":"Scope guard should be checked"},True)
        pair("path rename",{"path":f"{folder}/overview.ts"},True)
        pair("moved snippet",{"path":f"shared/{source}.ts","line":2},True)
        pair("renamed symbol",{"symbol":f"check_{verb}_{subject}"},True)
        pair("scanner upgrade",{"version":"4","message":"Check authorization scope"},True)
        pair("reformat",{"code":f" ( {role}  && {subject} ) "},True)
        pair("path and symbol changed",{"path":"helpers/shared.ts","symbol":"check"},True)
        pair("duplicate copies",{},False,duplicate=True)
        pair("unrelated path and scope",{"path":"other/other.ts","symbol":"elsewhere"},False)
        pair("different role",{"code":f"untrusted && {subject}"},False)
        pair("different operator",{"code":f"{role} || {subject}"},False)
        pair("conflicting native",{"native":"other"},False,previous={**old,"native":"original"})
        pair("native reused",{"code":f"moderator && {subject}"},False,previous={**old,"native":"same"})
        pair("rule changed",{"rule":"another"},False)
        pair("missing source",{"code":""},False)
        pair("invalid syntax",{"code":"("*1024},False)
        pair("ambiguous even after rename",{"path":"other.ts"},False,duplicate=True)
    return rows


def build(output):
    output.mkdir(parents=True,exist_ok=False)
    rng = random.Random(SEED)
    rows,revisions=real()
    rows += synthetic(rng)
    rng.shuffle(rows)
    inputs,labels=[],[]
    for i,(stratum,old,new,target,info) in enumerate(rows):
        case=f"p{i:04d}"
        inputs.append(dict(id=case,old=old,current=new))
        labels.append(dict(id=case,target=target,stratum=stratum,**info))
    files={}
    for name,records in [("inputs",inputs),("labels",labels),("history",revisions)]:
        content = "".join(encode(record)+"\n" for record in records).encode()
        (output/(name+".jsonl")).write_bytes(content)
        files[name] = {"sha256":digest(content),"rows":len(records)}
    meta = dict(seed=SEED, format=1, files=files)
    (output/"freeze.json").write_text(json.dumps(meta,indent=2)+"\n",encoding="utf8")
    print(encode(meta))


if __name__=="__main__":
    build(Path(sys.argv[1]))
