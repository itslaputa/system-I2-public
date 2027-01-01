use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub(crate) const PROJECTS_TABLE_NAME: &str = "projects";
pub(crate) const TASKS_TABLE_NAME: &str = "tasks";
pub(crate) const PROJECTS_LEGACY_BACKUP_TABLE_NAME: &str = "projects_legacy_backup";
pub(crate) const TASKS_LEGACY_BACKUP_TABLE_NAME: &str = "tasks_legacy_backup";
pub(crate) const EXPECTED_PROJECTS_COLUMNS: &[&str] = &[
    "id",
    "name",
    "sum_time_length",
    "start_date",
    "end_date",
    "is_done",
    "project_category_id",
    "note",
];
const EXPECTED_PROJECTS_COLUMNS_BEFORE_NOTE: &[&str] = &[
    "id",
    "name",
    "sum_time_length",
    "start_date",
    "end_date",
    "is_done",
    "project_category_id",
];
const EXPECTED_PROJECTS_COLUMNS_BEFORE_PROJECT_CATEGORY: &[&str] = &[
    "id",
    "name",
    "sum_time_length",
    "start_date",
    "end_date",
    "is_done",
];
pub(crate) const EXPECTED_TASKS_COLUMNS: &[&str] = &[
    "id",
    "category_id",
    "time_length",
    "date",
    "project_id",
    "is_project_closing_task",
    "note",
    "interaction_type_id",
];
const EXPECTED_TASKS_COLUMNS_BEFORE_RELATIONSHIPS: &[&str] = &[
    "id",
    "category_id",
    "time_length",
    "date",
    "project_id",
    "is_project_closing_task",
    "note",
];
const LEGACY_TASKS_COLUMNS_BEFORE_NOTE: &[&str] = &[
    "id",
    "category_id",
    "time_length",
    "date",
    "project_id",
    "is_project_closing_task",
];
const LEGACY_PROJECTS_COLUMNS_WITH_CATEGORY: &[&str] = &[
    "id",
    "category_id",
    "name",
    "sum_time_length",
    "start_date",
    "end_date",
    "is_done",
];
const DATABASE_SCHEMA_SQL: &str = include_str!("schema.sql");

pub(crate) fn initialize_database_schema(
    connection: &Connection,
    database_path: &Path,
) -> Result<(), String> {
    let initial_version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| format!("failed to read schema version: {error}"))?;
    if initial_version > super::planning_schema::PLANNING_SCHEMA_VERSION {
        return Err(format!(
            "database schema version {initial_version} is newer than supported version {}",
            super::planning_schema::PLANNING_SCHEMA_VERSION
        ));
    }
    let legacy_backup_plan = plan_legacy_projects_restore(connection, initial_version)?;
    upgrade_tasks_table_with_note_column(connection)?;
    upgrade_tasks_table_with_relationship_interaction_column(connection)?;
    upgrade_relationship_people_table(connection)?;
    upgrade_projects_table_without_category(connection)?;
    upgrade_projects_table_with_project_category_column(connection)?;
    upgrade_projects_table_with_note_column(connection)?;
    let projects_renamed_for_legacy_upgrade = preserve_legacy_table_if_schema_mismatch(
        connection,
        PROJECTS_TABLE_NAME,
        EXPECTED_PROJECTS_COLUMNS,
        PROJECTS_LEGACY_BACKUP_TABLE_NAME,
    )?;
    preserve_legacy_table_if_schema_mismatch(
        connection,
        TASKS_TABLE_NAME,
        EXPECTED_TASKS_COLUMNS,
        TASKS_LEGACY_BACKUP_TABLE_NAME,
    )?;

    connection
        .execute_batch(DATABASE_SCHEMA_SQL)
        .map_err(|error| {
            format!(
                "failed to initialize sqlite schema at {}: {error}",
                database_path.display()
            )
        })?;

    if legacy_backup_plan.allow_restore || projects_renamed_for_legacy_upgrade {
        restore_or_merge_projects_from_legacy_backup(connection)?;
    }
    if rebuild_tasks_table_with_current_project_fk_if_needed(connection)? {
        connection
            .execute_batch(DATABASE_SCHEMA_SQL)
            .map_err(|error| {
                format!(
                    "failed to rebuild sqlite schema after task foreign key migration at {}: {error}",
                    database_path.display()
                )
            })?;
    }
    clear_projectless_closing_tasks(connection)?;
    recalculate_project_rollups(connection)?;
    sync_autoincrement_sequence(connection, PROJECTS_TABLE_NAME)?;
    sync_autoincrement_sequence(connection, TASKS_TABLE_NAME)?;
    super::project_capture::migrate_project_capture(connection, database_path)?;
    super::import_schema::migrate_import_schema(connection)?;
    super::planning_schema::migrate_planning_schema(connection)?;

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LegacyProjectsRestorePlan {
    allow_restore: bool,
}

