//! Verified, whole-folder snapshots. Restoring switches the active pointer last.
use super::{bundle, service, RuntimeStatusSource};
use crate::storage::{
    self,
    runtime_bundle_paths::{ResolvedRuntimePaths, SQLITE_DB_FILE_NAME},
};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    sync::Mutex,
};
use tempfile::{Builder, NamedTempFile};

type Result<T> = std::result::Result<T, String>;
static RECOVERY: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    path: String,
    bytes: u64,
    modified: u64,
}

fn folder(name: &str) -> Result<PathBuf> {
    let dir = storage::resolve_app_config_dir()?.join(name);
    storage::ensure_dev_path_is_outside_release(&dir)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    dir.canonicalize().map_err(|e| e.to_string())
}

fn inspect(db: &Path) -> Result<i64> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let version = c
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?;
    if !(0..=storage::PLANNING_SCHEMA_VERSION).contains(&version) {
        return Err(format!("Неподдерживаемая версия базы {version}"));
    }
    let integrity: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if integrity != "ok" {
        return Err(format!("Повреждение SQLite: {integrity}"));
    }
    let invalid_fk: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if invalid_fk {
        return Err("Повреждены связи в базе данных".into());
    }
    c.query_row(
        "SELECT 1 FROM sqlite_schema WHERE name='tasks' AND type='table'",
        [],
        |_| Ok(()),
    )
    .map_err(|_| "В копии нет журнала System-I2")?;
    Ok(version)
}

// Only extract into a fresh private directory. No overwrite, links or paths outside it.
fn unpack(file: fs::File, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Ошибка ZIP: {e}"))?;
    let mut root = None;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let path = entry.enclosed_name().ok_or("Недопустимый путь в архиве")?;
        if entry.is_symlink()
            || entry.encrypted()
            || entry.name().contains('\\')
            || path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Недопустимая запись в ZIP".into());
        }
        let mut parts = path.components();
        let top = parts.next().ok_or("Пустой путь")?.as_os_str();
        if root.get_or_insert_with(|| top.to_owned()) != top {
            return Err("Ожидалась одна папка System-I2".into());
        }
        let relative = parts.as_path();
        if relative.as_os_str().is_empty() && entry.is_dir() {
            continue;
        }
        if relative.as_os_str().is_empty()
            || matches!(
                relative.to_str(),
                Some("tasks.sqlite3-wal" | "tasks.sqlite3-shm" | "tasks.sqlite3-journal")
            )
        {
            return Err("Архив не содержит самостоятельного снимка SQLite".into());
        }
        let target = dest.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut out = fs::File::create_new(&target).map_err(|e| e.to_string())?;
        let copied =
            io::copy(&mut entry, &mut out).map_err(|e| format!("Ошибка проверки ZIP: {e}"))?;
        if copied != entry.size() {
            return Err("Неполная запись в ZIP".into());
        }
        out.sync_all().map_err(|e| e.to_string())?;
    }
    let db = dest.join(SQLITE_DB_FILE_NAME);
    for suffix in ["-wal", "-shm", "-journal"] {
        if dest.join(format!("{SQLITE_DB_FILE_NAME}{suffix}")).exists() {
            return Err("Снимок должен содержать самостоятельную базу".into());
        }
    }
    if !db.is_file() {
        return Err("В архиве отсутствует tasks.sqlite3".into());
    }
    inspect(&db)?;
    let status =
        service::load_runtime_status_for_bundle_dir(dest, RuntimeStatusSource::UserConfig, vec![]);
    if !status.is_ready {
        return Err(format!(
            "Неполное хранилище: {:?} {:?}",
            status.missing, status.invalid
        ));
    }
    Ok(())
}

fn snapshot(source: &Path, kind: &str) -> Result<PathBuf> {
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    let paths = ResolvedRuntimePaths::from_bundle_dir(source.clone());
    paths.ensure_dev_paths_are_outside_release()?;
    for path in [
        &paths.sqlite_db_path,
        &paths.category_tree_path,
        &paths.category_change_log_path,
    ] {
        if !path.is_file() {
            return Err(format!("Нет файла {}", path.display()));
        }
    }
    let dir = folder("Backups")?;
    if dir.starts_with(&source) {
        return Err("Папка копий не должна находиться внутри папки данных".into());
    }
    let tmp = NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S-%f");
    let target = dir.join(format!("System-I2-{kind}-{stamp}.zip"));
    // Serialize catalog writes and DB writes for the duration of the snapshot.
    let mut db = storage::open_existing_database(&paths.sqlite_db_path)?;
    let lock = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| format!("База занята: {e}"))?;
    bundle::write_runtime_bundle_zip(&source, tmp.path(), &target)?;
    lock.rollback().map_err(|e| e.to_string())?;
    tmp.as_file().sync_all().map_err(|e| e.to_string())?;
    let check = tempfile::tempdir_in(&dir).map_err(|e| e.to_string())?;
    unpack(tmp.reopen().map_err(|e| e.to_string())?, check.path())?;
    tmp.persist_noclobber(&target).map_err(|e| e.to_string())?;
    Ok(target)
}

