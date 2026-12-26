//! Explicit, non-destructive import from a trusted, operator-selected DSW database.
use crate::error::{AppError, AppResult};
use crate::storage::Database;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use tempfile::NamedTempFile;

fn refusal(reason: &str) -> AppError {
    AppError::InvalidInput(reason.to_owned())
}

fn validate(connection: &Connection) -> AppResult<()> {
    connection.pragma_update(None, "trusted_schema", "OFF")?;
    let version: i64 =
        connection.query_row("SELECT max(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })?;
    if !(1..=2).contains(&version) {
        return Err(refusal("Unsupported source schema"));
    }
    connection
        .prepare("SELECT p.id,p.path,f.id,r.id FROM projects p,findings f,scan_runs r LIMIT 0")?;
    if version == 2 {
        connection.prepare("SELECT id,status,note FROM finding_identities LIMIT 0")?;
    }
    let ok: String = connection.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    if ok != "ok" || connection.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(refusal("Database integrity check failed"));
    }
    Ok(())
}

// Reject torn headers and partial frames before SQLite can silently fall back
// to an older committed view. SQLite selects valid committed frames itself.
// https://www.sqlite.org/fileformat2.html#walformat
fn check_wal(source: &Path) -> AppResult<()> {
    use std::io::Read;
    let mut name = source.as_os_str().to_owned();
    name.push("-wal");
    let meta = match std::fs::symlink_metadata(&name) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    if !meta.is_file() {
        return Err(refusal("Unexpected source WAL type"));
    }
    let len = meta.len();
    if len == 0 {
        return Ok(());
    }
    if len < 32 {
        return Err(refusal("Incomplete source WAL header"));
    }
    let mut header = [0; 32];
    std::fs::File::open(name)?.read_exact(&mut header)?;
    let magic = u32::from_be_bytes(header[0..4].try_into().unwrap());
    let version = u32::from_be_bytes(header[4..8].try_into().unwrap());
    let page = u32::from_be_bytes(header[8..12].try_into().unwrap());
    if !matches!(magic, 0x377f0682 | 0x377f0683)
        || version != 3_007_000
        || !(512..=65536).contains(&page)
        || !page.is_power_of_two()
        || !(len - 32).is_multiple_of(u64::from(page) + 24)
    {
        return Err(refusal("Incomplete or unsupported source WAL"));
    }
    Ok(())
}

fn snapshot(source: &Path, target: &Path) -> AppResult<()> {
    let source = source.canonicalize()?;
    check_wal(&source)?;
    let from = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate(&from)?;
    from.backup(rusqlite::MAIN_DB, target, None::<fn(_)>)?;
    let copy = Connection::open(target)?;
    copy.pragma_update(None, "journal_mode", "DELETE")?;
    validate(&copy)?;
    Ok(())
}

fn unused(path: &Path) -> AppResult<()> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        match std::fs::symlink_metadata(name) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(refusal("Destination or sidecar already exists")),
        }
    }
    Ok(())
}

fn publish(file: NamedTempFile, target: &Path) -> AppResult<()> {
    file.as_file().sync_all()?;
    unused(target)?;
    file.persist_noclobber(target).map_err(|e| e.error)?;
    #[cfg(unix)]
    std::fs::File::open(target.parent().unwrap())?.sync_all()?;
    Ok(())
}

/// The source may be either a closed DSW database or an earlier backup.
/// Never open the source with migration enabled or overwrite an existing target.
pub fn migrate(source: &Path, dir: &Path) -> AppResult<()> {
    staged_copy(source, dir, || Ok(()))
}

