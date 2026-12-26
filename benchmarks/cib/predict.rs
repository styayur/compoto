//! Fixed-input CIB evaluation. Run only via the documented ignored test.
use crate::fingerprint::{context_fingerprint, structured};
use crate::matching::{Candidate, FindingMatcher};
use crate::proposal::{propose, Evidence, Site};
use crate::security_ir::*;
use serde::Deserialize;
use serde_json::json;
use std::io::{BufRead, Write};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: String,
    old: Observation,
    current: Vec<Observation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    scanner: String,
    rule: String,
    path: String,
    symbol: String,
    code: String,
    message: String,
    version: String,
    line: u32,
    native: Option<String>,
}

impl Observation {
    fn legacy(&self, id: String) -> Candidate {
        let mut finding = Finding {
            id,
            scanner_id: self.scanner.clone(),
            rule_id: self.rule.clone(),
            message: self.message.clone(),
            native_fingerprint: self.native.clone(),
            location: Location {
                file_path: self.path.clone(),
                logical_locations: vec![self.symbol.clone()],
                region: Region {
                    start_line: self.line,
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        };
        finding.provenance.scanner_version = Some(self.version.clone());
        finding.fingerprints = structured(&finding);
        assert!((1..=2048).contains(&self.line));
        let source = format!("{}{}", "\n".repeat((self.line - 1) as usize), self.code);
        finding.fingerprints.context = context_fingerprint(&finding, &source);
        Candidate::from_finding(&finding)
    }
    fn evidence(&self) -> Evidence {
        Evidence {
            scanner: self.scanner.clone(),
            rule: self.rule.clone(),
            path: self.path.clone(),
            symbols: vec![self.symbol.clone()],
            native: self.native.clone(),
            site: Site::from_line(&self.code),
        }
    }
}

fn native_exact(previous: &Candidate, current: &[Candidate]) -> Option<usize> {
    for native in [true, false] {
        let mut matches = current.iter().enumerate().filter(|(_, c)| {
            if previous.rule_id != c.rule_id || previous.scanner_id != c.scanner_id {
                return false;
            }
            if native {
                previous.fingerprints.native.is_some()
                    && previous.fingerprints.native == c.fingerprints.native
            } else {
                !previous.fingerprints.exact.is_empty()
                    && previous.fingerprints.exact == c.fingerprints.exact
            }
        });
        if let Some((idx, c)) = matches.next() {
            if matches.next().is_none() && previous.symbols == c.symbols {
                return Some(idx);
            }
        }
    }
    None
}

#[test]
#[ignore = "requires independently generated CIB inputs, no labels"]
fn predict_frozen_cases() {
    let path = std::env::var_os("CIB_INPUT").unwrap();
    let scale: usize = std::env::var("CIB_SCALE")
        .unwrap_or("1".into())
        .parse()
        .unwrap();
    assert!(matches!(scale, 1 | 10 | 100));
    let output = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(std::env::var_os("CIB_OUTPUT").unwrap())
        .unwrap();
    let mut writer = std::io::BufWriter::new(output);
    let mut count = 0;
    for _ in 0..scale {
        let input = std::fs::File::open(&path).unwrap();
        for line in std::io::BufReader::new(input).lines() {
            let input: Input = serde_json::from_str(&line.unwrap()).unwrap();
            let start = Instant::now();
            let old = input.old.legacy("prior".into());
            let current: Vec<_> = input
                .current
                .iter()
                .enumerate()
                .map(|(i, c)| c.legacy(i.to_string()))
                .collect();
            let legacy_build_ns = start.elapsed().as_nanos();
            let start = Instant::now();
            let exact = native_exact(&old, &current);
            let exact_ns = start.elapsed().as_nanos();
            let start = Instant::now();
            let links = FindingMatcher::match_findings(&[old], &current);
            let legacy = links
                .first()
                .map(|m| m.current_finding_id.parse::<usize>().unwrap());
            let legacy_ns = start.elapsed().as_nanos();
            let start = Instant::now();
            let previous = input.old.evidence();
            let candidates: Vec<_> = input.current.iter().map(Observation::evidence).collect();
            let site_build_ns = start.elapsed().as_nanos();
            let start = Instant::now();
            let result = propose(&previous, &candidates);
            let proposal_ns = start.elapsed().as_nanos();
            writeln!(writer,"{}",json!({"id":input.id,"exact":exact,"legacy":legacy,"decision":result,
            "timeNs":{"legacy_build":legacy_build_ns,"exact":exact_ns,"legacy":legacy_ns,"site_build":site_build_ns,"proposal":proposal_ns}})).unwrap();
            count += 1;
        }
    }
    writer.flush().unwrap();
    println!("evaluated={count}");
    assert_eq!(count, 388 * scale);
}
