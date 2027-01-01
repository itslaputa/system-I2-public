use rusqlite::{Connection, Transaction, TransactionBehavior};

pub(crate) const PLANNING_SCHEMA_VERSION: i64 = 3;

pub(crate) const PLANNING_SCHEMA_SQL: &str = include_str!("planning_schema.sql");

const EXPECTED_TABLES: &[(&str, &[&str])] = &[
    (
        "goals",
        &[
            "id",
            "title",
            "direction_id",
            "motivation",
            "notes",
            "due_date",
            "kind",
            "unit",
            "scale",
            "start_value",
            "target_value",
            "state",
            "archived_at",
            "revision",
            "created_at",
            "updated_at",
        ],
    ),
    (
        "goal_steps",
        &[
            "id",
            "goal_id",
            "goal_kind",
            "title",
            "position",
            "done",
            "removed_at",
        ],
    ),
    (
        "goal_results",
        &[
            "id",
            "goal_id",
            "goal_kind",
            "fact_date",
            "operation",
            "amount",
            "project_id",
            "project_label_at_entry",
            "note",
            "author",
            "created_at",
            "voided_at",
            "void_reason",
        ],
    ),
    ("project_goals", &["project_id", "goal_id"]),
    ("task_goals", &["task_id", "goal_id"]),
    (
        "goal_history",
        &[
            "id",
            "goal_id",
            "revision",
            "event_kind",
            "author",
            "created_at",
            "change_json",
        ],
    ),
    (
        "planning_periods",
        &[
            "id",
            "title",
            "start_date",
            "end_exclusive",
            "focus",
            "notes",
            "available_minutes",
            "reserved_minutes",
            "locked",
            "archived_at",
            "revision",
            "created_at",
            "updated_at",
        ],
    ),
    (
        "planning_items",
        &[
            "id",
            "period_id",
            "kind",
            "title",
            "due_date",
            "done",
            "position",
        ],
    ),
    (
        "planning_targets",
        &[
            "id",
            "period_id",
            "title",
            "mode",
            "target_minutes",
            "category_id",
            "is_group",
            "position",
            "notes",
            "unresolved_rule",
        ],
    ),
    (
        "planning_members",
        &[
            "period_id",
            "group_id",
            "member_id",
            "parent_kind",
            "child_kind",
        ],
    ),
    (
        "planning_exclusions",
        &["target_id", "kind", "reference_id"],
    ),
    (
        "planning_weights",
        &["target_id", "kind", "day_key", "weight"],
    ),
    (
        "planning_revisions",
        &[
            "period_id",
            "revision",
            "author",
            "created_at",
            "definition_json",
        ],
    ),
    (
        "planning_report_drafts",
        &[
            "period_id",
            "revision",
            "successes",
            "obstacles",
            "next_steps",
            "author",
            "updated_at",
        ],
    ),
    (
        "planning_reports",
        &[
            "period_id",
            "version",
            "period_revision",
            "created_at",
            "author",
            "format_version",
            "snapshot_json",
        ],
    ),
    (
        "planning_comments",
        &[
            "id",
            "goal_id",
            "period_id",
            "section",
            "author",
            "body",
            "created_at",
        ],
    ),
    (
        "planning_receipts",
        &[
            "request_id",
            "operation",
            "fingerprint",
            "result_json",
            "created_at",
        ],
    ),
    (
        "planning_sources",
        &[
            "source_key",
            "content_sha256",
            "goal_id",
            "period_id",
            "imported_at",
        ],
    ),
];

const EXPECTED_TRIGGERS: &[&str] = &[
    "planning_item_dates_insert",
    "planning_item_dates_update",
    "planning_period_dates_update",
    "planning_reports_no_update",
    "planning_reports_no_delete",
    "planning_reports_no_replace",
];