fn staged_copy(
    source: &Path,
    dir: &Path,
    after_backup: impl FnOnce() -> AppResult<()>,
) -> AppResult<()> {
    if !source.is_file() {
        return Err(refusal("Missing source"));
    }
    std::fs::create_dir_all(dir)?;
    let dir = dir.canonicalize()?;
    let target = dir.join("workspace.db");
    let backup = dir.join("dsw-backup.db");
    unused(&target)?;
    unused(&backup)?;
    let save = NamedTempFile::new_in(&dir)?;
    snapshot(source, save.path())?;
    publish(save, &backup)?;
    after_backup()?;
    let working = NamedTempFile::new_in(&dir)?;
    std::fs::copy(&backup, working.path())?;
    drop(Database::new(working.path())?);
    {
        let copy = Connection::open(working.path())?;
        copy.pragma_update(None, "journal_mode", "DELETE")?;
        validate(&copy)?;
    }
    publish(working, &target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::demo;
    #[test]
    fn recovers_after_process_exit_between_backup_and_publication() {
        const CHILD: &str = "COMPOTO_TEST_SNAPSHOT_CHILD";
        if let Some(root) = std::env::var_os(CHILD) {
            let root = Path::new(&root);
            staged_copy(&root.join("old.db"), &root.join("interrupted"), || {
                std::process::exit(86)
            })
            .unwrap();
            panic!("child did not interrupt");
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = root.join("old.db");
        let db = Database::new(&old).unwrap();
        let run = demo::open(&db, &root.join("demo")).unwrap().scan_run;
        let finding = db.current_findings(&run.project_id).unwrap()[0].clone();
        db.update_triage(
            &finding.id,
            crate::security_ir::FindingStatus::AcceptedRisk,
            Some("reviewed".into()),
        )
        .unwrap();
        drop(db);
        let before = std::fs::read(&old).unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "migration::tests::recovers_after_process_exit_between_backup_and_publication",
            ])
            .env(CHILD, root)
            .status()
            .unwrap();
        assert_eq!(result.code(), Some(86));
        assert!(!root.join("interrupted/workspace.db").exists());
        let saved = root.join("interrupted/dsw-backup.db");
        let dest = root.join("restored");
        migrate(&saved, &dest).unwrap();
        assert!(migrate(&old, &dest).is_err());
        let restored = Database::new(&dest.join("workspace.db")).unwrap();
        assert_eq!(
            restored.get_scan_run(&run.id).unwrap().finding_count,
            run.finding_count
        );
        let actual = restored.get_finding(&finding.id).unwrap();
        assert_eq!(
            actual.status,
            crate::security_ir::FindingStatus::AcceptedRisk
        );
        assert_eq!(actual.triage_note.as_deref(), Some("reviewed"));
        assert_eq!(before, std::fs::read(old).unwrap());
    }

    #[test]
    fn preserves_committed_wal_and_rejects_partial_frames() -> AppResult<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("old.db");
        drop(Database::new(&source)?);
        let db = Connection::open(&source)?;
        db.pragma_update(None, "wal_autocheckpoint", 0)?;
        db.execute("INSERT INTO projects(id,name,path,last_opened_at,created_at) VALUES('w','Synthetic','w','now','now')", [])?;
        let wal = std::fs::read(tmp.path().join("old.db-wal"))?;
        assert!(wal.len() > 32);
        let good = tmp.path().join("good");
        migrate(&source, &good)?;
        for name in ["dsw-backup.db", "workspace.db"] {
            let copy = Connection::open(good.join(name))?;
            assert!(copy
                .prepare("SELECT id FROM projects WHERE id='w'")?
                .exists([])?);
        }
        let torn = tmp.path().join("torn.db");
        std::fs::copy(&source, &torn)?;
        for n in [20, wal.len() - 1] {
            let dest = tmp.path().join(format!("rejected-{n}"));
            std::fs::write(tmp.path().join("torn.db-wal"), &wal[..n])?;
            assert!(migrate(&torn, &dest).is_err());
            assert!(!dest.join("dsw-backup.db").exists());
            assert!(!dest.join("workspace.db").exists());
        }
        Ok(())
    }

    #[test]
    fn refuses_bad_source_future_or_leftover_sidecars() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("dest");
        let old = tmp.path().join("old.db");
        std::fs::write(&old, b"bad input").unwrap();
        assert!(migrate(&old, &dest).is_err());
        let source = tmp.path().join("future.db");
        drop(Database::new(&source).unwrap());
        let db = Connection::open(&source).unwrap();
        db.execute("INSERT INTO schema_migrations VALUES(3,'future')", [])
            .unwrap();
        assert!(migrate(&source, &dest).is_err());
        db.execute("DELETE FROM schema_migrations WHERE version=3", [])
            .unwrap();
        std::fs::write(dest.join("workspace.db-wal"), b"original").unwrap();
        assert!(migrate(&source, &dest).is_err());
        assert!(!dest.join("workspace.db").exists());
        assert!(!dest.join("dsw-backup.db").exists());
    }
}
