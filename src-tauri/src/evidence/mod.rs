//! Read-only evidence for a single stored occurrence. The supplied proof model
//! never grants authority over investigation records or scanner execution.
mod graph;
mod supply;

use crate::matching::Candidate;
use crate::security_ir::{CodeFlow, FindingProvenance, TraceStepKind};
use graph::{Claim, Fact, Graph};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "invalid_arguments";
const RECORD: &str = "invalid_record";
const SQL: &str = "query_failed";
const BUDGET: &str = "field_budget_exceeded";
const ROOT: &str = "observation";

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    finding_id: String,
    scan_run_id: Option<String>,
    #[serde(default)]
    facts: Vec<Fact>,
    #[serde(default)]
    withdraw: Vec<String>,
    documents: Option<Vec<Value>>,
}

fn identifier(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control)
}
fn token(id: &str, kind: char) -> bool {
    id.strip_prefix(kind)
        .is_some_and(|x| (1..=6).contains(&x.len()) && x.bytes().all(|c| c.is_ascii_digit()))
}
fn digest(value: impl Serialize) -> Result<String> {
    let bytes = serde_json::to_vec(&value).map_err(|_| RECORD)?;
    let mut h = blake3::Hasher::new();
    h.update(b"compoto/evidence/v1\0");
    h.update(&bytes);
    Ok(h.finalize().to_hex().to_string())
}

struct Record {
    identity: String,
    scanner: String,
    run: String,
    complete: bool,
    claim: Claim,
    description: Value,
}

fn field<'a>(row: &'a Row<'_>, i: usize, max: usize) -> Result<&'a str> {
    let s = row
        .get_ref(i)
        .map_err(|_| RECORD)?
        .as_str()
        .map_err(|_| RECORD)?;
    if s.len() > max {
        return Err(BUDGET);
    }
    Ok(s)
}

fn recorded(row: &Row<'_>, project: &str, id: &str, now: u64) -> Result<Record> {
    let run = field(row, 0, 128)?;
    let identity = field(row, 1, 128)?;
    let scanner = field(row, 2, 256)?;
    let rule = field(row, 3, 1024)?;
    let path = field(row, 4, 4096)?;
    let c: Candidate = serde_json::from_str(field(row, 5, 16_384)?).map_err(|_| RECORD)?;
    let p: FindingProvenance = serde_json::from_str(field(row, 6, 16_384)?).map_err(|_| RECORD)?;
    let flows: Vec<CodeFlow> = serde_json::from_str(field(row, 7, 131_072)?).map_err(|_| RECORD)?;
    let git = field(row, 8, 64)?;
    let commit =
        (matches!(git.len(), 40 | 64) && git.bytes().all(|b| b.is_ascii_hexdigit())).then_some(git);
    let complete = row.get::<_, bool>(9).map_err(|_| RECORD)?;
    let note = row.get::<_, bool>(10).map_err(|_| RECORD)?;
    if !identifier(identity)
        || !identifier(run)
        || scanner.is_empty()
        || rule.is_empty()
        || c.id != id
        || c.scan_run_id != run
        || c.rule_id != rule
        || c.scanner_id != scanner
        || p.scan_run_id != run
        || p.scanner_id != scanner
    {
        return Err(RECORD);
    }
    let mut region = [0u32; 4];
    for (i, v) in region.iter_mut().enumerate() {
        *v = row.get(11 + i).map_err(|_| RECORD)?;
    }
    let mut trace = Vec::new();
    let mut calls = 0;
    for (flow_index, flow) in flows.iter().enumerate() {
        for (thread_index, thread) in flow.thread_flows.iter().enumerate() {
            let mut previous = None;
            for step in &thread.steps {
                if trace.len() >= 128 {
                    return Err("trace_budget");
                }
                let ordinal = trace.len();
                let location = &step.location;
                let anchor = digest((
                    &location.file_path,
                    &location.region,
                    &location.logical_locations,
                ))?;
                calls += usize::from(matches!(step.kind, TraceStepKind::Call));
                trace.push(
                    json!({"ordinal":ordinal,"flow":flow_index,"thread":thread_index,
                    "previous":previous,"kind":step.kind,"anchor":anchor}),
                );
                previous = Some(ordinal);
            }
        }
    }
    let loc = digest(("location", path, region))?;
    let rule_key = digest((
        "rule",
        scanner,
        rule,
        &p.rule_metadata_hash,
        &p.scanner_version,
    ))?;
    let scope = digest(("project", project))?;
    let revision = match commit {
        Some(hash) => hash.to_owned(),
        None => format!("run-{}", digest(run)?),
    };
    let claim = Claim {
        subject: digest(("finding", project, identity))?,
        scope,
        revision,
        digest: digest((
            "occurrence",
            project,
            id,
            run,
            &c,
            &p,
            &flows,
            &loc,
            &rule_key,
            commit,
            complete,
        ))?,
        now,
    };
    let description = json!({
        "kind":"observed","recordedComplete":complete,"originVerified":false,
        "commit":commit,"revisionSource":if commit.is_some(){"workspace_at_open"}else{"stored_run"},
        "rule":rule_key,"location":loc,"line":region[0],"symbolCount":c.symbols.len(),
        "symbolDigest":digest(&c.symbols)?,"hasInvestigationNote":note,"trace":trace,"callSteps":calls,
        "irVersion":p.security_ir_version,"resultMetadataDigest":if p.result_metadata_hash.is_empty(){
            None
        }else{Some(digest(("result_metadata",&p.result_metadata_hash))?)}
    });
    Ok(Record {
        identity: identity.to_owned(),
        scanner: scanner.to_owned(),
        run: run.to_owned(),
        complete,
        claim,
        description,
    })
}

