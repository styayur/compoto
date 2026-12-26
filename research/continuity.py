"""CCB pilot. Content edits, rule changes and cache faults against a full oracle."""
import hashlib
import json
import math
from pathlib import Path
import sqlite3
import sys
import tempfile
from time import perf_counter_ns as clock
import tracemalloc


def compute(text, rule):
    return hashlib.sha256(f"v1\0{rule}\0{text}".encode()).digest()


def benchmark(size, repetitions, output):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp, "cache.sqlite")
        db = sqlite3.connect(path)
        start = clock()
        db.executescript("""
            PRAGMA journal_mode=WAL;
            CREATE TABLE source(id INTEGER PRIMARY KEY, text TEXT NOT NULL);
            CREATE TABLE objects(digest BLOB PRIMARY KEY, text TEXT NOT NULL, rule INTEGER NOT NULL);
            CREATE TABLE fact(id INTEGER PRIMARY KEY, digest BLOB NOT NULL);
            CREATE TABLE revision(seq INTEGER PRIMARY KEY, rule INTEGER NOT NULL);
        """)
        source = [f"symbol-{i % 137}" for i in range(size)]
        db.executemany("INSERT INTO source VALUES(?,?)", enumerate(source))
        rule = 0
        seq = 0

        def refresh(ids, revision):
            nonlocal seq
            seq += 1
            rows = [(i, compute(source[i], rule)) for i in ids]
            with db:
                db.executemany("UPDATE source SET text=? WHERE id=?", ((source[i], i) for i in ids))
                db.executemany("INSERT OR IGNORE INTO objects VALUES (?,?,?)",
                               ((digest, source[i], rule) for i, digest in rows))
                db.executemany("INSERT OR REPLACE INTO fact VALUES (?,?)", rows)
                db.execute("INSERT INTO revision VALUES (?,?)", (seq, revision))

        def validate():
            actual = db.execute("""
                SELECT f.id,f.digest,s.text,o.text,o.rule FROM fact f JOIN source s USING(id)
                LEFT JOIN objects o ON o.digest=f.digest ORDER BY f.id
            """)
            seen = 0
            invalid = []
            for i, digest, text, cached, version in actual:
                if (text != source[i] or text != cached or version != rule or digest != compute(source[i], rule)):
                    invalid.append(i)
                seen += 1
            assert seen == size
            return invalid

        refresh(range(size), rule)
        assert not validate()
        cold_ns = clock() - start
        with db:
            db.execute("UPDATE objects SET text='corrupt' WHERE digest=(SELECT digest FROM fact WHERE id=0)")
        spoiled = validate()
        assert spoiled
        with db:
            db.execute("DELETE FROM objects WHERE text='corrupt'")
        refresh(spoiled, rule)
        assert not validate()
        print(json.dumps({"n": size, "cold_ns": cold_ns, "invalidated": len(spoiled)}), flush=True)
        for label, count in [("one", 1), ("one_percent", size//100), ("quarter", size//4),
                             ("full", size), ("rule", size)]:
            samples = []
            for sample in range(repetitions):
                ids = [(i + sample * 31) % size for i in range(count)]
                if label == "rule":
                    rule += 1
                else:
                    for i in ids:
                        source[i] = f"revision-{seq}-{i % 137}"
                t = clock()
                refresh(ids, rule)
                incremental = clock() - t
                t = clock()
                full = [compute(text, rule) for text in source]
                full_time = clock() - t
                actual = [r[0] for r in db.execute("SELECT digest FROM fact ORDER BY id")]
                assert actual == full and not validate()
                row = dict(size=size, label=label, seq=seq, sample=sample,
                           changed=count, reused=size-count, rule=rule,
                           incremental_ns=incremental, full_compute_only_ns=full_time,
                           storage_bytes=sum(f.stat().st_size for f in path.parent.iterdir()),
                           matches=True)
                output.write(json.dumps(row, separators=(",", ":")) + "\n")
                samples.append(incremental)
            output.flush()
            samples.sort()
            print(json.dumps({"n": size, "label": label, "repetitions": repetitions,
                              "p50_p95_p99_ns": [samples[math.ceil(len(samples)*q)-1] for q in (.5,.95,.99)]}), flush=True)
        db.close()


if __name__ == "__main__":
    tracemalloc.start()
    with Path(sys.argv[1]).open("w", encoding="utf8") as stream:
        for n, trials in [(1000, 100), (10000, 12), (100000, 2)]:
            benchmark(n, trials, stream)
    print(json.dumps({"python_peak_allocated": tracemalloc.get_traced_memory()[1]}))
