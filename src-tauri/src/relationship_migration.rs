//! One-time, idempotent migration of historical legacy relationship records.
//!
//! Legacy relationship rows (categories `10036`–`10043`, `10063`, `10064`,
//! `10087`, `10094`) carry their
//! "who" only inside the category label. This migration promotes them to the
//! structured model: clear names and roles become people
//! (for example, a family call becomes a family contact), and
//! categories without a clear person get an honest placeholder person for
//! statistics. Each migrated row receives its interaction type from the category meaning;
//! dates, minutes, notes, and every other task field stay untouched.
//!
//! Idempotent by construction: only pure-legacy rows (no interaction type,
//! no participant links) are processed; people and types are ensured with
//! existence checks; links use INSERT OR IGNORE. Ordinary tasks are never
//! touched — only rows inside the legacy relationship id set.

#[cfg(debug_assertions)]
use rusqlite::{params, Connection, OptionalExtension};

/// Historical relationship categories with a clear person and role:
/// (category id) → (person name, relationship type id, interaction type id).
#[cfg(debug_assertions)]
fn legacy_participant_plan(
    category_id: &str,
) -> Option<(&'static str, &'static str, &'static str)> {
    match category_id {
        "10037" => Some(("Мама", "family", "phone-call")),
        "10038" => Some(("Друзья", "friend", "phone-call")),
        "10039" => Some(("Мама", "family", "conversation")),
        "10040" => Some(("Друзья", "friend", "conversation")),
        "10063" => Some(("Новые знакомые", "acquaintance", "conversation")),
        "10087" => Some(("Участник 1", "acquaintance", "conversation")),
        "10094" => Some(("Участник 2", "acquaintance", "conversation")),
        _ => None,
    }
}

/// Fallback for legacy-subtree rows without a clear person
/// (root `10036`, holiday subcategories).
#[cfg(debug_assertions)]
const DEFAULT_PERSON: &str = "Неизвестные участники";
#[cfg(debug_assertions)]
const DEFAULT_RELATIONSHIP_TYPE_ID: &str = "acquaintance";
#[cfg(debug_assertions)]
const DEFAULT_INTERACTION_TYPE_ID: &str = "conversation";

#[cfg(debug_assertions)]
const MIGRATION_LEGACY_CATEGORY_IDS: &[&str] = &[
    "10036", "10037", "10038", "10039", "10040", "10041", "10042", "10043", "10063", "10064",
    "10087", "10094",
];

#[cfg(debug_assertions)]
const MIGRATION_RELATIONSHIP_TYPES: &[(&str, &str)] = &[("acquaintance", "Знакомый")];

#[cfg(debug_assertions)]
const MIGRATION_PEOPLE: &[(&str, &str)] = &[
    ("Мама", "family"),
    ("Друзья", "friend"),
    ("Новые знакомые", "acquaintance"),
    ("Участник 1", "acquaintance"),
    ("Участник 2", "acquaintance"),
    (DEFAULT_PERSON, DEFAULT_RELATIONSHIP_TYPE_ID),
];

#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationReport {
    pub migrated_tasks: i64,
    pub links_created: i64,
    pub people_ensured: usize,
    pub normalized_project_attachments: i64,
}

/// Runs the migration against the selected dev runtime. Debug-only like the
/// other dev seeders; release runtimes are never migrated by dev tools.
#[cfg(debug_assertions)]
pub fn migrate_legacy_relationship_tasks() -> Result<MigrationReport, String> {
    let connection = crate::storage::open_app_database_connection()?;
    migrate_legacy_relationship_tasks_with_connection(&connection)
}

/// Runs the migration against an explicit SQLite file (the bin accepts a path
/// so a working-database copy can be migrated and verified before touching
/// the live bundle). Debug-only.
#[cfg(debug_assertions)]
pub fn migrate_legacy_relationship_tasks_at_path(
    database_path: &std::path::Path,
) -> Result<MigrationReport, String> {
    let connection = crate::storage::open_database(database_path)?;
    migrate_legacy_relationship_tasks_with_connection(&connection)
}