fn load(db: &Connection, project: &str, id: &str, now: u64) -> Result<Record> {
    db.query_row("SELECT f.scan_run_id,f.identity_id,f.scanner_id,f.rule_id,f.file_path,
          f.candidate_json,f.provenance_json,f.code_flows_json,
          CASE WHEN length(s.git_commit) IN (40,64) THEN s.git_commit ELSE '' END,
          s.status='completed' AND s.source IN ('scan','sarif_import')
          AND EXISTS (SELECT 1 FROM scanner_runs r WHERE r.scan_run_id=s.id
            AND r.scanner_id=f.scanner_id AND r.status='completed')
          AND NOT EXISTS (SELECT 1 FROM scanner_runs r WHERE r.scan_run_id=s.id AND r.status IS NOT 'completed'),
          length(coalesce(f.triage_note,''))>0,
          f.start_line,f.start_column,f.end_line,f.end_column
          FROM findings f JOIN scan_runs s ON s.id=f.scan_run_id AND s.project_id=f.project_id
          JOIN finding_identities i ON i.id=f.identity_id AND i.project_id=f.project_id
          WHERE f.id=?1 AND f.project_id=?2",params![id,project],|row|Ok(recorded(row,project,id,now)))
        .optional().map_err(|_|SQL)?.ok_or("not_found")?
}

fn rescan(db: &Connection, project: &str, r: &Record, run: &str) -> Result<Value> {
    if !identifier(run) || run == r.run {
        return Err(INVALID);
    }
    let (complete,n)=db.query_row("SELECT s.status='completed' AND s.source IN ('scan','sarif_import')
        AND EXISTS(SELECT 1 FROM scanner_runs x WHERE x.scan_run_id=s.id AND x.scanner_id=?3 AND x.status='completed')
        AND NOT EXISTS(SELECT 1 FROM scanner_runs x WHERE x.scan_run_id=s.id AND x.status IS NOT 'completed'),
        (SELECT count(*) FROM findings f WHERE f.project_id=?1 AND f.scan_run_id=s.id AND f.scanner_id=?3 AND f.identity_id=?4)
        FROM scan_runs s WHERE s.project_id=?1 AND s.id=?2",params![project,run,r.scanner,r.identity],
        |row| Ok((row.get::<_,bool>(0)?,row.get::<_,i64>(1)?)))
        .optional().map_err(|_|SQL)?.ok_or("not_found")?;
    Ok(json!({"runDigest":digest(run)?,"complete":complete,
        "state":if !complete || n>1 {"unknown"} else if n==1 {"observed_again"}else{"not_observed"},
        "sameStoredIdentity":n==1,"coverageVerified":false,"canClose":false}))
}

fn prerequisite(c: &Claim, complete: bool) -> Fact {
    Fact {
        id: ROOT.to_owned(),
        subject: Some(c.subject.clone()),
        scope: Some(c.scope.clone()),
        digest: Some(c.digest.clone()),
        revision: Some(c.revision.clone()),
        kind: Some("recorded".into()),
        producer: Some("workspace".into()),
        complete: Some(complete),
        seen: Some(c.now),
        until: Some(u64::MAX),
        requires: vec![],
    }
}

fn check_proofs(r: &Record, mut facts: Vec<Fact>, withdraw: Vec<String>) -> Result<Value> {
    let c = &r.claim;
    if facts.len() > 32 || withdraw.len() > 16 {
        return Err("fact_budget");
    }
    let mut labels = Vec::new();
    for f in &mut facts {
        if !token(&f.id, 'u')
            || f.producer.as_deref().is_some_and(|s| !token(s, 'p'))
            || f.requires.iter().any(|id| !token(id, 'u'))
            || f.kind.as_deref().is_some_and(|s| {
                !matches!(
                    s,
                    "reproduced"
                        | "target_covered"
                        | "negative_regression"
                        | "test"
                        | "review"
                        | "proposed_fix"
                        | "reachability"
                )
            })
        {
            return Err(INVALID);
        }
        let stale = f.until.is_some_and(|time| time <= c.now)
            || f.subject.as_ref().is_some_and(|v| v != &c.subject)
            || f.scope.as_ref().is_some_and(|v| v != &c.scope)
            || f.revision.as_ref().is_some_and(|v| v != &c.revision)
            || f.digest.as_ref().is_some_and(|v| v != &c.digest);
        f.requires.push(ROOT.into());
        labels.push(
            json!({"id":f.id,"kind":f.kind,"producer":f.producer,"requires":f.requires,
            "seen":f.seen,"until":f.until,"stale":stale,"complete":f.complete}),
        );
    }
    facts.push(prerequisite(c, r.complete));
    let mut g = Graph::build(c, facts.clone())?;
    let decision = |graph: &Graph| -> Result<Value> {
        serde_json::to_value(graph.evaluate()?).map_err(|_| RECORD)
    };
    let before = decision(&g)?;
    let mut removed = BTreeSet::new();
    for key in &withdraw {
        if !facts.iter().any(|f| f.id == *key) || !removed.insert(key.clone()) {
            return Err("invalid_withdrawal");
        }
        g.revoke(key);
    }
    let after = decision(&g)?;
    // Rebuild from the remaining facts. Missing prerequisites remain unfulfilled.
    facts.retain(|f| !removed.contains(&f.id));
    let rebuilt = decision(&Graph::build(c, facts)?)?;
    for k in ["state", "support", "refute", "provenance", "active"] {
        if rebuilt[k] != after[k] {
            return Err("inconsistent_withdrawal");
        }
    }
    // Graph::build has already rejected any conflicting reuse of an ID.
    let mut listed = BTreeSet::new();
    let mut nodes = Vec::new();
    for mut row in labels {
        if !listed.insert(row["id"].as_str().ok_or(RECORD)?.to_owned()) {
            continue;
        }
        row["withdrawn"] = json!(row["id"].as_str().is_some_and(|id| removed.contains(id)));
        row["inProof"] = json!(after["provenance"]
            .as_array()
            .is_some_and(|p| p.contains(&row["id"])));
        nodes.push(row);
    }
    Ok(
        json!({"model":"ceb/1","before":before,"after":after,"withdrawn":withdraw,
        "recomputed":true,"authority":"unverified_input","independentProducersVerified":false,
        "nodes":nodes,"canClose":false}),
    )
}

pub(crate) fn inspect(db: &Connection, project: &str, input: Value) -> Result<Value> {
    let start = Instant::now();
    if serde_json::to_vec(&input).map_err(|_| INVALID)?.len() > 16_384 {
        return Err("request_too_large");
    }
    let req: Request = serde_json::from_value(input).map_err(|_| INVALID)?;
    if !identifier(&req.finding_id) {
        return Err(INVALID);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock_unavailable")?
        .as_secs();
    let tx = db.unchecked_transaction().map_err(|_| SQL)?;
    let r = load(&tx, project, &req.finding_id, now)?;
    let other = req
        .scan_run_id
        .as_deref()
        .map(|k| rescan(&tx, project, &r, k))
        .transpose()?;
    tx.commit().map_err(|_| SQL)?;
    let proofs = check_proofs(&r, req.facts, req.withdraw)?;
    let supply = req
        .documents
        .map(|v| supply::inspect(Value::Array(v)))
        .transpose()?;
    let c = r.claim;
    let out = json!({"version":"compoto/evidence/v1","engine":env!("CARGO_PKG_VERSION"),
        "claim":{"subject":c.subject,"scope":c.scope,"revision":c.revision,"digest":c.digest,"now":c.now},
        "record":r.description,"rescan":other,"proofs":proofs,"supply":supply,
        "canClose":false,"scannerInvoked":false,"sourceRead":false});
    if out.to_string().len() > 131_072 {
        return Err("output_budget");
    }
    if start.elapsed() >= Duration::from_secs(2) {
        return Err("time_budget_exceeded");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security_ir::Project;
    use crate::storage::{streaming, Database};
    use tokio_util::sync::CancellationToken;

    fn example() -> Record {
        Record {
            identity: "a".into(),
            scanner: "s".into(),
            run: "r".into(),
            complete: true,
            description: Value::Null,
            claim: Claim {
                subject: "subject".into(),
                scope: "local".into(),
                revision: "old".into(),
                digest: "3".repeat(64),
                now: 500,
            },
        }
    }
    fn fact(id: &str, kind: &str, producer: &str) -> Fact {
        Fact {
            id: id.into(),
            kind: Some(kind.into()),
            producer: Some(producer.into()),
            seen: Some(300),
            until: Some(700),
            ..prerequisite(&example().claim, true)
        }
    }

    #[test]
    fn withdraw_removes_descendants_but_cannot_convert_silence_into_success() {
        let r = example();
        let test = fact("u1", "test", "p1");
        let mut negative = fact("u2", "negative_regression", "p1");
        negative.requires.push("u1".into());
        let covered = fact("u3", "target_covered", "p2");
        let positive = fact("u4", "reproduced", "p3");
        let facts = vec![test, negative, covered, positive];
        let vote = check_proofs(&r, facts.clone(), vec!["u1".into()]).unwrap();
        assert_eq!(vote["before"]["state"], "contradicted");
        assert_eq!(vote["after"]["state"], "observed");
        assert_eq!(vote["after"]["provenance"], json!([ROOT, "u4"]));
        assert_eq!(vote["canClose"], false);
        let mut repeated = facts.clone();
        repeated.push(facts[3].clone());
        let unique = check_proofs(&r, repeated, vec!["u4".into()]).unwrap();
        assert_eq!(unique["nodes"].as_array().unwrap().len(), 4);
        assert_eq!(unique["after"]["state"], "verified_local_negative");
        let local = check_proofs(&r, facts.clone(), vec!["u4".into()]).unwrap();
        assert_eq!(local["after"]["state"], "verified_local_negative");
        assert_eq!(
            local["after"]["provenance"],
            json!([ROOT, "u1", "u2", "u3"])
        );
        assert_eq!(local["independentProducersVerified"], false);
        for drop in [vec!["observation".into()], vec!["u4".into(), "u3".into()]] {
            let v = check_proofs(&r, facts.clone(), drop).unwrap();
            assert_eq!(v["after"]["state"], "unknown");
        }
        assert!(check_proofs(&r, facts.clone(), vec!["u5".into()]).is_err());
        let mut stale = facts.clone();
        stale[0].until = Some(500);
        let v = check_proofs(&r, stale, vec!["u4".into()]).unwrap();
        assert_eq!(v["after"]["state"], "unknown");
        assert_eq!(v["nodes"][0]["stale"], true);
        for n in 0..6 {
            let mut changed = facts.clone();
            let mut case = example();
            match n {
                0 => changed[1].requires = vec!["u5".into()],
                1 => changed[2].producer = Some("p1".into()),
                2 => changed[2].revision = Some("new".into()),
                3 => changed[2].digest = None,
                4 => changed[0].seen = Some(800),
                _ => case.complete = false,
            }
            assert_eq!(
                check_proofs(&case, changed, vec!["u4".into()]).unwrap()["after"]["state"],
                "unknown"
            );
        }
        let mut cycle = facts;
        cycle[0].requires = vec!["u2".into()];
        assert_eq!(check_proofs(&r, cycle, vec![]), Err("dependency_cycle"));
    }

    #[test]
    fn real_import_projects_call_edges_without_echoing_paths_or_notes() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("workspace.db");
        let db = Database::new(&db_path).unwrap();
        let p = db
            .open_project(&Project {
                id: "demo".into(),
                name: "test".into(),
                path: tmp.path().to_string_lossy().into(),
                commit_hash: Some("c".repeat(40)),
                ..Default::default()
            })
            .unwrap();
        let loc = json!({"physicalLocation":{"artifactLocation":{"uri":"sensitive.rs"},"region":{"startLine":12}},
            "logicalLocations":[{"name":"private_symbol"}]});
        let sample = json!({"version":"2.1.0","runs":[{"tool":{"driver":{"name":"demo"}},"results":[{
            "ruleId":"R","level":"error","message":{"text":"hidden message"},"locations":[loc],
            "codeFlows":[{"threadFlows":[{"locations":[{"location":loc,"kinds":["source"]},{"location":loc,"kinds":["call"]}]}]}]
        }]}]});
        let input = tmp.path().join("report.sarif");
        std::fs::write(&input, serde_json::to_vec(&sample).unwrap()).unwrap();
        let scan = || {
            let run = db.create_scan_run(&p.id, "sarif_import").unwrap();
            assert_eq!(
                streaming::import(&db, &input, &p, &run, &CancellationToken::new(), &|_| {})
                    .unwrap(),
                1
            );
            run.id
        };
        let a = scan();
        let b = scan();
        let conn = Connection::open(db_path).unwrap();
        let id: String = conn
            .query_row(
                "SELECT id FROM findings WHERE scan_run_id=?1",
                [&a],
                |row| row.get(0),
            )
            .unwrap();
        conn.execute(
            "UPDATE findings SET triage_note='internal note' WHERE id=?1",
            [&id],
        )
        .unwrap();
        let query = json!({"findingId":id,"scanRunId":b});
        let r = db.inspect_evidence(&p.id, query.clone()).unwrap();
        assert_eq!(r["record"]["trace"].as_array().unwrap().len(), 2);
        assert_eq!(r["record"]["trace"][1]["previous"], 0);
        assert_eq!(r["record"]["callSteps"], 1);
        assert_eq!(r["record"]["hasInvestigationNote"], true);
        assert_eq!(r["record"]["line"], 12);
        assert_eq!(
            r["record"]["resultMetadataDigest"].as_str().unwrap().len(),
            64
        );
        assert_eq!(r["rescan"]["state"], "observed_again");
        assert_eq!(r["proofs"]["after"]["state"], "unknown");
        for s in [
            "private_symbol",
            "sensitive.rs",
            "internal note",
            "hidden message",
        ] {
            assert!(!r.to_string().contains(s));
        }
        let mut with_claim = query.clone();
        let mut claim = r["claim"].clone();
        let now = claim
            .as_object_mut()
            .unwrap()
            .remove("now")
            .unwrap()
            .as_u64()
            .unwrap();
        claim.as_object_mut().unwrap().extend(
            json!({"id":"u1","producer":"p1","kind":"reproduced",
            "seen":now,"until":now+600,"complete":true})
            .as_object()
            .unwrap()
            .clone(),
        );
        with_claim["facts"] = json!([claim]);
        assert_eq!(
            inspect(&conn, &p.id, with_claim.clone()).unwrap()["proofs"]["after"]["state"],
            "observed"
        );
        conn.execute(
            "UPDATE scan_runs SET git_commit=?1 WHERE id=?2",
            params!["d".repeat(40), a],
        )
        .unwrap();
        let expired = inspect(&conn, &p.id, with_claim).unwrap();
        assert_eq!(expired["proofs"]["after"]["state"], "unknown");
        assert_eq!(expired["proofs"]["nodes"][0]["stale"], true);
        conn.execute(
            "UPDATE scan_runs SET source='scan_changed' WHERE id=?1",
            [&b],
        )
        .unwrap();
        assert_eq!(
            inspect(&conn, &p.id, query.clone()).unwrap()["rescan"]["state"],
            "unknown"
        );
        assert_eq!(inspect(&conn, "wrong", query), Err("not_found"));
    }
}