/// Restoring missing projects from `projects_legacy_backup` is only allowed for a
/// proven primary upgrade of an old schema. A normal v2/v3 database with a valid
/// `projects` table must never merge the backup again, otherwise deleted projects
/// would reappear on every startup.
fn plan_legacy_projects_restore(
    connection: &Connection,
    initial_version: i64,
) -> Result<LegacyProjectsRestorePlan, String> {
    if !schema_object_exists(connection, "table", PROJECTS_LEGACY_BACKUP_TABLE_NAME)? {
        return Ok(LegacyProjectsRestorePlan {
            allow_restore: false,
        });
    }
    let projects_exists = schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)?;
    let projects_columns = if projects_exists {
        load_table_columns(connection, PROJECTS_TABLE_NAME)?
    } else {
        Vec::new()
    };
    let projects_current = projects_exists && projects_columns == EXPECTED_PROJECTS_COLUMNS;
    if initial_version >= 2 {
        if projects_current {
            return Ok(LegacyProjectsRestorePlan {
                allow_restore: false,
            });
        }
        return Err(format!(
            "ambiguous legacy backup state: schema version {initial_version} has '{PROJECTS_LEGACY_BACKUP_TABLE_NAME}' but '{PROJECTS_TABLE_NAME}' is missing or has unexpected columns {projects_columns:?}; refusing automatic restore"
        ));
    }
    if projects_current {
        // A modern-looking table without a version marker: never re-merge the backup
        // automatically, because that would resurrect deleted projects.
        return Ok(LegacyProjectsRestorePlan {
            allow_restore: false,
        });
    }
    Ok(LegacyProjectsRestorePlan {
        allow_restore: true,
    })
}

fn upgrade_relationship_people_table(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", "relationship_people")? {
        return Ok(());
    }
    let columns = load_table_columns(connection, "relationship_people")?;
    if columns.iter().any(|column| column == "relationship_label")
        && columns.iter().any(|column| column == "is_legacy")
    {
        return Ok(());
    }

    execute_schema_rebuild_with_foreign_keys_disabled(
        connection,
        r#"
        DROP TABLE IF EXISTS relationship_people_next;
        CREATE TABLE relationship_people_next (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL CHECK(length(trim(name)) > 0),
            relationship_type_id TEXT NULL REFERENCES relationship_types(id) ON DELETE RESTRICT,
            relationship_label TEXT NULL CHECK(relationship_label IS NULL OR length(trim(relationship_label)) > 0),
            is_archived INTEGER NOT NULL DEFAULT 0 CHECK(is_archived IN (0, 1)),
            is_legacy INTEGER NOT NULL DEFAULT 0 CHECK(is_legacy IN (0, 1))
        );
        INSERT INTO relationship_people_next
            (id, name, relationship_type_id, relationship_label, is_archived, is_legacy)
        SELECT
            p.id,
            p.name,
            p.relationship_type_id,
            rt.label,
            p.is_archived,
            CASE
                WHEN (p.name = 'Друзья' AND p.relationship_type_id = 'friend')
                  OR (p.name = 'Новые знакомые' AND p.relationship_type_id = 'acquaintance')
                  OR (p.name = 'Неизвестные участники' AND p.relationship_type_id = 'acquaintance')
                THEN 1 ELSE 0 END
        FROM relationship_people p
        LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id;
        DROP TABLE relationship_people;
        ALTER TABLE relationship_people_next RENAME TO relationship_people;
        CREATE INDEX IF NOT EXISTS idx_task_relationship_participants_person_id
            ON task_relationship_participants(person_id);
        "#,
        "failed to migrate relationship people table",
    )
}

