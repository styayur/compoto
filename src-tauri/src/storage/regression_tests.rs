use super::tests::{finding, project};
use super::*;

#[test]
fn completing_legacy_timestamp_rows_preserves_strings_and_optional_duration() -> AppResult<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::new(&dir.path().join("timestamps.db"))?;
    let project = db.open_project(&project(dir.path()))?;
    for (started, has_duration) in [
        ("2020-01-01T08:00:00.123400+08:00", true),
        ("invalid legacy timestamp", false),
        ("9999-01-01T00:00:00+00:00", true),
    ] {
        let run = db.create_scan_run(&project.id, "scan")?;
        db.lock()?.execute(
            "UPDATE scan_runs SET started_at=?1 WHERE id=?2",
            params![started, run.id],
        )?;
        let completed = db.finish_scan_run(&run.id, ScanStatus::Completed)?;
        assert_eq!(completed.started_at, started);
        assert_eq!(completed.duration_ms.is_some(), has_duration);
        if started.starts_with("9999") {
            assert_eq!(completed.duration_ms, Some(0));
        }
        assert!(completed
            .finished_at
            .is_some_and(|value| value.ends_with("+00:00")));
    }
    Ok(())
}

#[test]
fn persisted_counts_backup_corruption_and_overflow_are_checked() -> AppResult<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("original.db");
    let db = Database::new(&path)?;
    let p = db.open_project(&project(dir.path()))?;
    let run = db.create_scan_run(&p.id, "scan")?;
    let f = finding(&p, &run.id, 10);
    db.insert_findings(std::slice::from_ref(&f))?;
    db.finish_scan_run(&run.id, ScanStatus::Completed)?;
    let identity = db.get_finding(&f.id)?.lifecycle.identity_id;
    drop(db);
    // Closing the sole connection checkpoints WAL before this own-fixture backup.
    let original = std::fs::read(&path)?;
    let backup = dir.path().join("backup.db");
    std::fs::copy(&path, &backup)?;
    let restored = Database::new(&backup)?;
    assert_eq!(restored.get_scan_run(&run.id)?.finding_count, 1);
    assert_eq!(restored.get_finding(&f.id)?.lifecycle.occurrence_count, 1);
    {
        let connection = restored.lock()?;
        connection.execute(
            "UPDATE scan_runs SET finding_count=-1 WHERE id=?1",
            [&run.id],
        )?;
    }
    assert!(restored.get_scan_run(&run.id).is_err());
    assert!(restored.list_scan_runs(&p.id, 10).is_err());
    {
        let connection = restored.lock()?;
        connection.execute(
            "UPDATE scan_runs SET finding_count=1 WHERE id=?1",
            [&run.id],
        )?;
        connection.execute(
            "UPDATE finding_identities SET occurrence_count=-1 WHERE id=?1",
            [&identity],
        )?;
    }
    assert!(restored.get_finding(&f.id).is_err());
    {
        let connection = restored.lock()?;
        connection.execute(
            "UPDATE finding_identities SET occurrence_count=?1 WHERE id=?2",
            params![i64::MAX, identity],
        )?;
    }
    let next = restored.create_scan_run(&p.id, "scan")?;
    let repeated = finding(&p, &next.id, 10);
    assert!(restored
        .insert_findings(std::slice::from_ref(&repeated))
        .is_err());
    assert!(
        restored.get_finding(&repeated.id).is_err(),
        "failed count encoding must roll back the finding transaction"
    );
    assert_eq!(
        restored.lock()?.query_row(
            "SELECT occurrence_count FROM finding_identities WHERE id=?1",
            [&identity],
            |row| row.get::<_, i64>(0)
        )?,
        i64::MAX
    );
    assert_eq!(
        std::fs::read(&path)?,
        original,
        "corrupt-backup tests must not alter the original fixture"
    );
    Ok(())
}

fn complete(db: &Database, run: &ScanRun) {
    db.upsert_scanner_run(&ScannerRun {
        id: Uuid::new_v4().to_string(),
        scan_run_id: run.id.clone(),
        scanner_id: "demo".into(),
        scanner_name: "Demo".into(),
        status: ScannerRunStatus::Completed,
        ..Default::default()
    })
    .expect("persist completed synthetic scanner run");
    db.finish_scan_run(&run.id, ScanStatus::Completed)
        .expect("finish synthetic fixture scan");
}