pub(crate) fn upgrade_version(path: &Path) -> Result<Option<i64>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let version: i64 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if version > storage::PLANNING_SCHEMA_VERSION {
        return Err(format!("SQLite schema {version} is newer than supported"));
    }
    if version == storage::PLANNING_SCHEMA_VERSION {
        return Ok(None);
    }
    let populated: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !populated {
        return Ok(None);
    }
    Ok(Some(version))
}

pub(crate) fn before_upgrade(path: &Path) -> Result<()> {
    let Some(version) = upgrade_version(path)? else {
        return Ok(());
    };
    snapshot(
        path.parent().ok_or("Нет папки базы")?,
        &format!("before-v{version}-to-v{}", storage::PLANNING_SCHEMA_VERSION),
    )
    .map_err(|e| format!("Миграция остановлена. Не удалось проверить резервную копию: {e}"))?;
    let types = path.with_file_name(storage::runtime_bundle_paths::PROJECT_CATEGORY_LIST_FILE_NAME);
    if !types.exists() {
        crate::project_categories::write_default_project_category_list(&types)?;
    }
    Ok(())
}

#[tauri::command]
pub fn list_backups() -> Result<Vec<BackupEntry>> {
    let mut result = Vec::new();
    for entry in fs::read_dir(folder("Backups")?).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_type().map_err(|e| e.to_string())?.is_file()
            || entry.path().extension().and_then(|v| v.to_str()) != Some("zip")
        {
            continue;
        }
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        result.push(BackupEntry {
            path: entry.path().display().to_string(),
            bytes: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |v| v.as_secs()),
        });
    }
    result.sort_by_key(|v| std::cmp::Reverse(v.modified));
    Ok(result)
}

#[tauri::command]
pub fn save_backup() -> Result<String> {
    let _guard = RECOVERY.lock().map_err(|e| e.to_string())?;
    let paths = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
    snapshot(&paths.bundle_dir, "manual").map(|p| p.display().to_string())
}

