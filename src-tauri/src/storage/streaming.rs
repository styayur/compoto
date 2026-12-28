//! Disk-backed import and global SQL matching; cancellation rolls back all durable changes.
use super::*;
use crate::matching::Candidate;
use crate::sarif::streaming::{check_cancel, ImportProgress, Staged};
use crate::sql_integer::{encode_index, read_index};
use tokio_util::sync::CancellationToken;

pub fn import(
    database: &Database,
    path: &Path,
    project: &Project,
    run: &ScanRun,
    cancel: &CancellationToken,
    progress: &dyn Fn(ImportProgress),
) -> AppResult<usize> {
    let emit = |phase: &str, processed, total| {
        progress(ImportProgress {
            import_id: run.id.clone(),
            phase: phase.into(),
            processed,
            total,
        })
    };
    let mut staged = crate::sarif::streaming::stage(path, cancel, &|n| emit("parsing", n, None))?;
    emit("normalizing", 0, Some(staged.count));
    let count = staged.count;
    normalize(&mut staged, project, run, cancel, &|n| {
        emit("normalizing", n, Some(count))
    })?;
    check_cancel(cancel)?;
    emit("matching", 0, Some(staged.count));
    commit(database, &staged, project, run, cancel, &|n| {
        emit("committing", n, Some(staged.count))
    })?;
    emit("completed", staged.count, Some(staged.count));
    Ok(staged.count)
}

fn normalize(
    staged: &mut Staged,
    project: &Project,
    run: &ScanRun,
    cancel: &CancellationToken,
    progress: &dyn Fn(usize),
) -> AppResult<()> {
    let tx = staged.connection.transaction()?;
    let mut total = 0usize;
    for ri in 0..staged.runs {
        let header: String = tx.query_row(
            "SELECT header FROM runs WHERE idx=?1",
            [encode_index(ri)?],
            |r| r.get(0),
        )?;
        let producer = serde_json::from_str(&header)?;
        let mut log = crate::sarif::SarifLog {
            version: "2.1.0".into(),
            runs: vec![producer],
            ..Default::default()
        };
        let mut statement =
            tx.prepare("SELECT idx,raw,native FROM results WHERE run=?1 ORDER BY idx")?;
        let mut rows = statement.query([encode_index(ri)?])?;
        let mut insert =
            tx.prepare("INSERT INTO normalized(id,finding,candidate) VALUES(?1,?2,?3)")?;
        // Bounded batches amortize scanner metadata and consecutive source reads.
        // A single oversized result is still processed in isolation. Preserve
        // the report's exact indices even across batch and run boundaries.
        let mut pending = rows.next()?;
        while pending.is_some() {
            let mut batch_bytes = 0usize;
            let mut origins = Vec::new();
            log.runs[0].results.clear();
            while let Some(row) = pending {
                check_cancel(cancel)?;
                let raw = row
                    .get_ref(1)?
                    .as_str()
                    .map_err(|_| AppError::Sarif("Invalid staged JSON".into()))?;
                if !origins.is_empty()
                    && (origins.len() >= 32 || raw.len().saturating_add(batch_bytes) > 64 * 1024)
                {
                    break;
                }
                batch_bytes += raw.len();
                origins.push((read_index(row, 0)?, row.get::<_, Option<String>>(2)?));
                log.runs[0].results.push(serde_json::from_str(raw)?);
                pending = rows.next()?;
            }
            let findings = crate::sarif::normalize::normalize_staged(
                &log,
                Path::new(&project.path),
                &project.id,
                &run.id,
            )?;
            if findings.len() != origins.len() {
                return Err(AppError::Sarif("Incomplete normalized results".into()));
            }
            for (mut f, (index, native)) in findings.into_iter().zip(origins) {
                check_cancel(cancel)?;
                f.native_fingerprint = native;
                f.fingerprints.native = f.native_fingerprint.clone();
                if let Some(reference) = &mut f.raw_reference {
                    reference.run_index = ri;
                    reference.result_index = index;
                }
                let candidate = Candidate::from_finding(&f);
                insert.execute(params![
                    f.id,
                    serde_json::to_string(&f)?,
                    serde_json::to_string(&candidate)?
                ])?;
                total += 1;
                if total.is_multiple_of(256) {
                    progress(total);
                }
            }
        }
    }
    check_cancel(cancel)?;
    tx.commit()?;
    Ok(())
}

