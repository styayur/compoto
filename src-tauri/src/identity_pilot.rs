//! Synthetic CIB development split. Calls the original matcher directly.
use crate::fingerprint::{context_fingerprint, structured};
use crate::matching::{Candidate, FindingMatcher};
use crate::security_ir::{Finding, Location, Region};
use serde::Deserialize;

#[derive(Deserialize, Clone)]
struct Observation {
    path: String,
    symbol: String,
    code: String,
    rule: String,
    version: String,
    line: u32,
    native: Option<String>,
}

#[derive(Deserialize)]
struct Pair {
    name: String,
    same: bool,
    old: Observation,
    new: Observation,
    duplicate: bool,
}

fn occurrence(o: &Observation, id: &str) -> Candidate {
    let mut f = Finding {
        id: id.into(),
        scanner_id: "synthetic".into(),
        rule_id: o.rule.clone(),
        message: "check authorization".into(),
        cwe: vec!["CWE-863".into()],
        native_fingerprint: o.native.clone(),
        location: Location {
            file_path: o.path.clone(),
            logical_locations: vec![o.symbol.clone()],
            region: Region {
                start_line: o.line,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    f.provenance.scanner_version = Some(o.version.clone());
    f.fingerprints = structured(&f);
    f.fingerprints.context = context_fingerprint(
        &f,
        &format!(
            "{}{}",
            "\n".repeat(o.line.saturating_sub(1) as usize),
            o.code
        ),
    );
    Candidate::from_finding(&f)
}

// Synthetic Boolean token DSL. Keep operands, side effects and operator identity.
// No general-purpose source language parsing is claimed here.
fn tokens(s: &str) -> Option<Vec<&str>> {
    let fields: Vec<_> = s.split_whitespace().collect();
    if fields.len() != 3
        || !["&&", "||"].contains(&fields[1])
        || [fields[0], fields[2]]
            .iter()
            .any(|f| !f.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        return None;
    }
    Some(fields)
}

#[test]
fn identity_development_cases() {
    let cases: Vec<Pair> = serde_json::from_str(include_str!("../../research/cib.json")).unwrap();
    let mut rows = vec![];
    for p in cases {
        let before = occurrence(&p.old, "previous");
        let mut after = vec![occurrence(&p.new, "current")];
        if p.duplicate {
            after.push(occurrence(&p.new, "other"));
        }
        let start = std::time::Instant::now();
        let exact = after.len() == 1
            && before.rule_id == after[0].rule_id
            && before.fingerprints.exact == after[0].fingerprints.exact
            && before.symbols == after[0].symbols;
        let matched = FindingMatcher::match_findings(&[before], &after);
        let baseline_ns = start.elapsed().as_nanos();
        let start = std::time::Instant::now();
        let decision = match (tokens(&p.old.code), tokens(&p.new.code)) {
            _ if p.old.rule != p.new.rule => "conflict",
            _ if p.duplicate => "ambiguous",
            (Some(a), Some(b)) if a != b => "conflict",
            (Some(_), Some(_)) if p.old.symbol == p.new.symbol || p.old.path == p.new.path => {
                "candidate"
            }
            _ => "unknown",
        };
        rows.push(serde_json::json!({
            "case":p.name,"same":p.same,"exact":exact,"legacy":!matched.is_empty(),
            "proposal":decision,"legacy_and_exact_ns":baseline_ns,"proposal_ns":start.elapsed().as_nanos(),
            "method":matched.first().map(|m|&m.method)
        }));
    }
    for method in ["exact", "legacy", "proposal"] {
        let mut tp = 0;
        let mut fp = 0;
        let positives = rows.iter().filter(|r| r["same"] == true).count();
        for row in &rows {
            if row[method] == true || row[method] == "candidate" {
                if row["same"] == true {
                    tp += 1;
                } else {
                    fp += 1;
                }
            }
        }
        println!(
            "CIB {}",
            serde_json::json!({"method":method,"tp":tp,"fp":fp,"truth":positives,
            "rejections":rows.len()-tp-fp,"attempts":rows.len(),"precision":tp as f64/(tp+fp) as f64,
            "recall":tp as f64/positives as f64})
        );
    }
    for row in rows {
        println!("CIB {row}");
    }
}