#[test]
fn lifecycle_corpus_preserves_triage_across_absence_and_reappearance() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let project = db.open_project(&project(dir.path())).unwrap();
    let expected: Vec<String> =
        serde_json::from_str(include_str!("../../../fixtures/diff/scenarios.json")).unwrap();
    let mut first_identity = String::new();
    let mut previous: Option<ScanRun> = None;
    let mut first_id = String::new();
    for (index, state) in expected.iter().enumerate() {
        let run = db.create_scan_run(&project.id, "scan").unwrap();
        let mut f = finding(&project, &run.id, 10 + index as u32 * 20);
        if index >= 2 {
            f.severity = Severity::Critical;
        }
        if state != "fixed" {
            db.insert_findings(std::slice::from_ref(&f)).unwrap();
        }
        complete(&db, &run);
        if state == "fixed" {
            assert_eq!(
                db.get_finding(&first_id).unwrap().lifecycle.state,
                DiffClass::Fixed
            );
            assert!(db
                .get_finding(&first_id)
                .unwrap()
                .lifecycle
                .fixed_at
                .is_some());
        } else {
            let actual = db.get_finding(&f.id).unwrap();
            assert_eq!(enum_string(&actual.lifecycle.state).unwrap(), *state);
            if index == 0 {
                first_identity = actual.lifecycle.identity_id.clone();
                first_id = actual.id.clone();
                db.update_triage(
                    &actual.id,
                    FindingStatus::AcceptedRisk,
                    Some("reviewed".into()),
                )
                .unwrap();
            } else {
                assert_eq!(actual.lifecycle.identity_id, first_identity);
                assert_eq!(actual.status, FindingStatus::AcceptedRisk);
                assert_eq!(actual.triage_note.as_deref(), Some("reviewed"));
                assert!(actual.lifecycle.matched_by.is_some());
            }
            if state == "reopened" {
                assert_eq!(actual.lifecycle.occurrence_count, 4);
                assert!(actual.lifecycle.reopened_at.is_some());
            }
        }
        if let Some(old) = previous {
            let diff = db
                .scan_diff(&project.id, &run.id, Some(&old.id))
                .unwrap()
                .unwrap();
            let count = match state.as_str() {
                "existing" => diff.existing_count,
                "changed" => diff.changed_count,
                "fixed" => diff.fixed_count,
                "reopened" => diff.reopened_count,
                _ => diff.new_count,
            };
            assert_eq!(count, 1, "{state}");
        }
        previous = Some(run);
    }
}

#[test]
fn scanner_version_round_trips_with_scan_history() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let project = db.open_project(&project(dir.path())).unwrap();
    let run = db.create_scan_run(&project.id, "scan").unwrap();
    let scanner_run = ScannerRun {
        id: Uuid::new_v4().to_string(),
        scan_run_id: run.id.clone(),
        scanner_id: "semgrep".into(),
        scanner_name: "Semgrep".into(),
        status: ScannerRunStatus::Completed,
        version: Some("1.95.0".into()),
        started_at: timestamps::now_rfc3339(),
        finished_at: Some(timestamps::now_rfc3339()),
        duration_ms: Some(42),
        error: None,
        logs: Vec::new(),
    };
    db.upsert_scanner_run(&scanner_run).unwrap();
    db.finish_scan_run(&run.id, ScanStatus::Completed).unwrap();

    let restored = db.get_scan_run(&run.id).unwrap();
    assert_eq!(restored.scanners.len(), 1);
    assert_eq!(restored.scanners[0].version.as_deref(), Some("1.95.0"));
}

#[test]
fn current_findings_use_latest_identity_and_exclude_fixed() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let project = db.open_project(&project(dir.path())).unwrap();

    let first_run = db.create_scan_run(&project.id, "scan").unwrap();
    db.insert_findings(&[finding(&project, &first_run.id, 10)])
        .unwrap();
    complete(&db, &first_run);

    let second_run = db.create_scan_run(&project.id, "scan").unwrap();
    let latest = finding(&project, &second_run.id, 10);
    db.insert_findings(std::slice::from_ref(&latest)).unwrap();
    complete(&db, &second_run);

    let current = db.current_findings(&project.id).unwrap();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].id, latest.id);

    let fixed_run = db.create_scan_run(&project.id, "scan").unwrap();
    complete(&db, &fixed_run);
    assert!(db.current_findings(&project.id).unwrap().is_empty());
}

