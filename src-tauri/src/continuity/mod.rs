//! Query-local invalidation of recorded evidence. External scanners never run here.
mod graph;

use crate::matching::Candidate;
use crate::security_ir::FindingProvenance;
use graph::{Digest, Fact, Graph, Summary};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

const VERSION: u64 = 1;
const LIMIT: usize = 4096;
const RECORD: &str = "invalid_record";
type Result<T> = std::result::Result<T, &'static str>;
type Rule = (String, String);

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Request {
    pub base_scan_run_id: String,
    pub scan_run_id: String,
}

fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control)
}

fn bytes<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|_| RECORD)
}

fn hash(domain: &[u8], data: &[u8]) -> Digest {
    let mut digest = blake3::Hasher::new();
    digest.update(b"compoto/continuity/v1\0");
    digest.update(domain);
    digest.update(&[0]);
    digest.update(data);
    *digest.finalize().as_bytes()
}

#[derive(Default)]
struct Objects {
    values: BTreeMap<Digest, Vec<u8>>,
    reused: usize,
    bytes: usize,
}

impl Objects {
    fn intern(&mut self, data: Vec<u8>) -> Result<Digest> {
        let id = hash(b"object", &data);
        if let Some(existing) = self.values.get(&id) {
            if existing != &data {
                return Err("conflicting_content");
            }
            self.reused += 1;
        } else {
            self.bytes += data.len();
            if self.bytes > 16 * 1024 * 1024 {
                return Err("field_budget_exceeded");
            }
            self.values.insert(id, data);
        }
        Ok(id)
    }
}

#[derive(PartialEq, Eq)]
struct Observation {
    rule: Rule,
    file: Digest,
    symbol: Digest,
    evidence: Digest,
    severity: u8,
}

struct Revision {
    git: Option<String>,
    source: String,
    scanners: BTreeSet<String>,
    facts: BTreeMap<String, Observation>,
    rules: BTreeMap<Rule, BTreeSet<Digest>>,
}

struct Budget {
    start: Instant,
    remaining: usize,
}

impl Budget {
    fn check(&self) -> Result<()> {
        if self.start.elapsed() >= Duration::from_secs(2) {
            return Err("time_budget_exceeded");
        }
        Ok(())
    }
    fn read<'a>(&mut self, row: &'a Row<'_>, i: usize, max: usize) -> Result<&'a str> {
        let value = row
            .get_ref(i)
            .map_err(|_| RECORD)?
            .as_str()
            .map_err(|_| RECORD)?;
        if value.len() > self.remaining || value.len() > max {
            return Err("field_budget_exceeded");
        }
        self.remaining -= value.len();
        Ok(value)
    }
}