const EXPECTED_INDEXES: &[&str] = &[
    "idx_goals_deadline",
    "idx_goal_steps",
    "idx_goal_results",
    "idx_goal_results_project",
    "idx_project_goals_goal",
    "idx_task_goals_goal",
    "idx_planning_dates",
    "idx_planning_items",
    "idx_planning_members_child",
    "idx_comments_goal",
    "idx_comments_period",
];

/// Applies the additive planning schema. A schema newer than v3 is rejected before
/// any change; an existing v3 database is verified and never masked with IF NOT EXISTS.
pub(crate) fn migrate_planning_schema(connection: &Connection) -> Result<(), String> {
    let initial_version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| format!("failed to read schema version: {error}"))?;
    if initial_version > PLANNING_SCHEMA_VERSION {
        return Err(format!(
            "database schema version {initial_version} is newer than supported version {PLANNING_SCHEMA_VERSION}"
        ));
    }
    if initial_version == PLANNING_SCHEMA_VERSION {
        return verify_planning_schema(connection);
    }

    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start planning schema migration: {error}"))?;
    let version: i64 = transaction
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| format!("failed to recheck schema version: {error}"))?;
    if version > PLANNING_SCHEMA_VERSION {
        return Err(format!(
            "database schema version {version} is newer than supported version {PLANNING_SCHEMA_VERSION}"
        ));
    }
    if version == PLANNING_SCHEMA_VERSION {
        verify_planning_schema(&transaction)?;
        transaction
            .rollback()
            .map_err(|error| format!("failed to close planning schema check: {error}"))?;
        return Ok(());
    }
    if version != PLANNING_SCHEMA_VERSION - 1 {
        return Err(format!(
            "cannot migrate planning schema from version {version}; expected {PLANNING_SCHEMA_VERSION_MINUS_ONE}",
            PLANNING_SCHEMA_VERSION_MINUS_ONE = PLANNING_SCHEMA_VERSION - 1
        ));
    }

    transaction
        .execute_batch(PLANNING_SCHEMA_SQL)
        .map_err(|error| format!("failed to apply planning schema: {error}"))?;
    verify_planning_schema(&transaction)?;
    transaction
        .pragma_update(None, "user_version", PLANNING_SCHEMA_VERSION)
        .map_err(|error| {
            format!("failed to set schema version {PLANNING_SCHEMA_VERSION}: {error}")
        })?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit planning schema: {error}"))
}

pub(crate) fn verify_planning_schema(connection: &Connection) -> Result<(), String> {
    for (table, expected_columns) in EXPECTED_TABLES {
        if !schema_object_exists(connection, "table", table)? {
            return Err(format!(
                "planning schema is incomplete: missing table '{table}'"
            ));
        }
        let columns = load_table_xinfo_columns(connection, table)?;
        if columns != *expected_columns {
            return Err(format!(
                "planning schema mismatch for table '{table}': expected columns {expected_columns:?}, found {columns:?}"
            ));
        }
    }
    for trigger in EXPECTED_TRIGGERS {
        if !schema_object_exists(connection, "trigger", trigger)? {
            return Err(format!(
                "planning schema is incomplete: missing trigger '{trigger}'"
            ));
        }
    }
    for index in EXPECTED_INDEXES {
        if !schema_object_exists(connection, "index", index)? {
            return Err(format!(
                "planning schema is incomplete: missing index '{index}'"
            ));
        }
    }
    Ok(())
}

fn schema_object_exists(
    connection: &Connection,
    object_type: &str,
    object_name: &str,
) -> Result<bool, String> {
    let exists: i64 = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = ?1 AND name = ?2)",
            [object_type, object_name],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to inspect schema object '{object_name}': {error}"))?;
    Ok(exists != 0)
}