fn upgrade_projects_table_without_category(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)? {
        return Ok(());
    }

    let current_columns = load_table_columns(connection, PROJECTS_TABLE_NAME)?;
    if current_columns == EXPECTED_PROJECTS_COLUMNS {
        return Ok(());
    }

    if current_columns != LEGACY_PROJECTS_COLUMNS_WITH_CATEGORY {
        return Ok(());
    }

    execute_schema_rebuild_with_foreign_keys_disabled(
        connection,
        r#"
            DROP VIEW IF EXISTS project_with_tasks;
            DROP TRIGGER IF EXISTS tasks_after_insert_sync_project;
            DROP TRIGGER IF EXISTS tasks_after_update_sync_project;
            DROP TRIGGER IF EXISTS tasks_after_delete_sync_project;

            CREATE TABLE projects_next (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL CHECK(length(trim(name)) > 0),
                sum_time_length INTEGER NOT NULL DEFAULT 0 CHECK(sum_time_length >= 0),
                start_date TEXT NULL CHECK(
                    start_date IS NULL
                    OR (length(start_date) = 10 AND substr(start_date, 5, 1) = '-' AND substr(start_date, 8, 1) = '-')
                ),
                end_date TEXT NULL CHECK(
                    end_date IS NULL
                    OR (length(end_date) = 10 AND substr(end_date, 5, 1) = '-' AND substr(end_date, 8, 1) = '-')
                ),
                is_done INTEGER NOT NULL DEFAULT 0 CHECK(is_done IN (0, 1))
            );

            INSERT INTO projects_next (id, name, sum_time_length, start_date, end_date, is_done)
            SELECT id, name, sum_time_length, start_date, end_date, is_done
            FROM projects;

            DROP TABLE projects;
            ALTER TABLE projects_next RENAME TO projects;
            "#,
        "failed to migrate projects table away from category ownership",
    )
}

fn upgrade_projects_table_with_project_category_column(
    connection: &Connection,
) -> Result<(), String> {
    if !schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)? {
        return Ok(());
    }

    let current_columns = load_table_columns(connection, PROJECTS_TABLE_NAME)?;
    if current_columns == EXPECTED_PROJECTS_COLUMNS {
        return Ok(());
    }

    if current_columns != EXPECTED_PROJECTS_COLUMNS_BEFORE_PROJECT_CATEGORY {
        return Ok(());
    }

    connection
        .execute_batch(
            r#"
            ALTER TABLE projects
            ADD COLUMN project_category_id TEXT NULL CHECK(project_category_id IS NULL OR length(trim(project_category_id)) > 0);
            "#,
        )
        .map_err(|error| {
            format!("failed to add project_category_id column to projects table: {error}")
        })
}

fn upgrade_projects_table_with_note_column(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)? {
        return Ok(());
    }

    let current_columns = load_table_columns(connection, PROJECTS_TABLE_NAME)?;
    if current_columns == EXPECTED_PROJECTS_COLUMNS {
        return Ok(());
    }

    if current_columns != EXPECTED_PROJECTS_COLUMNS_BEFORE_NOTE {
        return Ok(());
    }

    connection
        .execute_batch(
            r#"
            ALTER TABLE projects
            ADD COLUMN note TEXT NULL CHECK(note IS NULL OR length(trim(note)) > 0);
            "#,
        )
        .map_err(|error| format!("failed to add optional note column to projects table: {error}"))
}

