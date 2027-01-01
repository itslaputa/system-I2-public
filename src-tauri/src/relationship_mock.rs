//! Dev-only disposable mock data for the relationships feature.
//!
//! Seeds structured relationship records (category `10036`) into the selected
//! dev runtime. Every mock task carries the `[mock-relationship-seed]` note
//! marker; on a mock-only database each run deletes previously marked rows
//! (participant links cascade) and reinserts the current set. The seeder
//! refuses to run against a database that already contains non-mock tasks,
//! so a copied live/runtime database is never polluted with fake history.

#[cfg(debug_assertions)]
use rusqlite::{params, OptionalExtension};

pub const MOCK_NOTE_MARKER: &str = "[mock-relationship-seed]";

#[cfg(debug_assertions)]
const MOCK_PEOPLE: &[(&str, &str, bool)] = &[
    ("Мама", "family", false),
    ("Папа", "family", false),
    ("Участник Е", "family", false),
    ("Участник А", "best-friend", false),
    ("Участник Б", "girlfriend", false),
    ("Участник В", "friend", false),
    ("Участник Д", "friend", false),
    ("Участник А", "friend", false),
    ("Участник Г", "friend", true),
];

/// `(name, relationship_type_id)` pairs, because person names are not unique.
#[cfg(debug_assertions)]
type ParticipantRef = (&'static str, &'static str);

#[cfg(debug_assertions)]
struct MockTask {
    date: &'static str,
    time_length: i64,
    interaction_type_id: &'static str,
    participants: &'static [ParticipantRef],
    note: &'static str,
}

#[cfg(debug_assertions)]
const MOCK_TASKS: &[MockTask] = &[
    MockTask {
        date: "2026-09-17",
        time_length: 60,
        interaction_type_id: "walk",
        participants: &[("Участник Б", "girlfriend")],
        note: "Демо-маршрут А",
    },
    MockTask {
        date: "2026-09-16",
        time_length: 45,
        interaction_type_id: "phone-call",
        participants: &[("Мама", "family")],
        note: "Пробный звонок",
    },
    MockTask {
        date: "2026-09-15",
        time_length: 90,
        interaction_type_id: "conversation",
        participants: &[("Участник А", "best-friend"), ("Участник В", "friend")],
        note: "Обсуждение правил игры",
    },
    MockTask {
        date: "2026-09-14",
        time_length: 120,
        interaction_type_id: "walk",
        participants: &[("Участник В", "friend"), ("Участник Д", "friend")],
        note: "",
    },
    MockTask {
        date: "2026-09-13",
        time_length: 30,
        interaction_type_id: "conversation",
        participants: &[("Участник Б", "girlfriend")],
        note: "Выбор маршрута",
    },
    MockTask {
        date: "2026-09-12",
        time_length: 75,
        interaction_type_id: "walk",
        participants: &[("Участник А", "best-friend")],
        note: "Демо-маршрут Б",
    },
    MockTask {
        date: "2026-09-11",
        time_length: 20,
        interaction_type_id: "phone-call",
        participants: &[("Участник Е", "family")],
        note: "Проверка связи",
    },
    MockTask {
        date: "2026-09-10",
        time_length: 150,
        interaction_type_id: "conversation",
        participants: &[("Папа", "family"), ("Мама", "family")],
        note: "Обсуждение макета",
    },
    MockTask {
        date: "2026-09-08",
        time_length: 90,
        interaction_type_id: "walk",
        participants: &[("Участник Г", "friend")],
        note: "Демо-маршрут В",
    },
    MockTask {
        date: "2026-09-06",
        time_length: 65,
        interaction_type_id: "phone-call",
        participants: &[("Мама", "family")],
        note: "",
    },
    MockTask {
        date: "2026-09-03",
        time_length: 40,
        interaction_type_id: "conversation",
        participants: &[("Участник Д", "friend")],
        note: "Выбор площадки",
    },
    MockTask {
        date: "2026-09-01",
        time_length: 180,
        interaction_type_id: "walk",
        participants: &[
            ("Участник Б", "girlfriend"),
            ("Участник В", "friend"),
            ("Участник А", "best-friend"),
        ],
        note: "Групповой демомаршрут",
    },
];