impl Revision {
    fn load(
        db: &Connection,
        project: &str,
        run: &str,
        objects: &mut Objects,
        budget: &mut Budget,
    ) -> Result<Self> {
        budget.check()?;
        let meta = db
            .query_row(
                "SELECT status='completed' AND source IN ('scan','sarif_import'),
                CASE WHEN length(git_commit) IN (40,64) THEN git_commit END,
                CASE WHEN source IN ('scan','sarif_import') THEN source END,finding_count
            FROM scan_runs WHERE id=?1 AND project_id=?2",
                params![run, project],
                |r| {
                    Ok((
                        r.get::<_, bool>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| "query_failed")?
            .ok_or("not_found")?;
        if !meta.0 {
            return Err("full_scan_required");
        }
        let expected = usize::try_from(meta.3).map_err(|_| RECORD)?;
        if expected > LIMIT {
            return Err("observation_budget_exceeded");
        }
        let mut scanners = BTreeSet::new();
        let mut stmt = db.prepare(
            "SELECT scanner_id, status='completed' FROM scanner_runs WHERE scan_run_id=?1 LIMIT 257"
        ).map_err(|_| "query_failed")?;
        let mut rows = stmt.query([run]).map_err(|_| "query_failed")?;
        let mut count = 0;
        while let Some(row) = rows.next().map_err(|_| "query_failed")? {
            budget.check()?;
            count += 1;
            if count > 256 {
                return Err("scanner_budget_exceeded");
            }
            let scanner = budget.read(row, 0, 256)?;
            if scanner.trim().is_empty() || !row.get::<_, bool>(1).map_err(|_| RECORD)? {
                return Err("full_scan_required");
            }
            scanners.insert(scanner.to_owned());
        }
        if scanners.is_empty() {
            return Err("full_scan_required");
        }
        let mut revision = Self {
            scanners,
            git: meta
                .1
                .filter(|s| matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())),
            source: meta.2.ok_or(RECORD)?,
            facts: BTreeMap::new(),
            rules: BTreeMap::new(),
        };
        let mut stmt=db.prepare("SELECT f.identity_id,f.id,f.scanner_id,f.rule_id,f.file_path,f.candidate_json,
            f.provenance_json,f.severity,f.start_line,f.start_column,f.end_line,f.end_column,
            f.code_flows_json,f.related_locations_json,f.fixes_json,f.taxa_json
          FROM findings f JOIN finding_identities i ON f.identity_id=i.id AND i.project_id=f.project_id
          WHERE f.project_id=?1 AND f.scan_run_id=?2 LIMIT 4097").map_err(|_|"query_failed")?;
        let mut rows = stmt
            .query(params![project, run])
            .map_err(|_| "query_failed")?;
        while let Some(row) = rows.next().map_err(|_| "query_failed")? {
            budget.check()?;
            if revision.facts.len() >= LIMIT {
                return Err("observation_budget_exceeded");
            }
            let id = budget.read(row, 0, 128)?;
            let occurrence = budget.read(row, 1, 128)?;
            let scanner = budget.read(row, 2, 256)?;
            let rule = budget.read(row, 3, 1024)?;
            let path = budget.read(row, 4, 4096)?;
            let c: Candidate =
                serde_json::from_str(budget.read(row, 5, 16_384)?).map_err(|_| RECORD)?;
            let p: FindingProvenance =
                serde_json::from_str(budget.read(row, 6, 16_384)?).map_err(|_| RECORD)?;
            if !valid(id)
                || !valid(occurrence)
                || c.id != occurrence
                || c.scan_run_id != run
                || c.scanner_id != scanner
                || c.rule_id != rule
                || p.scan_run_id != run
                || p.scanner_id != scanner
                || !revision.scanners.contains(scanner)
                || rule.is_empty()
                || c.signature.is_empty()
            {
                return Err(RECORD);
            }
            let severity = match budget.read(row, 7, 16)? {
                "critical" => 4,
                "high" => 3,
                "medium" => 2,
                "low" => 1,
                "info" => 0,
                _ => return Err(RECORD),
            };
            let mut location = [0u64; 4];
            for (j, slot) in location.iter_mut().enumerate() {
                *slot = u64::try_from(row.get::<_, i64>(8 + j).map_err(|_| RECORD)?)
                    .map_err(|_| RECORD)?;
            }
            let mut evidence = Vec::new();
            for j in 12..16 {
                let value = budget.read(row, j, 65_536)?;
                if !serde_json::from_str::<Value>(value).is_ok_and(|v| v.is_array()) {
                    return Err(RECORD);
                }
                evidence.push(value);
            }
            let rule_id = (scanner.to_owned(), rule.to_owned());
            let descriptor = hash(
                b"rule",
                &bytes(&(
                    &p.rule_metadata_hash,
                    &p.scanner_version,
                    &p.adapter_version,
                    p.security_ir_version,
                ))?,
            );
            revision
                .rules
                .entry(rule_id.clone())
                .or_default()
                .insert(descriptor);
            let file = hash(
                b"file",
                &bytes(&(
                    path,
                    location,
                    &c.fingerprints.context,
                    &c.fingerprints.site,
                ))?,
            );
            let symbol = hash(b"symbol", &bytes(&c.symbols)?);
            let content = objects.intern(bytes(&(
                &rule_id,
                &c.signature,
                &c.fingerprints,
                &p.result_metadata_hash,
                &p.source_format,
                &evidence,
                severity,
            ))?)?;
            let item = Observation {
                rule: rule_id,
                file,
                symbol,
                evidence: content,
                severity,
            };
            if revision.facts.insert(id.into(), item).is_some() {
                return Err("ambiguous_identity");
            }
        }
        if revision.facts.len() != expected {
            return Err("incomplete_snapshot");
        }
        Ok(revision)
    }

    // Only identical topology can use the point update path. Ordinals are
    // stable across revisions because rule and identity keys are sorted.
    fn topology(&self, other: &Self) -> bool {
        self.rules.keys().eq(other.rules.keys())
            && self
                .facts
                .iter()
                .map(|(id, o)| (id, &o.rule))
                .eq(other.facts.iter().map(|(id, o)| (id, &o.rule)))
    }

    fn nodes(&self) -> Result<Vec<Fact>> {
        let mut parents = BTreeMap::new();
        let mut nodes = Vec::with_capacity(self.rules.len() + self.facts.len() * 3);
        for (rule, versions) in &self.rules {
            parents.insert(rule, nodes.len());
            nodes.push(Fact {
                file: hash(b"scanner-rule", &bytes(rule)?),
                symbol: [0; 32],
                evidence: hash(b"versions", &bytes(versions)?),
                severity: 0,
                parent: None,
            });
        }
        for (id, item) in &self.facts {
            let index = nodes.len();
            let parent = *parents.get(&item.rule).ok_or(RECORD)?;
            nodes.push(Fact {
                file: item.file,
                symbol: [0; 32],
                evidence: hash(b"identity", id.as_bytes()),
                severity: 0,
                parent: Some(parent),
            });
            nodes.push(Fact {
                file: [0; 32],
                symbol: item.symbol,
                evidence: [0; 32],
                severity: 0,
                parent: Some(index),
            });
            nodes.push(Fact {
                file: [0; 32],
                symbol: [0; 32],
                evidence: item.evidence,
                severity: item.severity,
                parent: Some(index + 1),
            });
        }
        Ok(nodes)
    }
}

fn same(a: &Fact, b: &Fact) -> bool {
    a.file == b.file
        && a.symbol == b.symbol
        && a.evidence == b.evidence
        && a.parent == b.parent
        && a.severity == b.severity
}

// Full oracle, separate encoding and topological traversal with no cache or dirty index.
fn full(inputs: &[Fact], rule: u64) -> (Vec<Summary>, [usize; 5]) {
    let mut tally = [0; 5];
    let mut results: Vec<Summary> = Vec::with_capacity(inputs.len());
    let mut bytes = Vec::with_capacity(192);
    for input in inputs {
        bytes.clear();
        bytes.extend_from_slice(b"compoto/priority/v1\0");
        bytes.extend_from_slice(&rule.to_le_bytes());
        bytes.extend_from_slice(&input.file);
        bytes.extend_from_slice(&input.symbol);
        bytes.extend_from_slice(&input.evidence);
        bytes.push(input.severity);
        let highest = if let Some(n) = input.parent {
            let dep = results[n];
            bytes.extend_from_slice(&(n as u64).to_le_bytes());
            bytes.extend_from_slice(&dep.digest);
            input.severity.max(dep.highest)
        } else {
            input.severity
        };
        tally[usize::from(highest)] += 1;
        results.push(Summary {
            digest: *blake3::hash(&bytes).as_bytes(),
            highest,
        });
    }
    (results, tally)
}

struct Saved {
    project: String,
    run: String,
    version: u64,
    graph: Graph,
}

#[derive(Default)]
pub(crate) struct Cache(Option<Saved>);

impl Cache {
    fn start(&mut self, project: &str, run: &str, nodes: &[Fact]) -> Result<(Graph, &'static str)> {
        let candidate = self
            .0
            .take()
            .filter(|s| s.project == project && s.run == run && s.version == VERSION);
        let status = if let Some(saved) = candidate {
            // The durable database is the authority even if a run ID is reused.
            let (values, counts) = full(nodes, VERSION);
            if saved.graph.values() == values && saved.graph.counts() == counts {
                return Ok((saved.graph, "validated"));
            }
            let (fresh, _) = Graph::recover(nodes.to_vec(), VERSION, &saved.graph.snapshot())?;
            return Ok((fresh, "recovered"));
        } else {
            "cold"
        };
        Ok((Graph::build(nodes.to_vec(), VERSION)?, status))
    }
}

fn totals(revision: &Revision, mut counts: [usize; 5]) -> Result<[usize; 5]> {
    counts[0] = counts[0]
        .checked_sub(revision.rules.len() + revision.facts.len() * 2)
        .ok_or("inconsistent_totals")?;
    if counts.iter().sum::<usize>() != revision.facts.len() {
        return Err("inconsistent_totals");
    }
    Ok(counts)
}
fn digest(g: &Graph) -> String {
    blake3::hash(&g.snapshot()).to_hex().to_string()
}

pub(crate) fn inspect(
    db: &Connection,
    project: &str,
    request: Request,
    cache: &mut Cache,
) -> Result<Value> {
    let Request {
        base_scan_run_id: base,
        scan_run_id: run,
    } = request;
    if !valid(&base) || !valid(&run) || base == run {
        return Err("invalid_arguments");
    }
    let mut budget = Budget {
        start: Instant::now(),
        remaining: 8 * 1024 * 1024,
    };
    let mut objects = Objects::default();
    let tx = db.unchecked_transaction().map_err(|_| "query_failed")?;
    let old = Revision::load(&tx, project, &base, &mut objects, &mut budget)?;
    let new = Revision::load(&tx, project, &run, &mut objects, &mut budget)?;
    if old.scanners != new.scanners {
        return Err("scanner_coverage_changed");
    }
    tx.commit().map_err(|_| "query_failed")?;
    let prior = old.nodes()?;
    let current = new.nodes()?;
    budget.check()?;
    let (mut graph, status) = cache.start(project, &base, &prior)?;
    let before = totals(&old, graph.counts())?;
    let prior_digest = digest(&graph);
    let added = new
        .facts
        .keys()
        .filter(|key| !old.facts.contains_key(*key))
        .count();
    let absent = old
        .facts
        .keys()
        .filter(|key| !new.facts.contains_key(*key))
        .count();
    let mut file = 0;
    let mut symbol = 0;
    let mut evidence = 0;
    let mut affected = 0;
    let mut examples = Vec::new();
    for (key, now) in &new.facts {
        if let Some(then) = old.facts.get(key) {
            file += usize::from(then.file != now.file);
            symbol += usize::from(then.symbol != now.symbol);
            evidence += usize::from(then.evidence != now.evidence);
            if then != now || old.rules.get(&then.rule) != new.rules.get(&now.rule) {
                affected += 1;
                if examples.len() < 8 {
                    examples.push(json!({
                        "identityDigest":blake3::Hash::from(hash(b"identity",key.as_bytes())).to_hex().to_string(),
                        "beforeEvidence":blake3::Hash::from(then.evidence).to_hex().to_string(),
                        "afterEvidence":blake3::Hash::from(now.evidence).to_hex().to_string(),
                        "ruleChanged":then.rule!=now.rule || old.rules.get(&then.rule)!=new.rules.get(&now.rule)
                    }));
                }
            }
        }
    }
    let rules = old
        .rules
        .keys()
        .chain(new.rules.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|id| old.rules.get(id) != new.rules.get(id))
        .count();
    let (method, direct, recomputed) = if old.topology(&new) {
        let edits = prior
            .iter()
            .zip(&current)
            .enumerate()
            .filter(|(_, (a, b))| !same(a, b))
            .map(|(i, (_, b))| (i, *b))
            .collect::<Vec<_>>();
        let touched = graph.update(VERSION, &edits)?;
        ("incremental", Some(edits.len()), touched)
    } else {
        graph = Graph::build(current.clone(), VERSION)?;
        ("full_rebuild", None, current.len())
    };
    budget.check()?;
    let (all, counts) = full(&current, VERSION);
    if graph.values() != all || graph.counts() != counts {
        return Err("inconsistent_recomputation");
    }
    let after = totals(&new, counts)?;
    let report = json!({
        "version":"compoto/continuity/v1","sourceVersion":env!("CARGO_PKG_VERSION"),
        "baseScanRunId":crate::secret_redaction::SecretRedactor::redact_text(&base),
        "scanRunId":crate::secret_redaction::SecretRedactor::redact_text(&run),
        "baseCommit":old.git,"commit":new.git,"baseSource":old.source,"source":new.source,
        "revisionScope":"recorded_workspace_head","reportOriginVerified":false,
        "matchingScannerIds":old.scanners.len(),"coverageVerified":false,
        "baseDigest":prior_digest,"digest":digest(&graph),"mode":method,"baseCache":status,
        "labels":["info","low","medium","high","critical"],"baseCounts":before,"counts":after,
        "added":added,"noLongerObserved":absent,"affectedShared":affected,
        "fileAnchorsChanged":file,"symbolAnchorsChanged":symbol,"evidenceChanged":evidence,"rulesChanged":rules,
        "nodes":current.len(),"directEdits":direct,"recomputed":recomputed,"reused":current.len()-recomputed,
        "uniqueEvidence":objects.values.len(),"deduplicated":objects.reused,"examples":examples,
        "verifiedByFullRecomputation":true,"scannerInvoked":false,"rescanMode":"full","canClose":false
    });
    budget.check()?;
    cache.0 = Some(Saved {
        project: project.into(),
        run,
        version: VERSION,
        graph,
    });
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security_ir::Project;
    use crate::storage::{streaming, Database};
    use std::path::Path;
    use tokio_util::sync::CancellationToken;

    fn scan(
        db: &Database,
        p: &Project,
        line: usize,
        severity: &str,
        version: &str,
        n: usize,
    ) -> String {
        let input = Path::new(&p.path).join("report.sarif");
        let results=(0..n).map(|i|json!({
            "ruleId":"study","level":severity,"message":{"text":format!("Synthetic observation {i}")},
            "locations":[{"physicalLocation":{"artifactLocation":{"uri":format!("file{i}.rs")},"region":{"startLine":line}},
                "logicalLocations":[{"name":"sample"}]}]
        })).collect::<Vec<_>>();
        let doc = json!({"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Demo","version":version}},"results":results}]});
        std::fs::write(&input, serde_json::to_vec(&doc).unwrap()).unwrap();
        let r = db.create_scan_run(&p.id, "sarif_import").unwrap();
        assert_eq!(
            streaming::import(db, &input, p, &r, &CancellationToken::new(), &|_| {}).unwrap(),
            n
        );
        r.id
    }

    fn project(dir: &Path, db: &Database) -> Project {
        db.open_project(&Project {
            id: "one".into(),
            path: dir.to_string_lossy().into(),
            name: "one".into(),
            branch: Some("study".into()),
            commit_hash: Some("a".repeat(40)),
            ..Default::default()
        })
        .unwrap()
    }

    fn pair(a: &str, b: &str) -> Request {
        Request {
            base_scan_run_id: a.into(),
            scan_run_id: b.into(),
        }
    }

    #[test]
    fn incrementally_projects_real_imports_and_recovers_from_stale_state() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("workspace.db");
        let db = Database::new(&path).unwrap();
        let p = project(tmp.path(), &db);
        let a = scan(&db, &p, 1, "warning", "one", 2);
        let b = scan(&db, &p, 10, "warning", "one", 2);
        let c = scan(&db, &p, 10, "warning", "one", 2);
        let d = scan(&db, &p, 10, "error", "two", 2);
        let e = scan(&db, &p, 10, "error", "two", 1);
        let conn = Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE scan_runs SET git_commit=?1 WHERE id=?2",
            params!["b".repeat(40), b],
        )
        .unwrap();
        let mut cache = Cache::default();
        let moved = inspect(&conn, &p.id, pair(&a, &b), &mut cache).unwrap();
        assert_eq!(moved["baseCommit"], "a".repeat(40));
        assert_eq!(moved["commit"], "b".repeat(40));
        assert_eq!(moved["fileAnchorsChanged"], 2);
        assert_eq!(moved["recomputed"], 6);
        assert_eq!(moved["reused"], 1);
        assert_eq!(moved["scannerInvoked"], false);
        assert_eq!(moved["canClose"], false);
        let repeated = inspect(&conn, &p.id, pair(&b, &c), &mut cache).unwrap();
        assert_eq!(repeated["baseCache"], "validated");
        assert_eq!(repeated["deduplicated"], 2);
        assert_eq!(repeated["recomputed"], 0);
        assert_eq!(repeated["baseDigest"], repeated["digest"]);
        cache.0.as_mut().unwrap().graph = Graph::build(vec![], VERSION).unwrap();
        let changed = inspect(&conn, &p.id, pair(&c, &d), &mut cache).unwrap();
        assert_eq!(changed["baseCache"], "recovered");
        assert_eq!(changed["rulesChanged"], 1);
        assert_eq!(changed["recomputed"], 7);
        assert_ne!(changed["baseCounts"], changed["counts"]);
        assert_eq!(changed["affectedShared"], 2);
        let removed = inspect(&conn, &p.id, pair(&d, &e), &mut cache).unwrap();
        assert_eq!(removed["mode"], "full_rebuild");
        assert_eq!(removed["noLongerObserved"], 1);
        assert_eq!(removed["canClose"], false);
        assert_eq!(removed["verifiedByFullRecomputation"], true);
    }

    #[test]
    fn stored_changes_revalidate_cache_and_rule_only_edits_invalidate_descendants() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("workspace.db");
        let db = Database::new(&path).unwrap();
        let p = project(tmp.path(), &db);
        let a = scan(&db, &p, 1, "warning", "one", 2);
        let b = scan(&db, &p, 1, "warning", "one", 2);
        let conn = Connection::open(&path).unwrap();
        let mut cache = Cache::default();
        let original = inspect(&conn, &p.id, pair(&a, &b), &mut cache).unwrap();
        assert_eq!(original["recomputed"], 0);
        let replacement = "1".repeat(64);
        conn.execute("UPDATE findings SET provenance_json=json_set(provenance_json,'$.ruleMetadataHash',?1) WHERE scan_run_id=?2",params![replacement,b]).unwrap();
        let refreshed = inspect(&conn, &p.id, pair(&b, &a), &mut cache).unwrap();
        assert_eq!(refreshed["baseCache"], "recovered");
        assert_eq!(refreshed["directEdits"], 1);
        assert_eq!(refreshed["recomputed"], 7);
        assert_eq!(refreshed["evidenceChanged"], 0);
        assert_eq!(refreshed["rulesChanged"], 1);
        assert_eq!(refreshed["counts"], refreshed["baseCounts"]);
        cache.0.as_mut().unwrap().version = VERSION + 1;
        let old_version = inspect(&conn, &p.id, pair(&a, &b), &mut cache).unwrap();
        assert_eq!(old_version["baseCache"], "cold");
        conn.execute("UPDATE findings SET candidate_json=json_set(candidate_json,'$.symbols',json_array('other')) WHERE scan_run_id=?1 AND rowid=(SELECT MIN(rowid) FROM findings WHERE scan_run_id=?1)",[&a]).unwrap();
        let symbol = inspect(&conn, &p.id, pair(&a, &b), &mut cache).unwrap();
        assert_eq!(symbol["symbolAnchorsChanged"], 1);
        assert_eq!(symbol["directEdits"], 2);
        conn.execute(
            "UPDATE scanner_runs SET status='failed' WHERE scan_run_id=?1",
            [&b],
        )
        .unwrap();
        assert!(db
            .inspect_continuity(&p.id, pair(&a, &b))
            .unwrap_err()
            .to_string()
            .contains("full_scan_required"));
        conn.execute(
            "UPDATE scanner_runs SET status='completed',scanner_id='other' WHERE scan_run_id=?1",
            [&b],
        )
        .unwrap();
        assert_eq!(inspect(&conn, &p.id, pair(&a, &b), &mut cache), Err(RECORD));
        conn.execute(
            "UPDATE scanner_runs SET scanner_id='demo' WHERE scan_run_id=?1",
            [&b],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO scanner_runs(id,scan_run_id,scanner_id,scanner_name,status,started_at)
            VALUES('extra',?1,'another','Another','completed','2026-12-01')",
            [&b],
        )
        .unwrap();
        assert_eq!(
            inspect(&conn, &p.id, pair(&a, &b), &mut cache),
            Err("scanner_coverage_changed")
        );
        conn.execute("DELETE FROM scanner_runs WHERE scan_run_id=?1", [&b])
            .unwrap();
        assert_eq!(
            inspect(&conn, &p.id, pair(&a, &b), &mut cache),
            Err("full_scan_required")
        );
    }

    #[test]
    fn refuses_cross_scope_partial_malformed_and_excessive_inputs() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("workspace.db");
        let db = Database::new(&path).unwrap();
        let p = project(tmp.path(), &db);
        let a = scan(&db, &p, 1, "warning", "one", 1);
        let b = scan(&db, &p, 1, "warning", "one", 1);
        let conn = Connection::open(&path).unwrap();
        let query = |project: &str| inspect(&conn, project, pair(&a, &b), &mut Cache::default());
        assert_eq!(query("other"), Err("not_found"));
        assert_eq!(
            inspect(&conn, &p.id, pair(&b, &b), &mut Cache::default()),
            Err("invalid_arguments")
        );
        conn.execute(
            "UPDATE scan_runs SET source='scan_changed' WHERE id=?1",
            [&b],
        )
        .unwrap();
        assert_eq!(query(&p.id), Err("full_scan_required"));
        conn.execute(
            "UPDATE scan_runs SET source='scan',finding_count=4097 WHERE id=?1",
            [&b],
        )
        .unwrap();
        assert_eq!(query(&p.id), Err("observation_budget_exceeded"));
        conn.execute("UPDATE scan_runs SET finding_count=2 WHERE id=?1", [&b])
            .unwrap();
        assert_eq!(query(&p.id), Err("incomplete_snapshot"));
        conn.execute("UPDATE scan_runs SET finding_count=1 WHERE id=?1", [&b])
            .unwrap();
        conn.execute(
            "UPDATE findings SET candidate_json='{}' WHERE scan_run_id=?1",
            [&b],
        )
        .unwrap();
        assert_eq!(query(&p.id), Err(RECORD));
    }
}
