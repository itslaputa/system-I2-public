use rusqlite::{Connection, Transaction, TransactionBehavior};

const IMPORT_SCHEMA_VERSION: i64 = 2;

pub(super) fn migrate_import_schema(connection: &Connection) -> Result<(), String> {
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(migration_error)?;
    let version: i64 = transaction
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(migration_error)?;
    if version >= IMPORT_SCHEMA_VERSION {
        return Ok(());
    }

    transaction
        .execute_batch(
            "CREATE TABLE import_runtime (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                runtime_id TEXT NOT NULL CHECK (length(runtime_id) = 32)
             );
             INSERT INTO import_runtime VALUES (1, lower(hex(randomblob(16))));
             CREATE TABLE import_batch_receipts (
                batch_id TEXT PRIMARY KEY NOT NULL,
                payload_fingerprint TEXT NOT NULL,
                receipt_json TEXT NOT NULL
             );
             CREATE TABLE import_source_refs (
                provider TEXT NOT NULL,
                scope TEXT NOT NULL,
                event_id TEXT NOT NULL,
                task_id INTEGER REFERENCES tasks(id) ON DELETE SET NULL,
                original_task_id INTEGER NOT NULL,
                facts_fingerprint TEXT NOT NULL,
                PRIMARY KEY (provider, scope, event_id)
             );
             CREATE INDEX idx_import_source_task ON import_source_refs(task_id);",
        )
        .map_err(migration_error)?;
    transaction
        .pragma_update(None, "user_version", IMPORT_SCHEMA_VERSION)
        .map_err(migration_error)?;
    transaction.commit().map_err(migration_error)
}

fn migration_error(error: rusqlite::Error) -> String {
    format!("failed to initialize local import schema: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_tasks_remain_unchanged_and_have_no_invented_creation_time() {
        let path = crate::test_support::unique_temp_database_path("created-time-upgrade");
        crate::storage::init_database_at_path(&path).unwrap();
        let db = crate::storage::open_app_database_connection_for_tests(&path).unwrap();
        db.execute_batch("DROP TABLE task_created_times; INSERT INTO tasks(id,category_id,time_length,date,note) VALUES (777,'logic',4500,'2026-03-12','old note');").unwrap();
        drop(db);
        crate::storage::init_database_at_path(&path).unwrap();
        crate::storage::init_database_at_path(&path).unwrap();
        let db = crate::storage::open_app_database_connection_for_tests(&path).unwrap();
        let row: (i64,String,String) = db.query_row("SELECT time_length,date,note FROM tasks WHERE id=777", [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        assert_eq!(row,(4500,"2026-03-12".into(),"old note".into()));
        assert_eq!(db.query_row("SELECT count(*) FROM task_created_times", [], |r|r.get::<_,i64>(0)).unwrap(),0);
        drop(db);
        crate::test_support::cleanup_database_artifacts(&path);
    }

    #[test]
    fn repeat_migration_preserves_identity_receipts_and_deleted_source_refs() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "
            PRAGMA foreign_keys=ON;
            PRAGMA user_version=1;
            CREATE TABLE tasks (id INTEGER PRIMARY KEY AUTOINCREMENT, time_length INTEGER);
            INSERT INTO tasks (time_length) VALUES (45);
        ",
            )
            .unwrap();
        migrate_import_schema(&connection).unwrap();
        let get_id = || -> String {
            connection
                .query_row("SELECT runtime_id FROM import_runtime", [], |row| {
                    row.get(0)
                })
                .unwrap()
        };
        let runtime_id = get_id();
        assert_eq!(runtime_id.len(), 32);
        connection
            .execute_batch(
                "
            INSERT INTO import_source_refs VALUES ('notes', 'daily', 'note:1', 1, 1, 'original');
            INSERT INTO import_batch_receipts VALUES ('batch', 'payload', '{}');
        ",
            )
            .unwrap();
        migrate_import_schema(&connection).unwrap();
        assert_eq!(get_id(), runtime_id);
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 2);
        let preserved: i64 = connection
            .query_row("SELECT time_length FROM tasks WHERE id=1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(preserved, 45);
        connection
            .execute("DELETE FROM tasks WHERE id=1", [])
            .unwrap();
        let source: (Option<i64>, i64, String) = connection
            .query_row(
                "SELECT task_id, original_task_id, facts_fingerprint FROM import_source_refs",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(source, (None, 1, "original".into()));
        let receipt: String = connection
            .query_row(
                "SELECT receipt_json FROM import_batch_receipts WHERE batch_id='batch'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(receipt, "{}");
    }

    #[test]
    fn import_schema_failure_rolls_back_version_and_new_tables() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "
            PRAGMA user_version=1;
            CREATE TABLE import_batch_receipts (broken TEXT);
        ",
            )
            .unwrap();
        assert!(migrate_import_schema(&connection).is_err());
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 1);
        let created: i64 = connection.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('import_runtime', 'import_source_refs')",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(created, 0);
    }
}