/// Seeds mock relationship people and structured tasks. Returns the number of
/// seeded tasks. Idempotent per run on disposable databases: people are
/// ensured by `(name, relationship_type_id)`, previous mock tasks are
/// replaced. Refuses to run when the database already contains non-mock
/// tasks, protecting copied live data.
#[cfg(debug_assertions)]
pub fn seed_dev_relationship_mock_data() -> Result<usize, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection.transaction().map_err(|e| e.to_string())?;

    let live_tasks: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE note IS NULL OR note NOT LIKE ?1 || '%'",
            params![MOCK_NOTE_MARKER],
            |row| row.get(0),
        )
        .map_err(|e| format!("failed to inspect existing tasks: {e}"))?;
    if live_tasks > 0 {
        return Err(format!(
            "refusing to seed mock relationship tasks: the selected runtime already contains \
             {live_tasks} non-mock task(s); mock data is only for disposable dev databases"
        ));
    }

    for (name, type_id, archived) in MOCK_PEOPLE {
        transaction
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id, is_archived)
                 SELECT ?1, ?2, ?3
                 WHERE NOT EXISTS (
                     SELECT 1 FROM relationship_people
                     WHERE name = ?1 AND relationship_type_id = ?2
                 )",
                params![name, type_id, *archived as i64],
            )
            .map_err(|e| format!("failed to seed mock person '{name}': {e}"))?;
    }

    transaction
        .execute(
            "DELETE FROM tasks WHERE note LIKE ?1 || '%'",
            params![MOCK_NOTE_MARKER],
        )
        .map_err(|e| format!("failed to remove previous mock relationship tasks: {e}"))?;

    for task in MOCK_TASKS {
        transaction
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note, interaction_type_id)
                 VALUES (?1, ?2, ?3, NULL, 0, ?4, ?5)",
                params![
                    crate::relationships::CATEGORY_ID,
                    task.time_length,
                    task.date,
                    mock_note(task.note),
                    task.interaction_type_id,
                ],
            )
            .map_err(|e| format!("failed to seed mock task on {}: {e}", task.date))?;
        let task_id = transaction.last_insert_rowid();
        for (name, type_id) in task.participants {
            let person_id = mock_person_id(&transaction, name, type_id)?;
            transaction
                .execute(
                    "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (?1, ?2)",
                    params![task_id, person_id],
                )
                .map_err(|e| {
                    format!("failed to link '{name}' to mock task on {}: {e}", task.date)
                })?;
        }
    }

    transaction.commit().map_err(|e| e.to_string())?;
    Ok(MOCK_TASKS.len())
}

#[cfg(debug_assertions)]
fn mock_note(text: &str) -> String {
    if text.is_empty() {
        MOCK_NOTE_MARKER.to_string()
    } else {
        format!("{MOCK_NOTE_MARKER} {text}")
    }
}