fn upgrade_tasks_table_with_note_column(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", TASKS_TABLE_NAME)? {
        return Ok(());
    }

    let current_columns = load_table_columns(connection, TASKS_TABLE_NAME)?;
    if current_columns == EXPECTED_TASKS_COLUMNS {
        return Ok(());
    }

    if current_columns != LEGACY_TASKS_COLUMNS_BEFORE_NOTE {
        return Ok(());
    }

    connection
        .execute_batch(
            r#"
            ALTER TABLE tasks
            ADD COLUMN note TEXT NULL CHECK(note IS NULL OR length(trim(note)) > 0);
            "#,
        )
        .map_err(|error| format!("failed to add optional note column to tasks table: {error}"))
}

fn upgrade_tasks_table_with_relationship_interaction_column(
    connection: &Connection,
) -> Result<(), String> {
    if !schema_object_exists(connection, "table", TASKS_TABLE_NAME)? {
        return Ok(());
    }
    if load_table_columns(connection, TASKS_TABLE_NAME)?
        != EXPECTED_TASKS_COLUMNS_BEFORE_RELATIONSHIPS
    {
        return Ok(());
    }
    connection.execute_batch(
        "ALTER TABLE tasks ADD COLUMN interaction_type_id TEXT NULL REFERENCES interaction_types(id) ON DELETE RESTRICT;",
    ).map_err(|error| format!("failed to add relationship interaction column to tasks table: {error}"))
}

pub(crate) fn schema_object_exists(
    connection: &Connection,
    object_type: &str,
    object_name: &str,
) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = ?1 AND name = ?2 LIMIT 1",
            [object_type, object_name],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map(|value| value.is_some())
        .map_err(|error| {
            format!(
                "failed to inspect sqlite schema object '{object_name}' of type '{object_type}': {error}"
            )
        })
}

pub(crate) fn load_table_columns(
    connection: &Connection,
    table_name: &str,
) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info(\"{table_name}\")"))
        .map_err(|error| format!("failed to inspect sqlite table '{table_name}': {error}"))?;

    let column_rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| format!("failed to load column list for '{table_name}': {error}"))?;

    column_rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect column list for '{table_name}': {error}"))
}

fn preserve_legacy_table_if_schema_mismatch(
    connection: &Connection,
    table_name: &str,
    expected_columns: &[&str],
    backup_table_name: &str,
) -> Result<bool, String> {
    if !schema_object_exists(connection, "table", table_name)? {
        return Ok(false);
    }

    if load_table_columns(connection, table_name)? == expected_columns {
        return Ok(false);
    }

    if schema_object_exists(connection, "table", backup_table_name)? {
        return Err(format!(
            "refusing to rename legacy table '{table_name}' because backup table '{backup_table_name}' already exists"
        ));
    }

    connection
        .execute_batch(&format!(
            "ALTER TABLE \"{table_name}\" RENAME TO \"{backup_table_name}\";"
        ))
        .map_err(|error| {
            format!(
                "failed to preserve legacy sqlite table '{table_name}' as '{backup_table_name}': {error}"
            )
        })?;

    Ok(true)
}

fn restore_or_merge_projects_from_legacy_backup(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)?
        || !schema_object_exists(connection, "table", PROJECTS_LEGACY_BACKUP_TABLE_NAME)?
    {
        return Ok(());
    }

    let backup_columns = load_table_columns(connection, PROJECTS_LEGACY_BACKUP_TABLE_NAME)?;
    if backup_columns != EXPECTED_PROJECTS_COLUMNS
        && backup_columns != EXPECTED_PROJECTS_COLUMNS_BEFORE_NOTE
        && backup_columns != EXPECTED_PROJECTS_COLUMNS_BEFORE_PROJECT_CATEGORY
    {
        return Ok(());
    }

    let project_category_expr = if backup_columns == EXPECTED_PROJECTS_COLUMNS
        || backup_columns == EXPECTED_PROJECTS_COLUMNS_BEFORE_NOTE
    {
        "backup.project_category_id"
    } else {
        "NULL"
    };
    let note_expr = if backup_columns == EXPECTED_PROJECTS_COLUMNS {
        "backup.note"
    } else {
        "NULL"
    };

    connection
        .execute_batch(&format!(
            r#"
            INSERT INTO "{PROJECTS_TABLE_NAME}" (
                id,
                name,
                sum_time_length,
                start_date,
                end_date,
                is_done,
                project_category_id,
                note
            )
            SELECT
                backup.id,
                backup.name,
                backup.sum_time_length,
                backup.start_date,
                backup.end_date,
                backup.is_done,
                {project_category_expr},
                {note_expr}
            FROM "{PROJECTS_LEGACY_BACKUP_TABLE_NAME}" backup
            WHERE NOT EXISTS (
                SELECT 1
                FROM "{PROJECTS_TABLE_NAME}" current
                WHERE current.id = backup.id
            );
            "#
        ))
        .map_err(|error| {
            format!(
                "failed to restore projects from '{PROJECTS_LEGACY_BACKUP_TABLE_NAME}': {error}"
            )
        })?;

    Ok(())
}

