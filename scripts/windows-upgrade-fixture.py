"""Synthetic history for a clean hosted Windows installation test."""
import json
import os
from pathlib import Path
import sqlite3
import sys

def seed(db):
    stamp = "2026-01-01T00:00:00Z"
    db.execute("""INSERT INTO scan_runs(id,project_id,started_at,finished_at,status,finding_count)
                  VALUES ('prior','smoke',?,?,'completed',1)""", (stamp, stamp))
    candidate = json.dumps(dict(id="synthetic", scanRunId="prior", scannerId="sample", ruleId="guard"))
    db.execute("""INSERT INTO findings(id,scan_run_id,project_id,scanner_id,scanner_name,rule_id,title,
                  message,severity,category,file_path,cwe_json,status,triage_note,workspace_fingerprint,
                  location_json,related_locations_json,code_flows_json,fixes_json,taxa_json,raw_sarif_json,
                  identity_id,candidate_json)
                  VALUES ('synthetic','prior','smoke','sample','Sample','guard','Fixture','Review',
                  'high','sast','source.ts','[]','accepted_risk','preserve decision','synthetic-key',
                  '{}','[]','[]','[]','[]','{}','identity',?)""", (candidate,))
    db.execute("""INSERT INTO finding_identities(id, project_id, scanner_id, latest_finding_id,
                  first_seen,last_seen,occurrence_count,state,status,note,candidate_json)
                  VALUES('identity','smoke','sample','synthetic',?,?,1,'existing','accepted_risk',
                  'preserve decision',?)""", (stamp,stamp,candidate))


def check(db):
    assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
    assert db.execute("PRAGMA foreign_key_check").fetchall() == []
    assert db.execute("""SELECT p.id,s.id,s.status,f.status,f.triage_note,i.status,i.note,i.occurrence_count
        FROM projects p JOIN scan_runs s ON p.id=s.project_id
        JOIN findings f ON f.scan_run_id=s.id AND f.project_id=p.id
        JOIN finding_identities i ON i.id=f.identity_id AND i.project_id=p.id
        WHERE p.id='smoke'""").fetchall() == [
            ("smoke","prior","completed","accepted_risk","preserve decision","accepted_risk","preserve decision",1)
        ]


if __name__ == "__main__":
    if not __debug__ or os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("Requires the disposable hosted installation profile")
    mode, file = sys.argv[1:]
    path = Path(file).resolve(strict=True)
    if mode == "seed":
        assert path == (Path(os.environ["APPDATA"])/"dev.styayur.developer-security-workspace"/"workspace.db").resolve()
        with sqlite3.connect(path.as_uri()+"?mode=rw",uri=True) as conn:
            registered, = conn.execute("SELECT path FROM projects WHERE id='smoke'").fetchone()
            synthetic = Path(os.environ["RUNNER_TEMP"]) / "compoto-install-check"
            assert Path(registered).samefile(synthetic)
            conn.execute("PRAGMA foreign_keys=ON")
            seed(conn)
            check(conn)
        conn.close()
    else:
        assert mode == "check"
        with sqlite3.connect(path.as_uri()+"?mode=ro",uri=True) as conn:
            check(conn)
        conn.close()