#[test]
fn same_rule_collisions_have_independent_triage_and_identity() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let p = db.open_project(&project(dir.path())).unwrap();
    let r = db.create_scan_run(&p.id, "scan").unwrap();
    let a = finding(&p, &r.id, 10);
    let b = finding(&p, &r.id, 20);
    db.insert_findings(&[a.clone(), b.clone()]).unwrap();
    db.update_triage(&a.id, FindingStatus::FalsePositive, None)
        .unwrap();
    assert_eq!(db.get_finding(&b.id).unwrap().status, FindingStatus::New);
    assert_ne!(
        db.get_finding(&a.id).unwrap().lifecycle.identity_id,
        db.get_finding(&b.id).unwrap().lifecycle.identity_id
    );
    let next = db.create_scan_run(&p.id, "scan").unwrap();
    let current = finding(&p, &next.id, 50);
    db.insert_findings(std::slice::from_ref(&current)).unwrap();
    assert_eq!(
        db.get_finding(&current.id).unwrap().lifecycle.state,
        DiffClass::New
    );
}

#[test]
fn failed_partial_changed_and_uncovered_scans_do_not_fix_findings() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let p = db.open_project(&project(dir.path())).unwrap();
    let r = db.create_scan_run(&p.id, "scan").unwrap();
    let f = finding(&p, &r.id, 10);
    db.insert_findings(std::slice::from_ref(&f)).unwrap();
    complete(&db, &r);
    for (source, status) in [
        ("scan", ScanStatus::Failed),
        ("scan", ScanStatus::Partial),
        ("scan", ScanStatus::Cancelled),
        ("scan_changed", ScanStatus::Completed),
        ("scan", ScanStatus::Completed),
    ] {
        let next = db.create_scan_run(&p.id, source).unwrap();
        db.finish_scan_run(&next.id, status).unwrap();
        assert_ne!(
            db.get_finding(&f.id).unwrap().lifecycle.state,
            DiffClass::Fixed
        );
    }
}

#[test]
fn paginated_sql_filter_combinations_and_navigation() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let p = db.open_project(&project(dir.path())).unwrap();
    let run = db.create_scan_run(&p.id, "scan").unwrap();
    let findings = (0..31)
        .map(|i| {
            let mut f = finding(&p, &run.id, i + 1);
            f.message = format!("literal_% item {i}");
            f.cwe = vec!["CWE-89".into()];
            f
        })
        .collect::<Vec<_>>();
    db.insert_findings(&findings).unwrap();
    let filters = FindingFilters {
        project_id: Some(p.id),
        scan_run_id: Some(run.id),
        severities: vec![Severity::High],
        scanners: vec!["demo".into()],
        categories: vec![FindingCategory::Sast],
        statuses: vec![FindingStatus::New],
        search: Some("_%".into()),
        file_path: Some("src/".into()),
        rule_id: Some("rule.one".into()),
        cwe: Some("CWE-89".into()),
        diff_class: Some("new".into()),
    };
    let first = db.finding_page(&filters, 0, 10).unwrap();
    let second = db.finding_page(&filters, 10, 10).unwrap();
    assert_eq!(first.total, 31);
    assert_eq!(second.items.len(), 10);
    assert!(!first
        .items
        .iter()
        .any(|a| second.items.iter().any(|b| a.id == b.id)));
    assert_eq!(
        db.finding_navigation(&first.items[0].id).unwrap()["next"],
        first.items[1].id
    );
    assert_eq!(db.finding_page(&filters, 0, 10000).unwrap().limit, 500);
    assert!(!serde_json::to_string(&first).unwrap().contains("rawSarif"));
}