#[cfg(debug_assertions)]
pub fn migrate_legacy_relationship_tasks_with_connection(
    connection: &Connection,
) -> Result<MigrationReport, String> {
    let transaction = connection
        .unchecked_transaction()
        .map_err(|e| e.to_string())?;

    for (type_id, label) in MIGRATION_RELATIONSHIP_TYPES {
        transaction
            .execute(
                "INSERT INTO relationship_types (id, label) VALUES (?1, ?2)
                 ON CONFLICT(id) DO NOTHING",
                params![type_id, label],
            )
            .map_err(|e| format!("failed to ensure relationship type '{type_id}': {e}"))?;
    }

    let mut people_ensured = 0usize;
    for (name, type_id) in MIGRATION_PEOPLE {
        let inserted = transaction
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id, relationship_label, is_legacy)
                 SELECT ?1, ?2, (SELECT label FROM relationship_types WHERE id=?2),
                        CASE WHEN (?1 IN ('Друзья','Новые знакомые','Неизвестные участники','Участник 1','Участник 2')) THEN 1 ELSE 0 END
                 WHERE NOT EXISTS (
                     SELECT 1 FROM relationship_people
                     WHERE name = ?1 AND relationship_type_id = ?2
                 )",
                params![name, type_id],
            )
            .map_err(|e| format!("failed to ensure migration person '{name}': {e}"))?;
        people_ensured += inserted as usize;
    }

    let candidates: Vec<(i64, String)> = {
        let mut statement = transaction
            .prepare(&format!(
                "SELECT id, category_id FROM tasks
                 WHERE interaction_type_id IS NULL
                   AND category_id IN ({})
                   AND NOT EXISTS (
                       SELECT 1 FROM task_relationship_participants x WHERE x.task_id = tasks.id
                   )
                 ORDER BY id ASC",
                MIGRATION_LEGACY_CATEGORY_IDS
                    .iter()
                    .map(|id| format!("'{id}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
            .map_err(|e| format!("failed to prepare legacy candidate query: {e}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| format!("failed to query legacy candidates: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("failed to collect legacy candidates: {e}"))?
    };

    let mut migrated_tasks = 0i64;
    let mut links_created = 0i64;

    for (task_id, category_id) in candidates {
        let (person_name, relationship_type_id, interaction_type_id) =
            legacy_participant_plan(&category_id).unwrap_or((
                DEFAULT_PERSON,
                DEFAULT_RELATIONSHIP_TYPE_ID,
                DEFAULT_INTERACTION_TYPE_ID,
            ));

        let person_id: i64 = transaction
            .query_row(
                "SELECT id FROM relationship_people WHERE name = ?1 AND relationship_type_id = ?2
                 ORDER BY id LIMIT 1",
                params![person_name, relationship_type_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                format!("migration person '{person_name}' ({relationship_type_id}) not found")
            })?;

        transaction
            .execute(
                "UPDATE tasks SET interaction_type_id = ?1 WHERE id = ?2",
                params![interaction_type_id, task_id],
            )
            .map_err(|e| format!("failed to set interaction type on task {task_id}: {e}"))?;

        links_created += transaction
            .execute(
                "INSERT OR IGNORE INTO task_relationship_participants (task_id, person_id)
                 VALUES (?1, ?2)",
                params![task_id, person_id],
            )
            .map_err(|e| format!("failed to link task {task_id} to person {person_id}: {e}"))?
            as i64;

        migrated_tasks += 1;
    }

    // Structured relationship records must never carry a project or a closing
    // flag. Any structured row that still does is detached here, and the
    // historical project context is preserved transparently in the task note
    // instead of the forbidden project link.
    let structured_with_project: Vec<(i64, Option<i64>, bool, Option<String>)> = {
        let mut statement = transaction
            .prepare(
                "SELECT id, project_id, is_project_closing_task, note FROM tasks
                 WHERE interaction_type_id IS NOT NULL
                   AND (project_id IS NOT NULL OR is_project_closing_task = 1)
                 ORDER BY id ASC",
            )
            .map_err(|e| format!("failed to prepare structured project audit query: {e}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, i64>(2)? != 0,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .map_err(|e| format!("failed to query structured project audit: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("failed to collect structured project audit: {e}"))?
    };

    let mut normalized_project_attachments = 0i64;
    for (task_id, project_id, closing, note) in structured_with_project {
        let project_context = match project_id {
            Some(project_id) => {
                let project_name: String = transaction
                    .query_row(
                        "SELECT name FROM projects WHERE id = ?1",
                        params![project_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| e.to_string())?
                    .unwrap_or_else(|| "неизвестный проект".to_string());
                format!(
                    "[legacy-relationship-migration] историческая привязка к проекту \
                     «{project_name}» (id {project_id}){}",
                    if closing {
                        ", запись закрывала проект"
                    } else {
                        ""
                    }
                )
            }
            None => "[legacy-relationship-migration] запись помечалась закрывающей проект \
                     без сохранённой привязки"
                .to_string(),
        };
        let next_note = match note.as_deref().map(str::trim) {
            Some(existing) if !existing.is_empty() => {
                format!("{existing}. {project_context}")
            }
            _ => project_context,
        };

        transaction
            .execute(
                "UPDATE tasks SET project_id = NULL, is_project_closing_task = 0, note = ?1
                 WHERE id = ?2",
                params![next_note, task_id],
            )
            .map_err(|e| format!("failed to detach project from task {task_id}: {e}"))?;

        normalized_project_attachments += 1;
    }

    transaction.commit().map_err(|e| e.to_string())?;

    Ok(MigrationReport {
        migrated_tasks,
        links_created,
        people_ensured,
        normalized_project_attachments,
    })
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{
        migrate_legacy_relationship_tasks_at_path,
        migrate_legacy_relationship_tasks_with_connection,
    };
    use rusqlite::params;
    use std::path::PathBuf;

    fn open_test_connection(scope: &str) -> (PathBuf, rusqlite::Connection) {
        let database_path = crate::test_support::unique_temp_database_path(scope);
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
        let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
            .expect("expected temp sqlite connection");
        (database_path, connection)
    }

    fn count(connection: &rusqlite::Connection, sql: &str) -> i64 {
        connection
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .expect("expected scalar count query to succeed")
    }

    #[test]
    fn failed_migration_rolls_back_to_the_exact_prior_state() {
        let (database_path, connection) = open_test_connection("rel-migration-rollback");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 45, '2026-01-10')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10039', 60, '2026-01-11')",
                [],
            )
            .unwrap();
        // Removing a seeded interaction type makes the first 'conversation'
        // assignment fail on a foreign-key violation in the middle of the run
        // (10037/phone-call precedes 10039/conversation by id order).
        connection
            .execute(
                "DELETE FROM interaction_types WHERE id = 'conversation'",
                [],
            )
            .unwrap();

        let failure = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect_err("expected the missing interaction type to fail the run");
        assert!(
            failure.contains("failed to set interaction type"),
            "failure should come from the interaction assignment, got: {failure}"
        );

        // People, lookup types, links, and interaction assignments are all
        // written before the failure; every one of them must be undone.
        assert_eq!(
            count(
                &connection,
                "SELECT COUNT(*) FROM tasks WHERE interaction_type_id IS NOT NULL"
            ),
            0,
            "interaction assignment must roll back"
        );
        assert_eq!(
            count(
                &connection,
                "SELECT COUNT(*) FROM task_relationship_participants"
            ),
            0,
            "participant links must roll back"
        );
        assert_eq!(
            count(&connection, "SELECT COUNT(*) FROM relationship_people"),
            0,
            "ensured people must roll back"
        );
        assert_eq!(
            count(
                &connection,
                "SELECT COUNT(*) FROM relationship_types WHERE id = 'acquaintance'"
            ),
            0,
            "ensured lookup value must roll back"
        );

        // Restoring the type lets a clean rerun migrate everything, proving
        // the failed run left no partial state behind.
        connection
            .execute(
                "INSERT INTO interaction_types (id, label) VALUES ('conversation', 'Разговор')",
                [],
            )
            .unwrap();
        let report = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect("expected clean rerun after the rollback");
        assert_eq!(report.migrated_tasks, 2);
        assert_eq!(report.links_created, 2);

        crate::test_support::cleanup_database_artifacts(&database_path);
    }

    #[test]
    fn legacy_row_with_existing_participant_link_is_not_a_candidate() {
        let (database_path, connection) = open_test_connection("rel-migration-partial-link");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10039', 60, '2026-01-11')",
                [],
            )
            .unwrap();
        let partial_task_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 45, '2026-01-10')",
                [],
            )
            .unwrap();
        let people = crate::relationships::seed_test_relationship_people(&connection)
            .expect("expected relationship test fixtures");
        connection
            .execute(
                "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (?1, ?2)",
                params![partial_task_id, people[0]],
            )
            .unwrap();

        let report = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect("expected migration to succeed");
        assert_eq!(
            report.migrated_tasks, 1,
            "only the pure-legacy row without links is a candidate"
        );
        assert_eq!(report.links_created, 1);

        let partial_row: (Option<String>, i64) = connection
            .query_row(
                "SELECT interaction_type_id,
                        (SELECT COUNT(*) FROM task_relationship_participants WHERE task_id = ?1)
                 FROM tasks WHERE id = ?1",
                [partial_task_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            partial_row.0, None,
            "a row that already has a participant link is not pure-legacy and must stay untouched"
        );
        assert_eq!(
            partial_row.1, 1,
            "the pre-existing link must not be duplicated or removed"
        );

        crate::test_support::cleanup_database_artifacts(&database_path);
    }

    #[test]
    fn rerun_after_partial_external_edits_migrates_nothing_new() {
        let (database_path, connection) = open_test_connection("rel-migration-reedit");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 45, '2026-01-10')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10039', 60, '2026-01-11')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10041', 20, '2026-01-12')",
                [],
            )
            .unwrap();

        let first = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect("expected first migration run");
        assert_eq!(first.migrated_tasks, 3);

        // Holiday rows fall back to the placeholder person/interaction plan.
        let holiday_person: String = connection
            .query_row(
                "SELECT p.name FROM tasks t
                 JOIN task_relationship_participants x ON x.task_id = t.id
                 JOIN relationship_people p ON p.id = x.person_id
                 WHERE t.category_id = '10041'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(holiday_person, "Неизвестные участники");

        // External edit 1: interaction type cleared, participant link kept.
        connection
            .execute(
                "UPDATE tasks SET interaction_type_id = NULL WHERE category_id = '10037'",
                [],
            )
            .unwrap();
        // External edit 2: participant link removed, interaction type kept.
        connection
            .execute(
                "DELETE FROM task_relationship_participants
                 WHERE task_id = (SELECT id FROM tasks WHERE category_id = '10039')",
                [],
            )
            .unwrap();

        let second = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect("expected idempotent rerun after external edits");
        assert_eq!(
            second.migrated_tasks, 0,
            "neither partially-edited row is pure-legacy again, so nothing is re-migrated"
        );
        assert_eq!(second.links_created, 0);
        assert_eq!(second.people_ensured, 0);

        let edited_type_kept: (Option<String>, i64) = connection
            .query_row(
                "SELECT interaction_type_id,
                        (SELECT COUNT(*) FROM task_relationship_participants WHERE task_id = tasks.id)
                 FROM tasks WHERE category_id = '10039'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            edited_type_kept,
            (Some("conversation".to_string()), 0),
            "row with a kept interaction type must not regain a link"
        );
        assert_eq!(
            count(
                &connection,
                "SELECT COUNT(*) FROM task_relationship_participants"
            ),
            2,
            "the kept link on 10037 and the fallback link on 10041 must survive"
        );

        crate::test_support::cleanup_database_artifacts(&database_path);
    }

    #[test]
    fn migrates_explicit_database_path_for_the_bin_workflow() {
        let database_path = crate::test_support::unique_temp_database_path("rel-migration-path");
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
        {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            connection
                .execute(
                    "INSERT INTO tasks (category_id, time_length, date) VALUES ('10038', 30, '2026-02-01')",
                    [],
                )
                .unwrap();
        }

        let report = migrate_legacy_relationship_tasks_at_path(&database_path)
            .expect("expected path-based migration to succeed");
        assert_eq!(report.migrated_tasks, 1);
        assert_eq!(report.links_created, 1);

        let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
            .expect("expected temp sqlite connection");
        let person_name: String = connection
            .query_row(
                "SELECT p.name FROM task_relationship_participants x
                 JOIN relationship_people p ON p.id = x.person_id",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(person_name, "Друзья", "10038 maps to Друзья/friend");
        let interaction: String = connection
            .query_row("SELECT interaction_type_id FROM tasks", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(interaction, "phone-call", "10038 maps to phone-call");

        crate::test_support::cleanup_database_artifacts(&database_path);
    }

    #[test]
    fn migrates_legacy_rows_once_preserves_time_and_skips_ordinary_tasks() {
        let database_path = crate::test_support::unique_temp_database_path("rel-migration");
        let category_file_path = crate::test_support::unique_temp_json_path("rel-migration");
        crate::test_support::seed_minimal_category_file(&category_file_path);
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
        let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
            .expect("expected temp sqlite connection");

        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, note) VALUES ('10037', 45, '2026-01-10', 'Созвон')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, note) VALUES ('10039', 60, '2026-01-11', NULL)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, note) VALUES ('10063', 25, '2026-01-12', NULL)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, note) VALUES ('10094', 40, '2026-01-12', NULL)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, note) VALUES ('10087', 15, '2026-01-12', NULL)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('10036', 70, '2026-01-13')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date) VALUES ('logic-math', 30, '2026-01-14')",
                [],
            )
            .unwrap();
        let project_id = crate::projects::repository::insert_task_project_into_connection(
            &connection,
            "Тестовый проект",
            None,
        )
        .expect("expected project insert");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note)
                 VALUES ('10039', 20, '2026-01-15', ?1, 1, 'Было важно')",
                params![project_id],
            )
            .unwrap();
        let minutes_before: i64 = connection
            .query_row("SELECT SUM(time_length) FROM tasks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(minutes_before, 305);

        let first = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect("expected first migration run");
        assert_eq!(first.migrated_tasks, 7);
        assert_eq!(first.links_created, 7);
        assert_eq!(first.people_ensured, 6);
        assert_eq!(first.normalized_project_attachments, 1);

        let minutes_after: i64 = connection
            .query_row("SELECT SUM(time_length) FROM tasks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(minutes_after, minutes_before, "time must not change");

        let structured_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE interaction_type_id IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(structured_count, 7, "every legacy row must be structured");

        let links: Vec<(i64, String, String)> = {
            let mut statement = connection
                .prepare(
                    "SELECT x.task_id, p.name, rt.id
                     FROM task_relationship_participants x
                     JOIN relationship_people p ON p.id = x.person_id
                     JOIN relationship_types rt ON rt.id = p.relationship_type_id
                     ORDER BY x.task_id",
                )
                .unwrap();
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .unwrap();
            rows.collect::<Result<Vec<_>, _>>().unwrap()
        };
        assert_eq!(links.len(), 7);
        assert!(links.iter().all(|(_, name, _)| [
            "Мама",
            "Друзья",
            "Новые знакомые",
            "Участник 1",
            "Участник 2",
            "Неизвестные участники"
        ]
        .contains(&name.as_str())));

        let interaction_by_task: Vec<(String, String)> = {
            let mut statement = connection
                .prepare(
                    "SELECT t.category_id, it.id FROM tasks t
                     JOIN interaction_types it ON it.id = t.interaction_type_id
                     ORDER BY t.date",
                )
                .unwrap();
            let rows = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .unwrap();
            rows.collect::<Result<Vec<_>, _>>().unwrap()
        };
        assert!(interaction_by_task.contains(&("10037".to_string(), "phone-call".to_string())));
        assert!(interaction_by_task.contains(&("10039".to_string(), "conversation".to_string())));
        assert!(interaction_by_task.contains(&("10063".to_string(), "conversation".to_string())));
        assert!(interaction_by_task.contains(&("10087".to_string(), "conversation".to_string())));
        assert!(interaction_by_task.contains(&("10094".to_string(), "conversation".to_string())));

        let ordinary_touched: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM tasks t
                 WHERE t.category_id = 'logic-math'
                   AND (t.interaction_type_id IS NOT NULL
                        OR EXISTS (SELECT 1 FROM task_relationship_participants x WHERE x.task_id = t.id))",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(ordinary_touched, 0, "ordinary tasks must never get people");

        let project_row = connection
            .query_row(
                "SELECT project_id, is_project_closing_task, note FROM tasks
                 WHERE category_id = '10039' AND date = '2026-01-15'",
                [],
                |row| {
                    Ok((
                        row.get::<_, Option<i64>>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            project_row.0, None,
            "migrated legacy row must not keep a project link"
        );
        assert_eq!(project_row.1, 0, "migrated legacy row must not be closing");
        let project_note = project_row.2.expect("migration note must exist");
        assert!(
            project_note.contains("Было важно"),
            "original note must survive"
        );
        assert!(project_note.contains("[legacy-relationship-migration]"));
        assert!(project_note.contains("Тестовый проект"));

        let project_rollup: (i64, i64, Option<String>) = connection
            .query_row(
                "SELECT sum_time_length, is_done, end_date FROM projects WHERE id = ?1",
                params![project_id],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            project_rollup,
            (0, 0, None),
            "project rollup triggers must recompute after the detachment"
        );

        let structured_with_project: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM tasks
                 WHERE interaction_type_id IS NOT NULL
                   AND (project_id IS NOT NULL OR is_project_closing_task = 1)",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            structured_with_project, 0,
            "no structured relationship task may keep a project or closing flag"
        );

        let second = migrate_legacy_relationship_tasks_with_connection(&connection)
            .expect("expected idempotent second run");
        assert_eq!(second.migrated_tasks, 0, "second run must migrate nothing");
        assert_eq!(second.links_created, 0, "second run must create no links");
        assert_eq!(
            second.normalized_project_attachments, 0,
            "second run must normalize nothing"
        );

        let links_total: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM task_relationship_participants",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(links_total, 7, "no duplicate links after reruns");

        let people_total: i64 = connection
            .query_row("SELECT COUNT(*) FROM relationship_people", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(people_total, 6, "no duplicate people after reruns");

        crate::test_support::cleanup_database_artifacts(&database_path);
        crate::test_support::cleanup_file(&category_file_path);
    }
}
