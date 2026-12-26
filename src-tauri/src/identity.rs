//! Read-only comparison of two recorded scans. A result is never a write capability.
use crate::matching::Candidate;
use crate::proposal::{self, Decision, Evidence, State};
use crate::secret_redaction::SecretRedactor;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Request {
    pub finding_id: String,
    pub scan_run_id: String,
}

type Result<T> = std::result::Result<T, &'static str>;

fn identifier(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control)
}

struct Observation {
    id: String,
    run: String,
    facts: Evidence,
}

fn decode(row: &Row<'_>, remaining: &mut usize) -> Result<Observation> {
    let mut field = |index: usize, limit: usize| -> Result<String> {
        let s = row
            .get_ref(index)
            .map_err(|_| "invalid_record")?
            .as_str()
            .map_err(|_| "invalid_record")?;
        if s.len() > limit || s.len() > *remaining {
            return Err("field_budget_exceeded");
        }
        *remaining -= s.len();
        Ok(s.to_owned())
    };
    let id = field(0, 128)?;
    let run = field(1, 128)?;
    let scanner = field(2, 256)?;
    let rule = field(3, 1024)?;
    let path = field(4, 4096)?;
    let raw = field(5, 16_384)?;
    let c: Candidate = serde_json::from_str(&raw).map_err(|_| "invalid_record")?;
    if !identifier(&id)
        || !identifier(&run)
        || c.id != id
        || c.scan_run_id != run
        || c.scanner_id != scanner
        || c.rule_id != rule
    {
        return Err("invalid_record");
    }
    if let Some(site) = &c.fingerprints.site {
        if site.digest.len() != 64
            || !site.digest.bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(site.form.as_str(), "boolean_guard_v1" | "literal_line_v1")
        {
            return Err("invalid_record");
        }
    }
    let facts = Evidence {
        scanner,
        rule,
        path,
        symbols: c.symbols,
        native: c.fingerprints.native,
        site: c.fingerprints.site,
    };
    Ok(Observation { id, run, facts })
}

pub(crate) fn inspect(db: &Connection, project: &str, request: Request) -> Result<Value> {
    let Request {
        finding_id,
        scan_run_id,
    } = request;
    if !identifier(&finding_id) || !identifier(&scan_run_id) {
        return Err("invalid_arguments");
    }
    let tx = db.unchecked_transaction().map_err(|_| "query_failed")?;
    let mut remaining = 8 * 1024 * 1024;
    let (old, source_complete) = {
        let mut stmt = tx
            .prepare(
                "SELECT f.id,f.scan_run_id,f.scanner_id,f.rule_id,f.file_path,f.candidate_json,
                    (s.status='completed' AND s.source<>'scan_changed')
             FROM findings f JOIN scan_runs s ON s.id=f.scan_run_id AND s.project_id=f.project_id
             WHERE f.id=?1 AND f.project_id=?2",
            )
            .map_err(|_| "query_failed")?;
        let mut rows = stmt
            .query(params![finding_id, project])
            .map_err(|_| "query_failed")?;
        let row = rows
            .next()
            .map_err(|_| "query_failed")?
            .ok_or("not_found")?;
        (
            decode(row, &mut remaining)?,
            row.get::<_, bool>(6).map_err(|_| "invalid_record")?,
        )
    };
    let complete=tx.query_row("SELECT status='completed' AND source<>'scan_changed' FROM scan_runs WHERE id=?1 AND project_id=?2",params![scan_run_id,project],|row|row.get::<_,bool>(0)).optional().map_err(|_|"query_failed")?.ok_or("not_found")?;
    let mut ids = Vec::new();
    let decision = if old.run == scan_run_id {
        ids.push(old.id.clone());
        proposal::same_occurrence()
    } else if !complete || !source_complete {
        Decision::decline(State::Unknown, "incomplete_scan")
    } else {
        // Restrict by origin in SQL, then fetch one extra row to detect truncation.
        // Do not infer uniqueness from a page of results.
        let mut stmt = tx
            .prepare(
                "SELECT id,scan_run_id,scanner_id,rule_id,file_path,candidate_json
             FROM findings WHERE project_id=?1 AND scan_run_id=?2 AND scanner_id=?3 AND rule_id=?4
             ORDER BY rowid LIMIT 4097",
            )
            .map_err(|_| "query_failed")?;
        let mut rows = stmt
            .query(params![
                project,
                scan_run_id,
                old.facts.scanner,
                old.facts.rule
            ])
            .map_err(|_| "query_failed")?;
        let mut candidates = Vec::new();
        while let Some(row) = rows.next().map_err(|_| "query_failed")? {
            let target = decode(row, &mut remaining)?;
            ids.push(target.id);
            candidates.push(target.facts);
        }
        proposal::propose(&old.facts, &candidates)
    };
    let link = decision
        .index
        .and_then(|i| ids.get(i))
        .map(|s| SecretRedactor::redact_text(s));
    Ok(
        json!({"algorithm":"compoto/identity/site-v1","version":env!("CARGO_PKG_VERSION"),
        "findingId":SecretRedactor::redact_text(&old.id),"sourceScanRunId":SecretRedactor::redact_text(&old.run),
        "scanRunId":SecretRedactor::redact_text(&scan_run_id),"linkedFindingId":link,
        "state":decision.state,"reasons":decision.reasons,"examined":ids.len(),
        "inheritDisposition":decision.inherit_disposition}),
    )
}