#[test]
fn artifacts_are_redacted_once_and_referenced_results_load_lazily() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let p = db.open_project(&project(dir.path())).unwrap();
    let run = db.create_scan_run(&p.id, "sarif_import").unwrap();
    let raw = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Demo"}},"results":[{"ruleId":"secret","message":{"text":"synthetic"},"properties":{"api_token":"SYNTHETIC_NOT_A_SECRET"}}]}]}"#;
    let log = crate::sarif::parse_sarif(raw).unwrap();
    let mut findings = crate::sarif::normalize_log(&log, dir.path(), &p.id, &run.id).unwrap();
    let artifact = db
        .insert_scan_artifact(&run.id, "demo", "sarif", raw)
        .unwrap();
    findings[0].raw_reference.as_mut().unwrap().artifact_id = artifact;
    db.insert_findings(&findings).unwrap();
    let detail = db.get_finding(&findings[0].id).unwrap();
    assert!(detail.raw_sarif["properties"]["api_token"]
        .as_str()
        .unwrap()
        .starts_with('•'));
    assert!(!db.scan_artifacts(&run.id).unwrap()[0].contains("SYNTHETIC_NOT_A_SECRET"));
    assert_eq!(
        db.lock()
            .unwrap()
            .query_row("SELECT raw_sarif_json FROM findings", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "null"
    );
}