#[tauri::command]
pub fn restore_backup(path: String) -> Result<String> {
    let _guard = RECOVERY.lock().map_err(|e| e.to_string())?;
    let archive = Path::new(&path);
    storage::ensure_dev_path_is_outside_release(archive)?;
    if !archive.is_file() {
        return Err("Выберите архив System-I2".into());
    }
    let file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let restored = Builder::new()
        .prefix("journal-")
        .tempdir_in(folder("Recovered")?)
        .map_err(|e| e.to_string())?;
    unpack(file, restored.path())?;
    let database = restored.path().join(SQLITE_DB_FILE_NAME);
    storage::init_database_at_path(&database)?;
    inspect(&database)?;
    // No original files are overwritten. Switch only after validating the new copy.
    storage::save_user_runtime_config(restored.path())?;
    Ok(restored.keep().display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{runtime, test_support};

    fn fixture(run: impl FnOnce(&Path)) {
        let temp = tempfile::tempdir().unwrap();
        let config = temp.path().join("runtime-bundle.json");
        storage::with_test_user_runtime_config_path(&config, || {
            runtime::create_runtime_bundle_in_app_data_dir().unwrap();
            run(&temp.path().join("Data"))
        });
    }

    fn legacy(root: &Path) {
        let db = root.join(SQLITE_DB_FILE_NAME);
        fs::remove_file(&db).unwrap();
        let c = Connection::open(db).unwrap();
        c.execute_batch(include_str!("../storage/schema.sql"))
            .unwrap();
        c.execute_batch(
            "INSERT INTO tasks(category_id,date,time_length) VALUES ('10000','2025-01-01',45);",
        )
        .unwrap();
        test_support::seed_minimal_project_category_file(&root.join("project_categories.json"));
    }

    #[test]
    fn old_schema_is_archived_before_migration_only_once() {
        fixture(|root| {
            assert!(list_backups().unwrap().is_empty());
            legacy(root);
            storage::init_database().unwrap();
            storage::init_database().unwrap();
            let files = list_backups().unwrap();
            assert_eq!(files.len(), 1);
            let dir = tempfile::tempdir().unwrap();
            unpack(fs::File::open(&files[0].path).unwrap(), dir.path()).unwrap();
            assert_eq!(inspect(&dir.path().join(SQLITE_DB_FILE_NAME)).unwrap(), 0);
            assert_eq!(inspect(&root.join(SQLITE_DB_FILE_NAME)).unwrap(), 3);
            let restored = restore_backup(files[0].path.clone()).unwrap();
            assert_eq!(
                inspect(&Path::new(&restored).join(SQLITE_DB_FILE_NAME)).unwrap(),
                3
            );
            let c = storage::open_app_database_connection().unwrap();
            assert_eq!(
                c.query_row("SELECT SUM(time_length) FROM tasks", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                45
            );
        })
    }

    #[test]
    fn attaching_v2_archives_the_candidate_with_live_wal_not_the_active_profile() {
        fixture(|active| {
            let other = active.parent().unwrap().join("candidate");
            fs::create_dir(&other).unwrap();
            for entry in fs::read_dir(active).unwrap() {
                let entry = entry.unwrap();
                fs::copy(entry.path(), other.join(entry.file_name())).unwrap();
            }
            let db = other.join(SQLITE_DB_FILE_NAME);
            let writer = Connection::open(&db).unwrap();
            let tables: Vec<String> = writer.prepare(
                "SELECT name FROM sqlite_schema WHERE type='table' AND
                 (name LIKE 'planning_%' OR name LIKE 'goal%' OR name IN ('project_goals','task_goals'))"
            ).unwrap().query_map([], |r|r.get(0)).unwrap().map(|r| r.unwrap()).collect();
            writer.execute_batch("PRAGMA foreign_keys=OFF; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;").unwrap();
            for table in tables {
                writer
                    .execute_batch(&format!("DROP TABLE {table}"))
                    .unwrap();
            }
            writer.execute_batch("PRAGMA user_version=2; INSERT INTO tasks(category_id,date,time_length) VALUES ('10000','2025-03-01',77);").unwrap();
            assert!(fs::metadata(other.join("tasks.sqlite3-wal")).unwrap().len() > 32);
            runtime::attach_existing_runtime_bundle(runtime::RuntimeBundleFolderInput {
                bundle_dir: other.display().to_string(),
            })
            .unwrap();
            let backups = list_backups().unwrap();
            assert_eq!(backups.len(), 1);
            let dir = tempfile::tempdir().unwrap();
            unpack(fs::File::open(&backups[0].path).unwrap(), dir.path()).unwrap();
            let old = dir.path().join(SQLITE_DB_FILE_NAME);
            assert_eq!(inspect(&old).unwrap(), 2);
            assert_eq!(
                Connection::open(old)
                    .unwrap()
                    .query_row("SELECT SUM(time_length) FROM tasks", [], |row| row
                        .get::<_, i64>(0))
                    .unwrap(),
                77
            );
            assert_eq!(inspect(&db).unwrap(), 3);
        });
    }

    #[test]
    fn failed_backup_leaves_old_database_untouched() {
        fixture(|root| {
            legacy(root);
            let db = root.join(SQLITE_DB_FILE_NAME);
            let before = fs::read(&db).unwrap();
            fs::remove_file(root.join("project_categories.json")).unwrap();
            assert!(runtime::load_runtime_status().is_ready);
            fs::write(root.parent().unwrap().join("Backups"), "blocked").unwrap();
            assert!(storage::init_database()
                .unwrap_err()
                .contains("Миграция остановлена"));
            assert_eq!(fs::read(&db).unwrap(), before);
            assert!(!root.join("project_categories.json").exists());
        })
    }

    #[test]
    fn snapshot_preserves_wal_and_extra_files_and_restore_switches_last() {
        fixture(|root| {
            let c = storage::open_app_database_connection().unwrap();
            c.execute_batch(
                "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
                INSERT INTO tasks(category_id,date,time_length) VALUES ('10000','2025-01-01',25);",
            )
            .unwrap();
            fs::write(root.join("extra.txt"), "preserved").unwrap();
            let archive = save_backup().unwrap();
            c.execute_batch("UPDATE tasks SET time_length=50").unwrap();
            let bad = root.parent().unwrap().join("bad.zip");
            let mut corrupted = fs::read(&archive).unwrap();
            corrupted[100] ^= 1;
            fs::write(&bad, corrupted).unwrap();
            assert!(restore_backup(bad.display().to_string()).is_err());
            assert_eq!(
                storage::runtime_bundle_paths::load_sqlite_db_path().unwrap(),
                root.join(SQLITE_DB_FILE_NAME)
            );
            let new = PathBuf::from(restore_backup(archive).unwrap());
            assert_ne!(root, new);
            assert_eq!(
                fs::read_to_string(new.join("extra.txt")).unwrap(),
                "preserved"
            );
            let read = |db: &Connection| {
                db.query_row("SELECT SUM(time_length) FROM tasks", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap()
            };
            assert_eq!(read(&c), 50);
            assert_eq!(read(&storage::open_app_database_connection().unwrap()), 25);
        });
    }

    #[test]
    fn paths_cannot_escape_the_recovery_directory() {
        fixture(|root| {
            use std::io::Write;
            let file = root.join("bad.zip");
            let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
            zip.start_file(
                "data/../../escaped",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"unexpected").unwrap();
            zip.finish().unwrap();
            assert!(restore_backup(file.display().to_string()).is_err());
            assert!(!root.parent().unwrap().join("Recovered/escaped").exists());
        });
    }
}
