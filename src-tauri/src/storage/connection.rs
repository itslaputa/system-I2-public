use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::{Path, PathBuf};

pub fn init_database() -> Result<(), String> {
    let database_path = resolve_database_path()?;
    init_database_at_path(&database_path)
}

pub fn init_database_at_path(database_path: &Path) -> Result<(), String> {
    ensure_dev_database_path(database_path)?;
    if let Some(parent_dir) = database_path.parent() {
        fs::create_dir_all(parent_dir).map_err(|error| {
            format!(
                "failed to create database directory {}: {error}",
                parent_dir.display()
            )
        })?;
    }

    if database_path.is_file() && database_path.file_name() == Some("tasks.sqlite3".as_ref()) {
        crate::runtime::recovery::before_upgrade(database_path)?;
    }
    let connection = open_database(database_path)?;
    super::schema_management::initialize_database_schema(&connection, database_path)?;

    println!("SQLite database initialized at {}", database_path.display());
    Ok(())
}

pub fn open_app_database_connection() -> Result<Connection, String> {
    let database_path = resolve_database_path()?;
    open_existing_database(&database_path)
}

pub(crate) fn open_existing_database(database_path: &Path) -> Result<Connection, String> {
    open_database_with_flags(
        database_path,
        OpenFlags::default() & !OpenFlags::SQLITE_OPEN_CREATE,
    )
}

pub(crate) fn open_database(database_path: &Path) -> Result<Connection, String> {
    open_database_with_flags(database_path, OpenFlags::default())
}

fn open_database_with_flags(database_path: &Path, flags: OpenFlags) -> Result<Connection, String> {
    ensure_dev_database_path(database_path)?;
    let connection = Connection::open_with_flags(database_path, flags).map_err(|error| {
        format!(
            "failed to open sqlite database at {}: {error}",
            database_path.display()
        )
    })?;

    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(|error| {
            format!(
                "failed to configure sqlite pragmas at {}: {error}",
                database_path.display()
            )
        })?;

    Ok(connection)
}

pub(super) fn ensure_dev_database_path(database_path: &Path) -> Result<(), String> {
    super::ensure_dev_path_is_outside_release(database_path)?;
    if cfg!(debug_assertions) {
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut sidecar = database_path.as_os_str().to_os_string();
            sidecar.push(suffix);
            super::ensure_dev_path_is_outside_release(Path::new(&sidecar))?;
        }
    }
    Ok(())
}

pub(crate) fn resolve_database_path() -> Result<PathBuf, String> {
    #[cfg(test)]
    {
        if let Some(override_path) = super::testing::load_test_database_override_path() {
            return Ok(override_path);
        }
    }

    super::runtime_bundle_paths::load_sqlite_db_path()
}