fn load_table_xinfo_columns(connection: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_xinfo(\"{table}\")"))
        .map_err(|error| format!("failed to inspect table '{table}': {error}"))?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| format!("failed to read columns of '{table}': {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect columns of '{table}': {error}"))?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v2_database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        connection
            .execute_batch(include_str!("schema.sql"))
            .unwrap();
        connection.execute_batch("PRAGMA user_version=2;").unwrap();
        connection
    }

    #[test]
    fn migrates_v2_to_v3_and_preserves_existing_rows() {
        let connection = v2_database();
        connection
            .execute_batch("CREATE TABLE tasks_for_test (id INTEGER);")
            .unwrap();
        migrate_planning_schema(&connection).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);
        verify_planning_schema(&connection).unwrap();
        migrate_planning_schema(&connection).unwrap();
        assert_eq!(version, 3);
    }

    #[test]
    fn rejects_future_version_without_changes() {
        let connection = v2_database();
        connection.execute_batch("PRAGMA user_version=4;").unwrap();
        let error = migrate_planning_schema(&connection).unwrap_err();
        assert!(error.contains("newer than supported"));
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 4);
        let tables: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name='goals'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }

    #[test]
    fn broken_v3_is_reported_not_repaired() {
        let connection = v2_database();
        migrate_planning_schema(&connection).unwrap();
        connection
            .execute_batch("DROP TABLE planning_reports;")
            .unwrap();
        let error = migrate_planning_schema(&connection).unwrap_err();
        assert!(error.contains("missing table 'planning_reports'"));
    }
}

#[cfg(test)]
mod migration_tests {
    use crate::storage;
    use crate::test_support;
    use rusqlite::Connection;

    fn seed_v2_file(scope: &str) -> std::path::PathBuf {
        let db = test_support::unique_temp_database_path(scope);
        storage::init_database_at_path(&db).unwrap();
        let connection = Connection::open(&db).unwrap();
        connection.execute_batch("PRAGMA user_version=2;").unwrap();
        connection
            .execute_batch(
                "DROP TABLE goals; DROP TABLE goal_steps; DROP TABLE goal_results;
                 DROP TABLE project_goals; DROP TABLE task_goals; DROP TABLE goal_history;
                 DROP TABLE planning_periods; DROP TABLE planning_items; DROP TABLE planning_targets;
                 DROP TABLE planning_members; DROP TABLE planning_exclusions; DROP TABLE planning_weights;
                 DROP TABLE planning_revisions; DROP TABLE planning_report_drafts; DROP TABLE planning_reports;
                 DROP TABLE planning_comments; DROP TABLE planning_receipts; DROP TABLE planning_sources;",
            )
            .unwrap();
        db
    }

