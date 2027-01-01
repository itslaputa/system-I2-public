#![cfg(test)]

use super::repository::{insert_task_into_connection, load_task_records_from_connection};
use super::service::{
    create_task_record, delete_task_record, load_task_records, update_task_record,
};
use crate::projects::repository::insert_task_project_into_connection;
use crate::projects::{add_task_project, CreateTaskProjectInput};
use std::fs;

#[test]
fn batch_creation_rolls_back_tasks_and_source_keys_if_a_later_row_exceeds_day_limit() {
    let database_path = crate::test_support::unique_temp_database_path("batch-rollback");
    let category_file_path = crate::test_support::unique_temp_json_path("batch-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let mut connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let input = |duration_minutes| super::CreateTaskInput {
        category_id: "logic-math".into(),
        project_id: None,
        action_id: None,
        task_date: "2026-03-12".into(),
        duration_minutes,
        is_project_closing_task: false,
        note: None,
        relationship: None,
        goal_ids: None,
    };
    crate::storage::with_test_category_tree_path(&category_file_path, || {
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .unwrap();
        let first = super::service::create_task_record_in_transaction(&transaction, input(1000))
            .expect("first record fits");
        transaction
            .execute(
                "INSERT INTO import_source_refs VALUES ('notes', 'test', 'event', ?1, ?1, 'facts')",
                [first.id.parse::<i64>().unwrap()],
            )
            .unwrap();
        let error = super::service::create_task_record_in_transaction(&transaction, input(441))
            .expect_err("the combined daily total exceeds 24 hours");
        assert!(error.contains("440"));
        transaction.rollback().unwrap();
    });
    for table in ["tasks", "import_source_refs", "import_batch_receipts"] {
        let count: i64 = connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0, "{table} must roll back");
    }
    drop(connection);
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn inserts_and_lists_tasks_from_sqlite() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");

    let project_id = insert_task_project_into_connection(&connection, "Учебный проект", None)
        .expect("expected sqlite project insert");
    insert_task_into_connection(
        &connection,
        "logic-math",
        90,
        "2026-03-12",
        Some(project_id),
        true,
        Some("Финальная глава"),
        None,
    )
    .expect("expected sqlite task insert");

    let tasks = load_task_records_from_connection(&connection).expect("expected task list to load");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].category_id, "logic-math");
    assert_eq!(tasks[0].time_length, 90);
    assert_eq!(tasks[0].note.as_deref(), Some("Финальная глава"));
    assert_eq!(tasks[0].project_label.as_deref(), Some("Учебный проект"));
    assert!(tasks[0].is_project_closing_task);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn public_create_and_delete_task_update_project_rollup() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let created_project = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            add_task_project(CreateTaskProjectInput {
                label: "Тестовый проект".to_string(),
                project_category_id: None,
                allowed_category_ids: Some(vec!["logic".into(), "mind".into()]),
                goal_ids: None,
            })
        })
    })
    .expect("expected project create through public API");

    let created_task = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "logic-math".to_string(),
                project_id: Some(created_project.id.clone()),
                action_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 45,
                is_project_closing_task: true,
                note: Some("Первая заметка".to_string()),
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect("expected task create through public API");

    let tasks = crate::storage::with_test_database_path(&database_path, load_task_records)
        .expect("expected task list through public API");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, created_task.id);
    assert_eq!(tasks[0].note.as_deref(), Some("Первая заметка"));

    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");
    let project_state: (i64, Option<String>, Option<String>, i64) = connection
        .query_row(
            "SELECT sum_time_length, start_date, end_date, is_done FROM projects WHERE id = ?1",
            [created_project
                .id
                .parse::<i64>()
                .expect("project id should parse")],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("expected project state after insert");
    assert_eq!(project_state.0, 45);
    assert_eq!(project_state.1.as_deref(), Some("2026-03-12"));
    assert_eq!(project_state.2.as_deref(), Some("2026-03-12"));
    assert_eq!(project_state.3, 1);

    crate::storage::with_test_database_path(&database_path, || delete_task_record(created_task.id))
        .expect("expected task delete through public API");

    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection after delete");
    let project_state_after_delete: (i64, Option<String>, Option<String>, i64) = connection
        .query_row(
            "SELECT sum_time_length, start_date, end_date, is_done FROM projects WHERE id = ?1",
            [created_project
                .id
                .parse::<i64>()
                .expect("project id should parse")],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("expected project state after task delete");
    assert_eq!(project_state_after_delete.0, 0);
    assert_eq!(project_state_after_delete.1, None);
    assert_eq!(project_state_after_delete.2, None);
    assert_eq!(project_state_after_delete.3, 0);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn allows_task_to_link_project_across_categories() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let created_project = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            add_task_project(CreateTaskProjectInput {
                label: "Глобальный проект".to_string(),
                project_category_id: None,
                allowed_category_ids: Some(vec!["logic".into(), "mind".into()]),
                goal_ids: None,
            })
        })
    })
    .expect("expected project create through public API");

    let created_task = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "mind-reading".to_string(),
                project_id: Some(created_project.id.clone()),
                action_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 30,
                is_project_closing_task: false,
                note: Some("Кросс-категорийная связь".to_string()),
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect("expected cross-category project link to work");

    assert_eq!(created_task.category_id, "mind-reading");
    assert_eq!(
        created_task.project_id.as_deref(),
        Some(created_project.id.as_str())
    );
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn public_update_task_changes_task_and_project_rollup() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let created_project = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            add_task_project(CreateTaskProjectInput {
                label: "Проект для правки".to_string(),
                project_category_id: None,
                allowed_category_ids: Some(vec!["logic".into(), "mind".into()]),
                goal_ids: None,
            })
        })
    })
    .expect("expected project create through public API");

    let created_task = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "mind-reading".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: Some("Черновик".to_string()),
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect("expected task create through public API");

    let updated_task = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: created_task.id.clone(),
                category_id: "logic-math".to_string(),
                project_id: Some(created_project.id.clone()),
                task_date: "2026-03-14".to_string(),
                duration_minutes: 65,
                is_project_closing_task: true,
                note: Some("Исправленная запись".to_string()),
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .expect("expected task update through public API");

    assert_eq!(updated_task.id, created_task.id);
    assert_eq!(updated_task.category_id, "logic-math");
    assert_eq!(updated_task.time_length, 65);
    assert_eq!(updated_task.date, "2026-03-14");
    assert_eq!(updated_task.note.as_deref(), Some("Исправленная запись"));
    assert_eq!(
        updated_task.project_id.as_deref(),
        Some(created_project.id.as_str())
    );
    assert!(updated_task.is_project_closing_task);

    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");
    let project_state: (i64, Option<String>, Option<String>, i64) = connection
        .query_row(
            "SELECT sum_time_length, start_date, end_date, is_done FROM projects WHERE id = ?1",
            [created_project
                .id
                .parse::<i64>()
                .expect("project id should parse")],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("expected project state after task update");
    assert_eq!(project_state.0, 65);
    assert_eq!(project_state.1.as_deref(), Some("2026-03-14"));
    assert_eq!(project_state.2.as_deref(), Some("2026-03-14"));
    assert_eq!(project_state.3, 1);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn rejects_update_to_closing_task_without_selected_project() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let created_task = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "mind-reading".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: None,
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect("expected task create through public API");

    let error = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: created_task.id,
                category_id: "mind-reading".to_string(),
                project_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 20,
                is_project_closing_task: true,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .expect_err("expected update to closing task without project to fail");

    assert!(error.contains("isProjectClosingTask cannot be true"));
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn normalizes_blank_task_note_to_none() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let created_task = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "mind-reading".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 15,
                is_project_closing_task: false,
                note: Some("   ".to_string()),
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect("expected task create with blank note");

    assert_eq!(created_task.note, None);
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn rejects_closing_task_without_selected_project() {
    let database_path = crate::test_support::unique_temp_database_path("tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let error = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "mind-reading".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-12".to_string(),
                duration_minutes: 20,
                is_project_closing_task: true,
                note: Some("Нельзя закрыть без проекта".to_string()),
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect_err("expected closing task without project to fail");

    assert!(error.contains("isProjectClosingTask cannot be true"));
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn creates_updates_and_clears_structured_relationship_tasks() {
    let database_path = crate::test_support::unique_temp_database_path("relationship-tasks");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected sqlite init");
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let fixture_ids = crate::relationships::seed_test_relationship_people(&connection)
        .expect("expected relationship test fixtures");
    assert_eq!(
        crate::relationships::seed_test_relationship_people(&connection).unwrap(),
        fixture_ids,
        "relationship test fixtures must be idempotent"
    );
    let person_id = fixture_ids[0].to_string();
    drop(connection);

    let created = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "10036".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-15".to_string(),
                duration_minutes: 40,
                is_project_closing_task: false,
                note: Some("Вечерний созвон".to_string()),
                relationship: Some(crate::tasks::types::RelationshipMetadataInput {
                    interaction_type_id: "phone-call".to_string(),
                    person_ids: vec![person_id.clone(), fixture_ids[1].to_string()],
                }),
                goal_ids: None,
            })
        })
    })
    .expect("expected structured relationship creation");
    assert_eq!(created.category_id, "10036");
    assert_eq!(
        created.relationship.as_ref().unwrap().interaction_type.id,
        "phone-call"
    );
    assert_eq!(created.relationship.as_ref().unwrap().participants.len(), 2);
    assert_eq!(
        created.relationship.as_ref().unwrap().participants[0].name,
        "Мама"
    );

    let cleared = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: created.id,
                category_id: "mind-reading".to_string(),
                project_id: None,
                task_date: "2026-03-16".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Clear,
                goal_ids: None,
            })
        })
    })
    .expect("expected structured relationship to clear");
    assert_eq!(cleared.category_id, "mind-reading");
    assert!(cleared.relationship.is_none());
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM task_relationship_participants",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_create_rejects_invalid_payloads_without_partial_rows() {
    let database_path =
        crate::test_support::unique_temp_database_path("relationship-create-errors");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    let project_id =
        insert_task_project_into_connection(&connection, "Нельзя привязать", None).unwrap();
    connection
        .execute(
            "UPDATE relationship_people SET is_archived = 1 WHERE id = ?1",
            [people[2]],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE interaction_types SET is_archived = 1 WHERE id = 'conversation'",
            [],
        )
        .unwrap();
    drop(connection);

    let invalid_payloads = [
        ("logic-math", "walk", vec![people[0].to_string()]),
        ("10036", "walk", vec![]),
        (
            "10036",
            "walk",
            vec![people[0].to_string(), people[0].to_string()],
        ),
        ("10036", "conversation", vec![people[0].to_string()]),
        ("10036", "walk", vec![people[2].to_string()]),
        ("10036", "missing", vec![people[0].to_string()]),
    ];
    for (category_id, interaction_type_id, person_ids) in invalid_payloads {
        let result = crate::storage::with_test_database_path(&database_path, || {
            crate::storage::with_test_category_tree_path(&category_file_path, || {
                create_task_record(super::CreateTaskInput {
                    category_id: category_id.to_string(),
                    project_id: None,
                    action_id: None,
                    task_date: "2026-03-15".to_string(),
                    duration_minutes: 20,
                    is_project_closing_task: false,
                    note: None,
                    relationship: Some(crate::tasks::types::RelationshipMetadataInput {
                        interaction_type_id: interaction_type_id.to_string(),
                        person_ids,
                    }),
                    goal_ids: None,
                })
            })
        });
        assert!(result.is_err(), "invalid relationship payload should fail");
    }
    for (project_id, is_project_closing_task) in
        [(Some(project_id.to_string()), false), (None, true)]
    {
        let result = crate::storage::with_test_database_path(&database_path, || {
            crate::storage::with_test_category_tree_path(&category_file_path, || {
                create_task_record(super::CreateTaskInput {
                    category_id: "10036".to_string(),
                    project_id,
                    action_id: None,
                    task_date: "2026-03-15".to_string(),
                    duration_minutes: 20,
                    is_project_closing_task,
                    note: None,
                    relationship: Some(crate::tasks::types::RelationshipMetadataInput {
                        interaction_type_id: "walk".to_string(),
                        person_ids: vec![people[0].to_string()],
                    }),
                    goal_ids: None,
                })
            })
        });
        assert!(
            result.is_err(),
            "structured relationship with project or closing flag must fail"
        );
    }
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM task_relationship_participants",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_update_handles_keep_set_clear_and_archived_references() {
    let database_path = crate::test_support::unique_temp_database_path("relationship-update");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    drop(connection);

    let ordinary = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "logic-math".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-15".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: None,
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .unwrap();
    let structured = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: ordinary.id.clone(),
                category_id: "logic-math".to_string(),
                project_id: None,
                task_date: "2026-03-15".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Set {
                    interaction_type_id: "walk".to_string(),
                    person_ids: vec![people[0].to_string(), people[1].to_string()],
                },
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(structured.category_id, "10036");
    assert_eq!(
        structured.relationship.as_ref().unwrap().participants.len(),
        2
    );

    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    connection
        .execute(
            "UPDATE relationship_people SET is_archived = 1 WHERE id = ?1",
            [people[0]],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE relationship_people SET is_archived = 1 WHERE id = ?1",
            [people[2]],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE interaction_types SET is_archived = 1 WHERE id = 'walk'",
            [],
        )
        .unwrap();
    drop(connection);
    let kept = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: structured.id.clone(),
                category_id: "10036".to_string(),
                project_id: None,
                task_date: "2026-03-16".to_string(),
                duration_minutes: 30,
                is_project_closing_task: false,
                note: Some("сохранить".to_string()),
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(kept.relationship.as_ref().unwrap().participants.len(), 2);
    let preserved = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: structured.id.clone(),
                category_id: "ignored".to_string(),
                project_id: None,
                task_date: "2026-03-17".to_string(),
                duration_minutes: 30,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Set {
                    interaction_type_id: "walk".to_string(),
                    person_ids: vec![people[0].to_string()],
                },
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(
        preserved.relationship.as_ref().unwrap().participants.len(),
        1
    );
    let rejected = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: structured.id.clone(),
                category_id: "ignored".to_string(),
                project_id: None,
                task_date: "2026-03-17".to_string(),
                duration_minutes: 30,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Set {
                    interaction_type_id: "walk".to_string(),
                    person_ids: vec![people[2].to_string()],
                },
                goal_ids: None,
            })
        })
    });
    assert!(rejected.is_err());
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let links_after_rejected_update = connection
        .query_row(
            "SELECT COUNT(*) FROM task_relationship_participants WHERE task_id = ?1",
            [structured.id.parse::<i64>().unwrap()],
            |row| row.get::<_, i64>(0),
        )
        .unwrap();
    assert_eq!(
        links_after_rejected_update, 1,
        "failed Set must leave existing links intact"
    );
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_keep_preserves_legacy_root_and_set_converts_legacy_child() {
    let database_path =
        crate::test_support::unique_temp_database_path("relationship-legacy-update");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('10036', 10, '2026-03-15')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 10, '2026-03-15')",
            [],
        )
        .unwrap();
    drop(connection);

    let kept = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: "1".to_string(),
                category_id: "10036".to_string(),
                project_id: None,
                task_date: "2026-03-16".to_string(),
                duration_minutes: 15,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert!(kept.relationship.is_none());
    assert_eq!(kept.category_id, "10036");
    let converted = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: "2".to_string(),
                category_id: "10037".to_string(),
                project_id: None,
                task_date: "2026-03-16".to_string(),
                duration_minutes: 15,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Set {
                    interaction_type_id: "phone-call".to_string(),
                    person_ids: vec![people[0].to_string()],
                },
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(converted.category_id, "10036");
    assert!(converted.relationship.is_some());
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn legacy_relationship_categories_are_read_only_for_new_assignments() {
    let database_path =
        crate::test_support::unique_temp_database_path("legacy-category-assignment");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let create_error = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "10037".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-15".to_string(),
                duration_minutes: 10,
                is_project_closing_task: false,
                note: None,
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .unwrap_err();
    assert!(create_error.contains("legacy relationship categories"));

    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 10, '2026-03-15')",
            [],
        )
        .unwrap();
    drop(connection);
    let kept = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: "1".to_string(),
                category_id: "10037".to_string(),
                project_id: None,
                task_date: "2026-03-16".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(kept.category_id, "10037");
    let reassignment = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: "1".to_string(),
                category_id: "10037".to_string(),
                project_id: None,
                task_date: "2026-03-16".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Clear,
                goal_ids: None,
            })
        })
    });
    assert!(reassignment.is_err());
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn archived_categories_reject_new_assignment_but_preserve_historical_tasks() {
    let database_path =
        crate::test_support::unique_temp_database_path("archived-category-assignment");
    let category_file_path = crate::test_support::unique_temp_json_path("archived-task-categories");
    fs::write(
        &category_file_path,
        r#"[
  { "id": "active", "label": "Active" },
  {
    "id": "archived-parent",
    "label": "Historical money",
    "isArchivedForNewTasks": true,
    "children": [{ "id": "archived-child", "label": "Historical detail" }]
  },
  { "id": "archived-leaf", "label": "Archived leaf", "isArchivedForNewTasks": true }
]"#,
    )
    .expect("expected archived category fixture");
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date, note) VALUES ('archived-child', 15, '2026-10-08', 'history')",
            [],
        )
        .expect("expected historical task seed");
    drop(connection);

    for category_id in ["archived-parent", "archived-child", "archived-leaf"] {
        let error = crate::storage::with_test_database_path(&database_path, || {
            crate::storage::with_test_category_tree_path(&category_file_path, || {
                create_task_record(super::CreateTaskInput {
                    category_id: category_id.to_string(),
                    project_id: None,
                    action_id: None,
                    task_date: "2026-10-08".to_string(),
                    duration_minutes: 10,
                    is_project_closing_task: false,
                    note: None,
                    relationship: None,
                    goal_ids: None,
                })
            })
        })
        .expect_err("new task assignment to archived category must fail");
        assert!(error.contains("archived task categories"));
    }

    let historical = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: "1".to_string(),
                category_id: "archived-child".to_string(),
                project_id: None,
                task_date: "2026-10-08".to_string(),
                duration_minutes: 20,
                is_project_closing_task: false,
                note: Some("edited historical record".to_string()),
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .expect("historical archived category may remain unchanged");
    assert_eq!(historical.category_id, "archived-child");
    assert_eq!(historical.note.as_deref(), Some("edited historical record"));

    let active = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "active".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-10-08".to_string(),
                duration_minutes: 10,
                is_project_closing_task: false,
                note: None,
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect("active category should accept a new task");
    let error = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: active.id,
                category_id: "archived-child".to_string(),
                project_id: None,
                task_date: "2026-10-08".to_string(),
                duration_minutes: 10,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Keep,
                goal_ids: None,
            })
        })
    })
    .expect_err("moving another task to archived category must fail");
    assert!(error.contains("archived task categories"));

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn surfaces_relationship_partial_state_as_an_integrity_error() {
    let database_path = crate::test_support::unique_temp_database_path("relationship-integrity");
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    connection.execute("INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 10, '2026-03-15', 'walk')", []).unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('10036', 10, '2026-03-15')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (2, ?1)",
            [people[1]],
        )
        .unwrap();
    drop(connection);
    let tasks = crate::storage::with_test_database_path(&database_path, load_task_records).unwrap();
    assert!(tasks[0].relationship_integrity_error.is_some());
    assert!(tasks[1].relationship_integrity_error.is_some());
    crate::test_support::cleanup_database_artifacts(&database_path);
}