fn commit(
    database: &Database,
    staged: &Staged,
    project: &Project,
    run: &ScanRun,
    cancel: &CancellationToken,
    progress: &dyn Fn(usize),
) -> AppResult<()> {
    let mut connection = database.lock()?;
    connection.execute(
        "ATTACH DATABASE ?1 AS import_stage",
        [staged.path().to_string_lossy().as_ref()],
    )?;
    // Temporary tables spill to disk; cap the main page cache for large identity histories.
    connection.execute_batch("PRAGMA temp_store=FILE; PRAGMA cache_size=-8192;")?;
    let interrupt = cancel.clone();
    let result = (|| -> AppResult<()> {
        connection.progress_handler(10_000, Some(move || interrupt.is_cancelled()))?;
        let tx = connection.transaction()?;
        tx.execute_batch("CREATE TEMP TABLE import_matches(current_id TEXT PRIMARY KEY,previous_id TEXT UNIQUE,method TEXT);")?;
        let previous_count: usize = tx.query_row(
            "SELECT count(*) FROM finding_identities WHERE project_id=?1",
            [&project.id],
            |row| read_index(row, 0),
        )?;
        for (table, source) in [
            (
                "import_current",
                "SELECT id,candidate FROM import_stage.normalized",
            ),
            (
                "import_previous",
                "SELECT id,candidate_json AS candidate FROM finding_identities WHERE project_id=?1",
            ),
        ] {
            // Avoid staging a second copy of every candidate on the first import.
            if table == "import_current" && previous_count == 0 {
                continue;
            }
            // The previous ID is unique in import_matches. Fetch its typed
            // candidate with the lifecycle instead of duplicating the JSON.
            let sql=format!("CREATE TEMP TABLE {table} AS SELECT id,
                CASE WHEN COALESCE(json_extract(candidate,'$.fingerprints.native'),'')<>'' THEN json_array(json_extract(candidate,'$.scannerId'),json_extract(candidate,'$.ruleId'),json_extract(candidate,'$.fingerprints.native')) END AS native,
                CASE WHEN COALESCE(json_extract(candidate,'$.fingerprints.exact'),'')<>'' THEN json_array(json_extract(candidate,'$.scannerId'),json_extract(candidate,'$.ruleId'),json_extract(candidate,'$.fingerprints.exact')) END AS exact,
                CASE WHEN COALESCE(json_extract(candidate,'$.fingerprints.context'),'')<>'' THEN json_array(json_extract(candidate,'$.scannerId'),json_extract(candidate,'$.ruleId'),json_extract(candidate,'$.fingerprints.context')) END AS context,
                CASE WHEN COALESCE(json_extract(candidate,'$.fingerprints.semantic'),'')<>'' THEN json_array(json_extract(candidate,'$.scannerId'),json_extract(candidate,'$.ruleId'),json_extract(candidate,'$.fingerprints.semantic')) END AS semantic,
                json_extract(candidate,'$.symbols') AS symbols FROM ({source})");
            if table == "import_previous" {
                tx.execute(&sql, [&project.id])?;
            } else {
                tx.execute(&sql, [])?;
            }
        }
        // Each accepted pair consumes one unique key on both sides. Once
        // either side is exhausted, later passes cannot create another pair.
        let mut unmatched = previous_count.min(staged.count);
        for (key, method) in [
            ("native", "native"),
            ("exact", "exact"),
            ("context", "context"),
            ("semantic", "relocated"),
        ] {
            check_cancel(cancel)?;
            if unmatched == 0 {
                break;
            }
            // HAVING restricts each group to one row. Carry its symbols with
            // its ID instead of doing two random lookups per unique match.
            // Count the entire unmatched scan at every stage, never a page/batch in isolation.
            let added = tx.execute(&format!("INSERT INTO import_matches
                WITH c AS (SELECT MIN(id) id,MIN(symbols) symbols,{key} k FROM import_current WHERE {key} IS NOT NULL AND id NOT IN(SELECT current_id FROM import_matches) GROUP BY {key} HAVING COUNT(*)=1),
                p AS (SELECT MIN(id) id,MIN(symbols) symbols,{key} k FROM import_previous WHERE {key} IS NOT NULL AND id NOT IN(SELECT previous_id FROM import_matches) GROUP BY {key} HAVING COUNT(*)=1)
                SELECT c.id,p.id,?1 FROM c JOIN p USING(k)
                WHERE c.symbols='[]' OR p.symbols='[]' OR c.symbols=p.symbols"),[method])?;
            unmatched = unmatched
                .checked_sub(added)
                .ok_or_else(|| AppError::InvalidInput("Invalid one-to-one match count".into()))?;
        }
        check_cancel(cancel)?;
        let artifact = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO scan_artifacts(id,scan_run_id,scanner_id,format,raw_sarif,created_at) VALUES(?1,?2,'import','sarif',?3,?4)",params![artifact,run.id,staged.header.to_string(),timestamps::now_rfc3339()])?;
        // Copy raw records in stage order within the same cancellable transaction.
        let copied = tx.execute(
            "INSERT INTO scan_artifact_results(artifact_id,run_index,result_index,raw_json)
             SELECT ?1,run,idx,raw FROM import_stage.results",
            [&artifact],
        )?;
        if copied != staged.count {
            return Err(AppError::Sarif("Incomplete staged results".into()));
        }
        let mut count = 0usize;
        let mut prior=tx.prepare("SELECT id,first_seen,last_seen,occurrence_count,fixed_at,reopened_at,state,status,note,candidate_json FROM finding_identities WHERE id=?1 AND project_id=?2")?;
        let mut statement=tx.prepare("SELECT n.finding,n.candidate,m.previous_id,m.method FROM import_stage.normalized n LEFT JOIN import_matches m ON m.current_id=n.id ORDER BY n.seq")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            check_cancel(cancel)?;
            let mut finding: Finding = serde_json::from_str(&row.get::<_, String>(0)?)?;
            let candidate: Candidate = serde_json::from_str(&row.get::<_, String>(1)?)?;
            let identity: Option<String> = row.get(2)?;
            let previous = if let Some(id) = identity {
                Some(prior.query_row(params![id, project.id], |r| {
                    Ok((
                        decode::<Candidate>(r.get(9)?)?,
                        FindingLifecycle {
                            identity_id: r.get(0)?,
                            first_seen: r.get(1)?,
                            last_seen: r.get(2)?,
                            occurrence_count: read_index(r, 3)?,
                            fixed_at: r.get(4)?,
                            reopened_at: r.get(5)?,
                            state: parse_enum(&r.get::<_, String>(6)?),
                            matched_by: None,
                        },
                        parse_enum(&r.get::<_, String>(7)?),
                        r.get(8)?,
                    ))
                })?)
            } else {
                None
            };
            let matched = if let Some(old) = &previous {
                let method: MatchMethod =
                    serde_json::from_value(serde_json::Value::String(row.get(3)?))?;
                Some(FindingMatch {
                    previous_finding_id: old.0.id.clone(),
                    previous_scan_run_id: old.0.scan_run_id.clone(),
                    current_finding_id: finding.id.clone(),
                    confidence: match method {
                        MatchMethod::Native | MatchMethod::Exact => MatchConfidence::Exact,
                        MatchMethod::Context => MatchConfidence::Strong,
                        MatchMethod::Relocated => MatchConfidence::Weak,
                    },
                    method,
                })
            } else {
                None
            };
            let reference = finding
                .raw_reference
                .as_mut()
                .ok_or_else(|| AppError::Sarif("Missing result reference".into()))?;
            reference.artifact_id = artifact.clone();
            let (assigned, encoded) = lifecycle::assign_one(
                &tx,
                &finding,
                &candidate,
                previous.as_ref(),
                matched.as_ref(),
                &run.started_at,
            )?;
            persist::finding_with_candidate(&tx, &finding, &assigned, &encoded)?;
            count += 1;
            if count.is_multiple_of(256) {
                progress(count);
            }
        }
        drop(rows);
        drop(statement);
        drop(prior);
        for header in staged.header["runs"].as_array().into_iter().flatten() {
            let driver = &header["tool"]["driver"];
            let name = driver["name"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Unknown scanner");
            let scanner = crate::sarif::normalize::slugify(name);
            tx.execute("INSERT INTO scanner_runs(id,scan_run_id,scanner_id,scanner_name,status,started_at,finished_at,logs_json) VALUES(?1,?2,?3,?4,'completed',?5,?6,'[]')",params![Uuid::new_v4().to_string(),run.id,scanner,name,run.started_at,timestamps::now_rfc3339()])?;
        }
        let now = timestamps::now();
        let duration = timestamps::elapsed_milliseconds(&run.started_at, now).unwrap_or_default();
        tx.execute("UPDATE scan_runs SET status='completed',finished_at=?1,finding_count=?2,duration_ms=?3 WHERE id=?4",params![timestamps::format_rfc3339(now),encode_index(count)?,duration,run.id])?;
        lifecycle::finalize(&tx, &run.id, &ScanStatus::Completed)?;
        check_cancel(cancel)?;
        tx.commit()?;
        Ok(())
    })();
    let reset = connection.progress_handler(0, None::<fn() -> bool>);
    // Drop only this import's temporary working tables; never application tables.
    let cleanup=connection.execute_batch("DROP TABLE IF EXISTS temp.import_matches; DROP TABLE IF EXISTS temp.import_current; DROP TABLE IF EXISTS temp.import_previous; DETACH DATABASE import_stage;");
    result
        .and(reset.map_err(AppError::from))
        .and(cleanup.map_err(AppError::from))
}