    #[test]
    fn legacy_backup_does_not_resurrect_deleted_projects_after_migration() {
        let db = seed_v2_file("planning-legacy-no-resurrect");
        let categories = test_support::unique_temp_json_path("planning-legacy-cats");
        test_support::seed_minimal_category_file(&categories);
        let connection = Connection::open(&db).unwrap();
        connection
            .execute_batch(
                "INSERT INTO projects (id, name) VALUES (5, 'Deleted from backup'), (9, 'Control project');
                 INSERT INTO tasks (category_id, time_length, date, project_id) VALUES ('logic', 30, '2026-03-01', 5);
                 CREATE TABLE projects_legacy_backup (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    sum_time_length INTEGER NOT NULL DEFAULT 0,
                    start_date TEXT NULL,
                    end_date TEXT NULL,
                    is_done INTEGER NOT NULL DEFAULT 0,
                    project_category_id TEXT NULL
                 );
                 INSERT INTO projects_legacy_backup (id, name) VALUES (5, 'Deleted from backup');
                 PRAGMA user_version=2;",
            )
            .unwrap();
        drop(connection);
        storage::init_database_at_path(&db).unwrap();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let goal = crate::goals::create_goal(crate::goals::GoalCreateInput {
                    title: "Keep links".into(),
                    direction_id: None,
                    motivation: None,
                    notes: None,
                    due_date: "2027-02-01".into(),
                    kind: "minutes".into(),
                    unit: None,
                    scale: None,
                    start_value: None,
                    target_value: Some("600".into()),
                    steps: None,
                })
                .unwrap();
                let task_id: i64 = Connection::open(&db)
                    .unwrap()
                    .query_row("SELECT id FROM tasks WHERE project_id=5", [], |row| {
                        row.get(0)
                    })
                    .unwrap();
                let tx_conn = Connection::open(&db).unwrap();
                tx_conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
                tx_conn
                    .execute(
                        "INSERT INTO task_goals (task_id, goal_id) VALUES (?1, ?2)",
                        rusqlite::params![task_id, goal.card.id.parse::<i64>().unwrap()],
                    )
                    .unwrap();
                drop(tx_conn);
                crate::projects::delete_task_project("5".into()).unwrap();
                crate::projects::delete_task_project("9".into()).unwrap();
            });
        });
        for _ in 0..3 {
            storage::init_database_at_path(&db).unwrap();
        }
        let connection = Connection::open(&db).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);
        let project_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
            .unwrap();
        assert_eq!(project_count, 0, "deleted projects must not reappear");
        let task_row: (i64, Option<i64>) = connection
            .query_row("SELECT time_length, project_id FROM tasks", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(task_row, (30, None));
        let link_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM task_goals", [], |row| row.get(0))
            .unwrap();
        assert_eq!(link_count, 1);
        let backup_still_there: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='projects_legacy_backup'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(backup_still_there, 1);
        drop(connection);
        test_support::cleanup_database_artifacts(&db);
        test_support::cleanup_file(&categories);
    }

    #[test]
    fn v2_with_unapplied_wal_and_missing_optional_tables_migrates_cleanly() {
        let db = seed_v2_file("planning-v2-wal");
        {
            let connection = Connection::open(&db).unwrap();
            connection
                .execute_batch("PRAGMA journal_mode=WAL;")
                .unwrap();
            connection
                .execute_batch(
                    "DROP TABLE task_created_times;
                     INSERT INTO tasks (category_id, time_length, date) VALUES ('logic', 45, '2026-03-01');",
                )
                .unwrap();
            // keep the WAL file present by not checkpointing
        }
        storage::init_database_at_path(&db).unwrap();
        let connection = Connection::open(&db).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);
        let task: (i64,) = connection
            .query_row("SELECT time_length FROM tasks", [], |row| {
                Ok((row.get(0)?,))
            })
            .unwrap();
        assert_eq!(task.0, 45);
        let created: i64 = connection
            .query_row("SELECT COUNT(*) FROM task_created_times", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(
            created, 0,
            "old rows must not receive invented creation times"
        );
        drop(connection);
        test_support::cleanup_database_artifacts(&db);
    }

    #[test]
    fn ddl_failure_in_the_middle_rolls_back_the_whole_planning_stage() {
        let db = seed_v2_file("planning-ddl-rollback");
        {
            let connection = Connection::open(&db).unwrap();
            connection
                .execute_batch("CREATE TABLE goals (broken TEXT);")
                .unwrap();
        }
        let error = storage::init_database_at_path(&db).unwrap_err();
        assert!(error.contains("failed to apply planning schema"), "{error}");
        let connection = Connection::open(&db).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(
            version, 2,
            "version must stay at v2 after a failed migration"
        );
        let planning_tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='planning_periods'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(planning_tables, 0);
        drop(connection);
        test_support::cleanup_database_artifacts(&db);
    }

    #[test]
    fn future_schema_version_is_rejected_before_any_change() {
        let db = seed_v2_file("planning-future-version");
        {
            let connection = Connection::open(&db).unwrap();
            connection.execute_batch("PRAGMA user_version=4;").unwrap();
        }
        let error = storage::init_database_at_path(&db).unwrap_err();
        assert!(error.contains("newer than supported"), "{error}");
        let connection = Connection::open(&db).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 4);
        let tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='planning_periods'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
        drop(connection);
        test_support::cleanup_database_artifacts(&db);
    }
}