#[test]
fn rejects_invalid_relationship_combinations_without_writing_task() {
    let database_path = crate::test_support::unique_temp_database_path("relationship-task-errors");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let error = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "10036".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-15".to_string(),
                duration_minutes: 40,
                is_project_closing_task: false,
                note: None,
                relationship: None,
                goal_ids: None,
            })
        })
    })
    .expect_err("root relationship category without metadata must fail");
    assert!(error.contains("require relationship data"));
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_lifecycle_persists_across_reopened_connections_without_multiplying_tasks() {
    let database_path = crate::test_support::unique_temp_database_path("relationship-lifecycle");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    drop(connection);

    let created = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            create_task_record(super::CreateTaskInput {
                category_id: "10036".to_string(),
                project_id: None,
                action_id: None,
                task_date: "2026-03-18".to_string(),
                duration_minutes: 120,
                is_project_closing_task: false,
                note: Some("Вечер".to_string()),
                relationship: Some(crate::tasks::types::RelationshipMetadataInput {
                    interaction_type_id: "walk".to_string(),
                    person_ids: vec![people[1].to_string(), people[2].to_string()],
                }),
                goal_ids: None,
            })
        })
    })
    .unwrap();

    let reloaded =
        crate::storage::with_test_database_path(&database_path, load_task_records).unwrap();
    assert_eq!(reloaded.len(), 1);
    assert_eq!(reloaded[0].time_length, 120);
    assert_eq!(
        reloaded[0]
            .relationship
            .as_ref()
            .unwrap()
            .participants
            .len(),
        2
    );

    let one_participant = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: created.id.clone(),
                category_id: "10036".to_string(),
                project_id: None,
                task_date: "2026-03-18".to_string(),
                duration_minutes: 120,
                is_project_closing_task: false,
                note: Some("Вечер".to_string()),
                relationship: super::RelationshipMetadataUpdate::Set {
                    interaction_type_id: "walk".to_string(),
                    person_ids: vec![people[2].to_string()],
                },
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(
        one_participant
            .relationship
            .as_ref()
            .unwrap()
            .participants
            .len(),
        1
    );
    assert_eq!(
        one_participant.relationship.as_ref().unwrap().participants[0].id,
        people[2].to_string()
    );

    let ordinary = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: created.id.clone(),
                category_id: "logic-math".to_string(),
                project_id: None,
                task_date: "2026-03-19".to_string(),
                duration_minutes: 30,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Clear,
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert!(ordinary.relationship.is_none());
    assert_eq!(ordinary.category_id, "logic-math");

    let reconverted = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            update_task_record(super::UpdateTaskInput {
                task_id: created.id.clone(),
                category_id: "logic-math".to_string(),
                project_id: None,
                task_date: "2026-03-20".to_string(),
                duration_minutes: 45,
                is_project_closing_task: false,
                note: None,
                relationship: super::RelationshipMetadataUpdate::Set {
                    interaction_type_id: "phone-call".to_string(),
                    person_ids: vec![people[0].to_string()],
                },
                goal_ids: None,
            })
        })
    })
    .unwrap();
    assert_eq!(reconverted.category_id, "10036");

    crate::storage::with_test_database_path(&database_path, || {
        delete_task_record(created.id.clone())
    })
    .unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM task_relationship_participants",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        0
    );
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM relationship_people", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        3
    );
    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}