#[cfg(debug_assertions)]
fn mock_person_id(
    connection: &rusqlite::Connection,
    name: &str,
    type_id: &str,
) -> Result<i64, String> {
    connection
        .query_row(
            "SELECT id FROM relationship_people WHERE name = ?1 AND relationship_type_id = ?2 ORDER BY id LIMIT 1",
            params![name, type_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("mock person '{name}' ({type_id}) not found after seeding"))
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{seed_dev_relationship_mock_data, MOCK_NOTE_MARKER, MOCK_PEOPLE, MOCK_TASKS};
    use std::collections::HashSet;

    #[test]
    fn mock_fixture_data_stays_self_consistent() {
        let mut people: HashSet<(&str, &str)> = HashSet::new();
        for (name, type_id, _) in MOCK_PEOPLE {
            assert!(
                people.insert((*name, *type_id)),
                "mock people must stay unique by (name, relationship_type_id): duplicate {name}/{type_id}"
            );
        }
        for task in MOCK_TASKS {
            assert!(
                task.time_length >= 0,
                "mock task duration must not be negative"
            );
            for (name, type_id) in task.participants {
                assert!(
                    people.contains(&(*name, *type_id)),
                    "mock task on {} references unknown person {name}/{type_id}",
                    task.date
                );
            }
        }
        assert!(
            !MOCK_NOTE_MARKER.contains('%') && !MOCK_NOTE_MARKER.contains('_'),
            "mock note marker must stay LIKE-pattern safe"
        );
    }

    #[test]
    fn seeding_replaces_mock_rows_and_refuses_live_databases() {
        let database_path = crate::test_support::unique_temp_database_path("relationship-mock");
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

        let first_count = crate::storage::with_test_database_path(&database_path, || {
            seed_dev_relationship_mock_data()
        })
        .expect("expected first mock seed to succeed");
        assert_eq!(first_count, MOCK_TASKS.len());

        let second_count = crate::storage::with_test_database_path(&database_path, || {
            seed_dev_relationship_mock_data()
        })
        .expect("expected mock reseed on a mock-only database to succeed");
        assert_eq!(second_count, MOCK_TASKS.len());

        let count_mock_tasks = || {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            connection
                .query_row(
                    "SELECT COUNT(*) FROM tasks WHERE note LIKE ?1 || '%'",
                    [MOCK_NOTE_MARKER],
                    |row| row.get::<_, i64>(0),
                )
                .expect("expected mock task count")
        };
        assert_eq!(
            count_mock_tasks() as usize,
            MOCK_TASKS.len(),
            "reseed must replace, not duplicate, mock rows"
        );

        {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            connection
                .execute(
                    "INSERT INTO tasks (category_id, time_length, date) VALUES ('10061', 15, '2026-09-16')",
                    [],
                )
                .expect("expected manual task insert");
        }

        let refusal = crate::storage::with_test_database_path(&database_path, || {
            seed_dev_relationship_mock_data()
        })
        .expect_err("expected seeding into a database with live tasks to be refused");
        assert!(
            refusal.contains("non-mock task"),
            "refusal should explain the live-data guard, got: {refusal}"
        );
        assert_eq!(
            count_mock_tasks() as usize,
            MOCK_TASKS.len(),
            "refused run must not add or remove any rows"
        );

        let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
            .expect("expected temp sqlite connection");

        let manual_tasks: i64 = connection
            .query_row("SELECT COUNT(*) FROM tasks WHERE note IS NULL", [], |row| {
                row.get(0)
            })
            .expect("expected manual task count");
        assert_eq!(manual_tasks, 1, "manual rows must survive the refused run");

        let archived_people: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM relationship_people WHERE is_archived = 1",
                [],
                |row| row.get(0),
            )
            .expect("expected archived people count");
        assert_eq!(
            archived_people, 1,
            "exactly the archived fixture person must be archived"
        );

        let expected_links: usize = MOCK_TASKS.iter().map(|task| task.participants.len()).sum();
        let participant_links: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM task_relationship_participants",
                [],
                |row| row.get(0),
            )
            .expect("expected participant link count");
        assert_eq!(participant_links as usize, expected_links);

        let broken_rows: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM tasks t
                 WHERE t.note LIKE ?1 || '%'
                   AND (
                     t.interaction_type_id IS NULL
                     OR t.project_id IS NOT NULL
                     OR t.is_project_closing_task = 1
                     OR NOT EXISTS (SELECT 1 FROM task_relationship_participants x WHERE x.task_id = t.id)
                   )",
                [MOCK_NOTE_MARKER],
                |row| row.get(0),
            )
            .expect("expected broken mock row count");
        assert_eq!(
            broken_rows, 0,
            "every mock row must be a valid structured relationship record"
        );

        crate::test_support::cleanup_database_artifacts(&database_path);
    }
}