#[test]
fn migration_preserves_v1_data_is_idempotent_and_rejects_future_versions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(schema::SCHEMA_SQL).unwrap();
    old.execute_batch(r#"
        INSERT INTO schema_migrations VALUES(1,'2026-01-01');
        INSERT INTO projects(id,name,path,last_opened_at,created_at) VALUES('p','old','legacy','2026-01-01','2026-01-01');
        INSERT INTO scan_runs(id,project_id,started_at,status) VALUES('s','p','2026-01-01','completed');
        INSERT INTO findings(id,scan_run_id,project_id,scanner_id,scanner_name,rule_id,title,message,severity,category,file_path,status,triage_note,workspace_fingerprint,location_json,raw_sarif_json)
        VALUES('f','s','p','demo','Demo','rule','title','message','high','sast','src/a.rs','confirmed','keep me','old-hash','{}','{}');
    "#).unwrap();
    drop(old);
    for _ in 0..2 {
        let db = Database::new(&path).unwrap();
        let f = db.get_finding("f").unwrap();
        assert_eq!(f.status, FindingStatus::Confirmed);
        assert_eq!(f.triage_note.as_deref(), Some("keep me"));
        assert!(!f.lifecycle.identity_id.is_empty());
        assert_eq!(f.lifecycle.occurrence_count, 1);
        assert_eq!(
            db.lock()
                .unwrap()
                .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert!(db.lock().unwrap().query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_findings_run_diff'",[],|r|r.get::<_,i64>(0)).unwrap()>0);
    }
    let conn = Connection::open(&path).unwrap();
    conn.execute("INSERT INTO schema_migrations VALUES(999,'future')", [])
        .unwrap();
    drop(conn);
    assert!(Database::new(&path).is_err());
    assert_eq!(
        Connection::open(path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM findings", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn migration_failure_rolls_back_instead_of_resetting_data() {
    let mut connection = Connection::open_in_memory().unwrap();
    connection.execute_batch(schema::SCHEMA_SQL).unwrap();
    connection
        .execute_batch("ALTER TABLE findings ADD COLUMN identity_id TEXT;")
        .unwrap();
    assert!(migrations::migrate(&mut connection).is_err());
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('findings') WHERE name='provenance_json'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
#[ignore = "manual benchmark; set DSW_BENCH_SARIF to a generated file"]
fn large_sarif_benchmark() {
    let path = std::env::var("DSW_BENCH_SARIF").expect("DSW_BENCH_SARIF");
    let source = std::fs::read_to_string(path).unwrap();
    let start = std::time::Instant::now();
    let log = crate::sarif::parse_sarif(&source).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(&dir.path().join("db")).unwrap();
    let p = db.open_project(&project(dir.path())).unwrap();
    let mut previous: Option<String> = None;
    for pass in 0..2 {
        let run = db.create_scan_run(&p.id, "sarif_import").unwrap();
        let artifact = db
            .insert_scan_artifact(&run.id, "benchmark", "sarif", &source)
            .unwrap();
        let mut findings = crate::sarif::normalize_log(&log, dir.path(), &p.id, &run.id).unwrap();
        for f in &mut findings {
            f.raw_reference.as_mut().unwrap().artifact_id = artifact.clone();
            f.raw_sarif = serde_json::Value::Null;
        }
        db.insert_findings(&findings).unwrap();
        complete(&db, &run);
        let query_start = std::time::Instant::now();
        let page = db
            .finding_page(
                &FindingFilters {
                    scan_run_id: Some(run.id.clone()),
                    ..Default::default()
                },
                0,
                100,
            )
            .unwrap();
        assert_eq!(page.total, findings.len());
        assert!(page.items.len() <= 100);
        println!(
            "pass={pass} findings={} total_elapsed_ms={} page_ms={} ipc_bytes={}",
            findings.len(),
            start.elapsed().as_millis(),
            query_start.elapsed().as_millis(),
            serde_json::to_vec(&page).unwrap().len()
        );
        if let Some(old) = previous {
            let diff = db.scan_diff(&p.id, &run.id, Some(&old)).unwrap().unwrap();
            assert_eq!(diff.existing_count, findings.len());
            assert!(diff.existing.len() <= 100);
        }
        previous = Some(run.id);
    }
}

#[test]
fn indexed_pages_preserve_order_and_offsets_on_reopen() -> AppResult<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("page.db");
    let db = Database::new(&path)?;
    let p = db.open_project(&project(dir.path()))?;
    let r = db.create_scan_run(&p.id, "scan")?;
    let mut rows = Vec::new();
    for i in 0..23 {
        let mut f = finding(&p, &r.id, 23 - i);
        if i % 3 == 0 {
            f.severity = Severity::Critical;
        }
        rows.push(f);
    }
    db.insert_findings(&rows)?;
    let filters = FindingFilters {
        scan_run_id: Some(r.id),
        ..Default::default()
    };
    db.lock()?
        .execute_batch("DROP INDEX idx_findings_scan_page")?;
    let old = db.list_findings(&filters)?;
    drop(db);
    let db = Database::new(&path)?;
    assert_eq!(old.len(), 23);
    for offset in (0..=25).step_by(5) {
        let page = db.finding_page(&filters, offset, 5)?;
        assert_eq!(page.total, old.len());
        let expected: Vec<_> = old.iter().skip(offset).take(5).collect();
        assert_eq!(
            serde_json::to_value(page.items)?,
            serde_json::to_value(expected)?
        );
    }
    Ok(())
}

#[test]
fn candidate_matches_cannot_join_triage_scopes() -> AppResult<()> {
    for method in [
        "context",
        "relocated",
        "reused native",
        "conflicting context",
        "lost symbol",
    ] {
        let dir = tempfile::tempdir()?;
        let db = Database::new(&dir.path().join("triage.db"))?;
        let p = db.open_project(&project(dir.path()))?;
        let a = db.create_scan_run(&p.id, "scan")?;
        let b = db.create_scan_run(&p.id, "scan")?;
        let mut old = finding(&p, &a.id, 3);
        let mut new = finding(&p, &b.id, 7);
        old.location.logical_locations = vec!["guard".into()];
        new.location.logical_locations = old.location.logical_locations.clone();
        match method {
            "lost symbol" => new.location.logical_locations.clear(),
            "conflicting context" => (),
            _ => new.location.file_path = "other.rs".into(),
        }
        if method == "reused native" {
            old.native_fingerprint = Some("same".into());
            new.native_fingerprint = old.native_fingerprint.clone();
        }
        old.fingerprints = crate::fingerprint::structured(&old);
        new.fingerprints = crate::fingerprint::structured(&new);
        if method == "context" || method == "conflicting context" {
            old.fingerprints.context = Some("old".into());
            new.fingerprints.context = Some(if method == "context" { "old" } else { "new" }.into());
        }
        let link = crate::matching::FindingMatcher::match_findings(
            &[crate::matching::Candidate::from_finding(&old)],
            &[crate::matching::Candidate::from_finding(&new)],
        );
        assert_eq!(link.len(), 1, "{method}");
        db.insert_findings(std::slice::from_ref(&old))?;
        db.update_triage(
            &old.id,
            FindingStatus::AcceptedRisk,
            Some("prior review".into()),
        )?;
        db.insert_findings(std::slice::from_ref(&new))?;
        let observed = db.get_finding(&new.id)?;
        assert_eq!(observed.status, FindingStatus::New, "{method}");
        assert!(observed.triage_note.is_none());
        assert_ne!(
            observed.lifecycle.identity_id,
            db.get_finding(&old.id)?.lifecycle.identity_id
        );
        db.update_triage(&new.id, FindingStatus::Confirmed, None)?;
        assert_eq!(db.get_finding(&old.id)?.status, FindingStatus::AcceptedRisk);
        assert_eq!(
            db.get_finding(&old.id)?.triage_note.as_deref(),
            Some("prior review")
        );
    }
    Ok(())
}

#[test]
fn source_proposals_remain_local_and_never_transfer_notes_or_risk() -> AppResult<()> {
    use crate::identity::Request;
    use serde_json::json;
    let root = tempfile::tempdir()?;
    let db = Database::new(&root.path().join("identity.db"))?;
    let p = db.open_project(&project(root.path()))?;
    let store = |file: &str,
                 symbol: &str,
                 code: &str,
                 kind: &str,
                 duplicate: bool|
     -> AppResult<(String, String)> {
        std::fs::write(root.path().join(file), code)?;
        let run = db.create_scan_run(&p.id, kind)?;
        let result = json!({"ruleId":"inbox","message":{"text":"Review this expression"},
            "locations":[{"physicalLocation":{"artifactLocation":{"uri":file},"region":{"startLine":1}},
                          "logicalLocations":[{"name":symbol,"fullyQualifiedName":symbol}]}]});
        let mut results = vec![result.clone()];
        if duplicate {
            results.push(result)
        }
        let log = serde_json::from_value(
            json!({"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Demo"}},"results":results}]}),
        )?;
        let findings = crate::sarif::normalize::normalize_log(&log, root.path(), &p.id, &run.id)?;
        assert!(findings[0].fingerprints.site.is_some());
        assert!(!serde_json::to_string(&findings[0].fingerprints)?.contains("member"));
        db.insert_findings(&findings)?;
        complete(&db, &run);
        Ok((run.id, findings[0].id.clone()))
    };
    let (a, old) = store("source.ts", "read", "member && allowed", "scan", false)?;
    db.update_triage(
        &old,
        FindingStatus::AcceptedRisk,
        Some("private decision".into()),
    )?;
    let inspect = |project: &str, target: &str| {
        db.inspect_identity(
            project,
            Request {
                finding_id: old.clone(),
                scan_run_id: target.into(),
            },
        )
    };
    assert_eq!(inspect(&p.id, &a)?["state"], "verified");
    let (b, new) = store("other.ts", "read", " (member&&allowed) ", "scan", false)?;
    let report = inspect(&p.id, &b)?;
    assert_eq!(report["state"], "candidate", "{report}");
    assert_eq!(report["inheritDisposition"], false);
    assert_eq!(report["linkedFindingId"], new);
    for secret in ["source.ts", "member", "other.ts", "private decision"] {
        assert!(!report.to_string().contains(secret));
    }
    assert!(inspect("another", &b).is_err());
    assert!(inspect(&p.id, "unknown").is_err());
    assert!(inspect(&p.id, &"a".repeat(129)).is_err());
    let current = db.get_finding(&new)?;
    assert_ne!(current.status, FindingStatus::AcceptedRisk);
    assert!(current.triage_note.is_none());
    assert_ne!(
        current.lifecycle.identity_id,
        db.get_finding(&old)?.lifecycle.identity_id
    );
    for (symbol, source, kind, duplicate, state) in [
        ("renamed", "member && allowed", "scan", false, "candidate"),
        ("read", "member || allowed", "scan", false, "conflict"),
        ("read", "member && allowed", "scan", true, "ambiguous"),
        (
            "read",
            "member && allowed",
            "scan_changed",
            false,
            "unknown",
        ),
    ] {
        let (scan, _) = store("source.ts", symbol, source, kind, duplicate)?;
        let result = inspect(&p.id, &scan)?;
        assert_eq!(result["state"], state, "{result}");
        assert_eq!(result["inheritDisposition"], false);
        if state != "candidate" {
            assert!(result["linkedFindingId"].is_null());
        }
    }
    assert_eq!(db.get_finding(&old)?.status, FindingStatus::AcceptedRisk);
    db.lock()?.execute(
        "UPDATE findings SET candidate_json='{}' WHERE id=?1",
        [&new],
    )?;
    assert!(inspect(&p.id, &b).is_err());
    Ok(())
}