fn rebuild_tasks_table_with_current_project_fk_if_needed(
    connection: &Connection,
) -> Result<bool, String> {
    if !schema_object_exists(connection, "table", TASKS_TABLE_NAME)?
        || !schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)?
    {
        return Ok(false);
    }

    if load_table_columns(connection, TASKS_TABLE_NAME)? != EXPECTED_TASKS_COLUMNS {
        return Ok(false);
    }

    if load_task_project_fk(connection)?.is_some_and(|foreign_key| {
        foreign_key.target_table == PROJECTS_TABLE_NAME
            && foreign_key.on_delete.eq_ignore_ascii_case("SET NULL")
    }) {
        return Ok(false);
    }

    execute_schema_rebuild_with_foreign_keys_disabled(
        connection,
        r#"
            DROP VIEW IF EXISTS project_with_tasks;
            DROP TRIGGER IF EXISTS tasks_after_insert_sync_project;
            DROP TRIGGER IF EXISTS tasks_after_update_sync_project;
            DROP TRIGGER IF EXISTS tasks_after_delete_sync_project;

            CREATE TABLE tasks_next (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                category_id TEXT NOT NULL CHECK(length(trim(category_id)) > 0),
                time_length INTEGER NOT NULL CHECK(time_length >= 0),
                date TEXT NOT NULL CHECK(
                    length(date) = 10
                    AND substr(date, 5, 1) = '-'
                    AND substr(date, 8, 1) = '-'
                ),
                project_id INTEGER NULL REFERENCES projects(id) ON DELETE SET NULL,
                is_project_closing_task INTEGER NOT NULL DEFAULT 0 CHECK(is_project_closing_task IN (0, 1)),
                note TEXT NULL CHECK(note IS NULL OR length(trim(note)) > 0),
                interaction_type_id TEXT NULL REFERENCES interaction_types(id) ON DELETE RESTRICT
            );

            INSERT INTO tasks_next (
                id,
                category_id,
                time_length,
                date,
                project_id,
                is_project_closing_task,
                note,
                interaction_type_id
            )
            SELECT
                id,
                category_id,
                time_length,
                date,
                CASE
                    WHEN project_id IS NULL THEN NULL
                    WHEN EXISTS(SELECT 1 FROM projects WHERE id = tasks.project_id) THEN project_id
                    ELSE NULL
                END,
                CASE
                    WHEN project_id IS NULL THEN 0
                    WHEN EXISTS(SELECT 1 FROM projects WHERE id = tasks.project_id) THEN is_project_closing_task
                    ELSE 0
                END,
                note,
                interaction_type_id
            FROM tasks;

            DROP TABLE tasks;
            ALTER TABLE tasks_next RENAME TO tasks;
            "#,
        "failed to rebuild tasks table with current project foreign key",
    )?;

    Ok(true)
}

fn execute_schema_rebuild_with_foreign_keys_disabled(
    connection: &Connection,
    sql: &str,
    context: &str,
) -> Result<(), String> {
    connection
        .execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|error| {
            format!("{context}: failed to disable foreign key enforcement: {error}")
        })?;

    let rebuild_result = connection.execute_batch(sql);
    let restore_result = connection.execute_batch("PRAGMA foreign_keys = ON;");

    if let Err(error) = rebuild_result {
        if let Err(restore_error) = restore_result {
            return Err(format!(
                "{context}: {error}; additionally failed to restore foreign key enforcement: {restore_error}"
            ));
        }

        return Err(format!("{context}: {error}"));
    }

    restore_result
        .map_err(|error| format!("{context}: failed to restore foreign key enforcement: {error}"))
}

struct TaskProjectForeignKey {
    target_table: String,
    on_delete: String,
}

fn load_task_project_fk(connection: &Connection) -> Result<Option<TaskProjectForeignKey>, String> {
    let mut statement = connection
        .prepare("PRAGMA foreign_key_list(\"tasks\")")
        .map_err(|error| format!("failed to inspect tasks foreign keys: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(6)?,
            ))
        })
        .map_err(|error| format!("failed to load tasks foreign keys: {error}"))?;

    for row in rows {
        let (target_table, from_column, on_delete) =
            row.map_err(|error| format!("failed to read tasks foreign key row: {error}"))?;
        if from_column == "project_id" {
            return Ok(Some(TaskProjectForeignKey {
                target_table,
                on_delete,
            }));
        }
    }

    Ok(None)
}

fn clear_projectless_closing_tasks(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", TASKS_TABLE_NAME)? {
        return Ok(());
    }

    connection
        .execute(
            "UPDATE tasks
             SET is_project_closing_task = 0
             WHERE project_id IS NULL
               AND is_project_closing_task = 1",
            [],
        )
        .map_err(|error| format!("failed to clear projectless closing tasks: {error}"))?;

    Ok(())
}

fn recalculate_project_rollups(connection: &Connection) -> Result<(), String> {
    if !schema_object_exists(connection, "table", PROJECTS_TABLE_NAME)?
        || !schema_object_exists(connection, "table", TASKS_TABLE_NAME)?
    {
        return Ok(());
    }

    connection
        .execute_batch(
            r#"
            UPDATE projects
            SET
                sum_time_length = COALESCE(
                    (SELECT SUM(time_length) FROM tasks WHERE project_id = projects.id),
                    0
                ),
                start_date = (SELECT MIN(date) FROM tasks WHERE project_id = projects.id),
                end_date = (
                    SELECT MAX(date)
                    FROM tasks
                    WHERE project_id = projects.id
                      AND is_project_closing_task = 1
                ),
                is_done = CASE
                    WHEN EXISTS(
                        SELECT 1
                        FROM tasks
                        WHERE project_id = projects.id
                          AND is_project_closing_task = 1
                    ) THEN 1
                    ELSE 0
                END;
            "#,
        )
        .map_err(|error| format!("failed to recalculate project rollups: {error}"))
}

fn sync_autoincrement_sequence(connection: &Connection, table_name: &str) -> Result<(), String> {
    if !schema_object_exists(connection, "table", table_name)?
        || !schema_object_exists(connection, "table", "sqlite_sequence")?
    {
        return Ok(());
    }

    let max_id = connection
        .query_row(
            &format!("SELECT COALESCE(MAX(id), 0) FROM \"{table_name}\""),
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("failed to load max id for '{table_name}': {error}"))?;

    let updated_rows = connection
        .execute(
            "UPDATE sqlite_sequence
             SET seq = CASE WHEN seq < ?2 THEN ?2 ELSE seq END
             WHERE name = ?1",
            params![table_name, max_id],
        )
        .map_err(|error| format!("failed to update sqlite sequence for '{table_name}': {error}"))?;

    if updated_rows == 0 {
        connection
            .execute(
                "INSERT INTO sqlite_sequence (name, seq) VALUES (?1, ?2)",
                params![table_name, max_id],
            )
            .map_err(|error| {
                format!("failed to insert sqlite sequence for '{table_name}': {error}")
            })?;
    }

    Ok(())
}