#[test]
fn page_totals_follow_local_and_external_writes_and_filter_changes() -> AppResult<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("page-total.db");
    let db = Database::new(&path)?;
    let p = db.open_project(&project(dir.path()))?;
    let scan = db.create_scan_run(&p.id, "scan")?;
    let scope = FindingFilters {
        scan_run_id: Some(scan.id.clone()),
        ..Default::default()
    };
    let count = |s: &FindingFilters| db.finding_page(s, 0, 1).map(|page| page.total);
    assert_eq!(count(&scope)?, 0);
    let f = finding(&p, &scan.id, 7);
    db.insert_findings(std::slice::from_ref(&f))?;
    assert_eq!(count(&scope)?, 1);
    let mut another = finding(&p, &scan.id, 10);
    another.rule_id = "alternate".into();
    db.insert_findings(std::slice::from_ref(&another))?;
    assert_eq!(count(&scope)?, 2);
    assert_eq!(db.finding_page(&scope, 1, 1)?.items.len(), 1);
    assert_eq!(db.finding_page(&scope, 2, 1)?.total, 2);
    for narrowed in [
        FindingFilters {
            rule_id: Some("not-present".into()),
            ..scope.clone()
        },
        FindingFilters {
            project_id: Some("other".into()),
            ..scope.clone()
        },
        FindingFilters {
            search: Some("absent phrase".into()),
            ..scope.clone()
        },
        FindingFilters {
            scan_run_id: Some("other".into()),
            ..scope.clone()
        },
        FindingFilters {
            statuses: vec![FindingStatus::Confirmed],
            ..scope.clone()
        },
    ] {
        assert_eq!(count(&narrowed)?, 0);
        assert_eq!(count(&scope)?, 2);
    }
    let mut external = Connection::open(path)?;
    let writer = external.transaction()?;
    writer.execute("DELETE FROM findings WHERE id=?1", [&another.id])?;
    assert_eq!(
        count(&scope)?,
        2,
        "other writers' uncommitted changes are invisible"
    );
    writer.commit()?;
    let page = db.finding_page(&scope, 0, 10)?;
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].id, f.id);
    assert_eq!(db.finding_page(&scope, 0, 10)?.items[0].title, f.title);
    let writer = external.transaction()?;
    writer.execute(
        "UPDATE findings SET title='uncommitted' WHERE id=?1",
        [&f.id],
    )?;
    assert_eq!(db.finding_page(&scope, 0, 10)?.items[0].title, f.title);
    writer.commit()?;
    assert_eq!(
        db.finding_page(&scope, 0, 10)?.items[0].title,
        "uncommitted"
    );
    db.lock()?
        .execute("UPDATE findings SET title='local' WHERE id=?1", [&f.id])?;
    assert_eq!(db.finding_page(&scope, 0, 10)?.items[0].title, "local");
    assert!(db
        .last_page
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .page
        .is_some());
    external.execute(
        "UPDATE findings SET triage_note='do not retain' WHERE id=?1",
        [&f.id],
    )?;
    assert_eq!(
        db.finding_page(&scope, 0, 10)?.items[0]
            .triage_note
            .as_deref(),
        Some("do not retain")
    );
    assert!(db
        .last_page
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .page
        .is_none());
    external.execute(
        "UPDATE findings SET triage_note=NULL,title=?1 WHERE id=?2",
        params!["a".repeat(262145), f.id],
    )?;
    assert_eq!(db.finding_page(&scope, 0, 10)?.items[0].title.len(), 262145);
    assert!(db
        .last_page
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .page
        .is_none());
    external.execute("UPDATE findings SET title='fresh' WHERE id=?1", [&f.id])?;
    assert_eq!(db.finding_page(&scope, 0, 1)?.items[0].title, "fresh");
    db.lock()?
        .execute("DELETE FROM findings WHERE id=?1", [&f.id])?;
    assert_eq!(count(&scope)?, 0);
    Ok(())
}
