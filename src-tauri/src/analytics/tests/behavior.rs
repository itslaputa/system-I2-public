#![cfg(test)]

use super::{load_dashboard, AnalyticsDashboardInput};
use crate::projects::repository::insert_task_project_into_connection;
use std::fs;

#[test]
fn builds_dashboard_totals_tree_root_share_and_daily_series() {
    let database_path = crate::test_support::unique_temp_database_path("analytics");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");

    let project_id = insert_task_project_into_connection(&connection, "Учебный проект", None)
        .expect("expected project insert");

    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params!["logic-math", 45_i64, "2026-03-12", project_id, 0_i64, "Задача с кубиками"],
    ).expect("expected first task insert");
    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params!["logic-math", 30_i64, "2026-03-13", project_id, 1_i64, "Проверка решения"],
    ).expect("expected second task insert");
    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, NULL, 0, NULL)",
        rusqlite::params!["mind-reading", 20_i64, "2026-03-13"],
    ).expect("expected third task insert");
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-12".to_string(),
                end_date: "2026-03-14".to_string(),
            })
        })
    })
    .expect("expected analytics dashboard");

    assert_eq!(dashboard.total_minutes, 95);
    assert_eq!(
        dashboard.daily_chart_kind,
        super::AnalyticsDailyChartKind::Bar
    );
    assert_eq!(dashboard.daily_series.len(), 3);
    assert_eq!(dashboard.daily_series[0].total_minutes, 45);
    assert_eq!(dashboard.daily_series[1].total_minutes, 50);
    assert_eq!(dashboard.daily_series[2].total_minutes, 0);
    assert_eq!(dashboard.daily_series[2].task_count, 0);
    assert_eq!(dashboard.daily_series[0].category_breakdown.len(), 1);
    assert_eq!(dashboard.daily_series[0].project_breakdown.len(), 1);
    assert_eq!(
        dashboard.daily_series[0].project_breakdown[0].label,
        "Учебный проект"
    );
    assert_eq!(
        dashboard.daily_series[0].project_breakdown[0].total_minutes,
        45
    );
    assert_eq!(
        dashboard.daily_series[0].category_breakdown[0].label,
        "Логика"
    );
    assert_eq!(
        dashboard.daily_series[0].category_breakdown[0].total_minutes,
        45
    );
    assert_eq!(dashboard.daily_series[1].category_breakdown.len(), 2);
    assert_eq!(dashboard.daily_series[1].project_breakdown.len(), 2);
    assert_eq!(
        dashboard.daily_series[1].project_breakdown[0].label,
        "Учебный проект"
    );
    assert_eq!(
        dashboard.daily_series[1].project_breakdown[0].total_minutes,
        30
    );
    assert_eq!(
        dashboard.daily_series[1].project_breakdown[1].label,
        "Без проекта"
    );
    assert_eq!(
        dashboard.daily_series[1].project_breakdown[1].total_minutes,
        20
    );
    assert_eq!(
        dashboard.daily_series[1].category_breakdown[0].label,
        "Логика"
    );
    assert_eq!(
        dashboard.daily_series[1].category_breakdown[0].total_minutes,
        30
    );
    assert_eq!(
        dashboard.daily_series[1].category_breakdown[1].label,
        "Психика"
    );
    assert_eq!(
        dashboard.daily_series[1].category_breakdown[1].total_minutes,
        20
    );
    assert!(dashboard.daily_series[2].category_breakdown.is_empty());
    assert_eq!(dashboard.commented_tasks.len(), 2);
    assert_eq!(dashboard.commented_tasks[0].note, "Проверка решения");
    assert_eq!(dashboard.commented_tasks[0].category_id, "logic-math");
    assert_eq!(
        dashboard.commented_tasks[0].category_label,
        "Числовые головоломки"
    );
    assert_eq!(
        dashboard.commented_tasks[0].project_label.as_deref(),
        Some("Учебный проект")
    );
    assert_eq!(dashboard.commented_tasks[1].note, "Задача с кубиками");
    assert_eq!(dashboard.project_summaries.len(), 1);
    assert_eq!(dashboard.project_summaries[0].label, "Учебный проект");
    assert_eq!(dashboard.project_summaries[0].total_minutes, 75);
    assert_eq!(dashboard.project_summaries[0].task_count, 2);
    assert!(dashboard.project_summaries[0].is_done);
    assert!(dashboard.project_summaries[0].finished_in_period);
    assert_eq!(
        dashboard.project_summaries[0].category_breakdown[0].label,
        "Числовые головоломки"
    );

    assert_eq!(dashboard.root_share_items.len(), 2);
    assert_eq!(dashboard.root_share_items[0].label, "Логика");
    assert_eq!(dashboard.root_share_items[0].total_minutes, 75);
    assert_eq!(dashboard.root_share_items[1].label, "Психика");
    assert_eq!(dashboard.root_share_items[1].total_minutes, 20);

    assert_eq!(dashboard.category_summaries.len(), 2);
    let logic_root = &dashboard.category_summaries[0];
    assert_eq!(logic_root.label, "Логика");
    assert_eq!(logic_root.total_minutes, 75);
    assert_eq!(logic_root.task_count, 2);
    assert_eq!(logic_root.projects.len(), 1);
    assert_eq!(logic_root.projects[0].label, "Учебный проект");
    assert!(logic_root.projects[0].finished_in_period);
    assert_eq!(logic_root.children.len(), 1);
    assert_eq!(logic_root.children[0].label, "Числовые головоломки");
    assert_eq!(logic_root.children[0].projects.len(), 1);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_participants_do_not_multiply_analytics_time_or_task_counts() {
    let database_path = crate::test_support::unique_temp_database_path("analytics-relationships");
    let category_file_path = crate::test_support::unique_temp_json_path("relationship-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 120, '2026-03-18', 'walk')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (1, ?1), (1, ?2)",
            rusqlite::params![people[1], people[2]],
        )
        .unwrap();
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-18".to_string(),
                end_date: "2026-03-18".to_string(),
            })
        })
    })
    .unwrap();
    assert_eq!(dashboard.total_minutes, 120);
    assert_eq!(dashboard.daily_series[0].total_minutes, 120);
    assert_eq!(dashboard.daily_series[0].task_count, 1);
    assert_eq!(dashboard.category_summaries[0].total_minutes, 120);
    assert_eq!(dashboard.category_summaries[0].task_count, 1);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn dashboard_relationship_block_counts_time_once_and_ranks_engagement() {
    let database_path = crate::test_support::unique_temp_database_path("analytics-rel-block");
    let category_file_path = crate::test_support::unique_temp_json_path("rel-block-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 120, '2026-03-18', 'walk')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (1, ?1), (1, ?2)",
            rusqlite::params![people[1], people[2]],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 30, '2026-03-19')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('logic-math', 45, '2026-03-19')",
            [],
        )
        .unwrap();
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-18".to_string(),
                end_date: "2026-03-19".to_string(),
            })
        })
    })
    .unwrap();

    let relationship = &dashboard.relationship;
    assert_eq!(relationship.total_minutes, 150);
    assert_eq!(relationship.task_count, 2);
    assert_eq!(relationship.structured_count, 1);
    assert_eq!(relationship.legacy_count, 1);
    assert_eq!(relationship.interaction_breakdown.len(), 1);
    assert_eq!(
        relationship.interaction_breakdown[0].interaction_type_id,
        "walk"
    );
    assert_eq!(relationship.interaction_breakdown[0].label, "Прогулка");
    assert_eq!(relationship.interaction_breakdown[0].total_minutes, 120);
    assert_eq!(relationship.interaction_breakdown[0].task_count, 1);
    assert_eq!(relationship.people_engagement.len(), 2);
    assert!(
        relationship.people_engagement.iter().all(|e| e.sessions == 1),
        "two participants of one 120-minute task must each see one session, never duplicated minutes"
    );

    assert_eq!(dashboard.total_minutes, 195);
    let relationship_root = dashboard
        .root_share_items
        .iter()
        .find(|item| item.category_id == "10036")
        .expect("expected relationship root share");
    assert_eq!(relationship_root.total_minutes, 150);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn builds_global_project_summary_across_task_categories() {
    let database_path = crate::test_support::unique_temp_database_path("analytics-global-project");
    let category_file_path =
        crate::test_support::unique_temp_json_path("task-categories-global-project");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");

    let project_id = insert_task_project_into_connection(&connection, "System-I2", None)
        .expect("expected project insert");
    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, ?4, 0, NULL)",
        rusqlite::params!["logic-math", 60_i64, "2026-03-12", project_id],
    ).expect("expected logic task insert");
    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, ?4, 0, NULL)",
        rusqlite::params!["mind-reading", 30_i64, "2026-03-13", project_id],
    ).expect("expected mind task insert");
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-12".to_string(),
                end_date: "2026-03-13".to_string(),
            })
        })
    })
    .expect("expected analytics dashboard");

    assert_eq!(dashboard.project_summaries.len(), 1);
    assert_eq!(
        dashboard.project_summaries[0].project_id,
        project_id.to_string()
    );
    assert_eq!(dashboard.project_summaries[0].total_minutes, 90);
    assert_eq!(dashboard.project_summaries[0].category_breakdown.len(), 2);
    assert_eq!(
        dashboard.project_summaries[0].category_breakdown[0].label,
        "Числовые головоломки"
    );
    assert_eq!(
        dashboard.project_summaries[0].category_breakdown[0].total_minutes,
        60
    );
    assert_eq!(
        dashboard.project_summaries[0].category_breakdown[1].label,
        "Читал"
    );
    assert_eq!(
        dashboard.project_summaries[0].category_breakdown[1].total_minutes,
        30
    );

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn uses_line_chart_kind_for_ranges_above_one_month() {
    let database_path = crate::test_support::unique_temp_database_path("analytics");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-01-01".to_string(),
                end_date: "2026-02-10".to_string(),
            })
        })
    })
    .expect("expected analytics dashboard");

    assert_eq!(
        dashboard.daily_chart_kind,
        super::AnalyticsDailyChartKind::Line
    );
    assert_eq!(dashboard.daily_series.len(), 41);
    assert_eq!(dashboard.total_minutes, 0);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn rejects_reversed_ranges() {
    let error = load_dashboard(AnalyticsDashboardInput {
        start_date: "2026-03-14".to_string(),
        end_date: "2026-03-12".to_string(),
    })
    .expect_err("expected reversed range to fail");

    assert!(error.contains("start_date cannot be later than end_date"));
}

#[test]
fn keeps_root_categories_in_fixed_business_order() {
    let database_path = crate::test_support::unique_temp_database_path("analytics-order");
    let category_file_path = crate::test_support::unique_temp_json_path("task-categories-order");
    fs::write(
        &category_file_path,
        r#"[
  { "id": "system", "label": "Система" },
  { "id": "relationships", "label": "Отношения" },
  { "id": "money", "label": "Деньги" },
  { "id": "health", "label": "Здоровье." },
  { "id": "logic", "label": "Логика" },
  { "id": "routine", "label": "Рутина" },
  { "id": "mind", "label": "Психика" }
]
"#,
    )
    .expect("expected temp category file to be writable");
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");

    for (category_id, minutes) in [
        ("system", 10_i64),
        ("relationships", 20_i64),
        ("money", 30_i64),
        ("health", 40_i64),
        ("logic", 50_i64),
        ("routine", 60_i64),
        ("mind", 70_i64),
    ] {
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, NULL, 0, NULL)",
                rusqlite::params![category_id, minutes, "2026-03-13"],
            )
            .expect("expected task insert");
    }
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-13".to_string(),
                end_date: "2026-03-13".to_string(),
            })
        })
    })
    .expect("expected analytics dashboard");

    let labels = dashboard
        .category_summaries
        .iter()
        .map(|node| node.label.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        labels,
        vec![
            "Деньги",
            "Здоровье.",
            "Логика",
            "Психика",
            "Отношения",
            "Рутина",
            "Система",
        ]
    );

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn never_creates_a_synthetic_unknown_analytics_group() {
    let database_path =
        crate::test_support::unique_temp_database_path("analytics-unknown-category");
    let category_file_path =
        crate::test_support::unique_temp_json_path("task-categories-unknown-category");
    fs::write(
        &category_file_path,
        r#"[
  {
    "id": "health",
    "label": "Здоровье.",
    "children": [{ "id": "health-reading", "label": "Читал про здоровье" }]
  }
]
"#,
    )
    .expect("expected temp category file to be writable");
    crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
    let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
        .expect("expected temp sqlite connection");
    let project_id = insert_task_project_into_connection(&connection, "Health Project", None)
        .expect("expected project insert");
    connection
        .execute(
            "UPDATE projects SET note = ?2 WHERE id = ?1",
            rusqlite::params![project_id, "Пауза из-за смены фокуса"],
        )
        .expect("expected project note update");

    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, ?4, 0, NULL)",
        rusqlite::params!["health-reading", 40_i64, "2026-03-13", project_id],
    ).expect("expected known health task insert");
    connection.execute(
        "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note) VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        rusqlite::params!["deleted-category", 25_i64, "2026-03-13", project_id, "Старый классификатор"],
    ).expect("expected unknown category task insert");
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-13".to_string(),
                end_date: "2026-03-13".to_string(),
            })
        })
    })
    .expect("expected analytics dashboard");

    assert_eq!(dashboard.total_minutes, 65);
    assert_eq!(dashboard.root_share_items.len(), 1);
    assert_eq!(dashboard.root_share_items[0].label, "Здоровье");
    assert_eq!(dashboard.root_share_items[0].total_minutes, 40);

    let daily_labels = dashboard.daily_series[0]
        .category_breakdown
        .iter()
        .map(|item| item.label.as_str())
        .collect::<Vec<_>>();
    assert_eq!(daily_labels, vec!["Здоровье"]);

    assert_eq!(
        dashboard.project_summaries[0].category_breakdown[1].label,
        "deleted-category"
    );
    assert_eq!(
        dashboard.project_summaries[0].note.as_deref(),
        Some("Пауза из-за смены фокуса")
    );
    assert_eq!(
        dashboard.commented_tasks[0].category_label,
        "deleted-category"
    );
    assert_eq!(dashboard.commented_tasks[0].category_id, "deleted-category");

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_block_breakdowns_reconcile_with_totals_and_handle_legacy_participants() {
    let database_path = crate::test_support::unique_temp_database_path("analytics-rel-invariants");
    let category_file_path = crate::test_support::unique_temp_json_path("rel-invariant-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    let people = crate::relationships::seed_test_relationship_people(&connection).unwrap();

    let insert_task = |sql: &str| -> i64 {
        connection.execute(sql, []).unwrap();
        connection.last_insert_rowid()
    };
    // Structured: three different interaction types; the walk task is shared
    // by two people so per-person minutes must exceed per-task accounting.
    let walk_task = insert_task(
        "INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 60, '2026-03-18', 'walk')",
    );
    let call_task = insert_task(
        "INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 30, '2026-03-19', 'phone-call')",
    );
    let talk_task = insert_task(
        "INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 40, '2026-03-19', 'conversation')",
    );
    // Legacy rows without interaction metadata; the second one has a
    // participant, so a person can hold sessions with no interaction minutes.
    insert_task(
        "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 25, '2026-03-18')",
    );
    let legacy_with_person = insert_task(
        "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 35, '2026-03-18')",
    );
    insert_task(
        "INSERT INTO tasks (category_id, time_length, date) VALUES ('logic-math', 999, '2026-03-18')",
    );
    for (task_id, person_id) in [
        (walk_task, people[0]),
        (walk_task, people[1]),
        (call_task, people[0]),
        (talk_task, people[2]),
        (legacy_with_person, people[1]),
    ] {
        connection
            .execute(
                "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (?1, ?2)",
                rusqlite::params![task_id, person_id],
            )
            .unwrap();
    }
    drop(connection);

    let dashboard = crate::storage::with_test_database_path(&database_path, || {
        crate::storage::with_test_category_tree_path(&category_file_path, || {
            load_dashboard(AnalyticsDashboardInput {
                start_date: "2026-03-18".to_string(),
                end_date: "2026-03-19".to_string(),
            })
        })
    })
    .unwrap();

    let relationship = &dashboard.relationship;
    // Every relationship row counted once: 60 + 30 + 40 + 25 + 35.
    assert_eq!(relationship.total_minutes, 190);
    assert_eq!(relationship.task_count, 5);
    assert_eq!(relationship.structured_count, 3);
    assert_eq!(relationship.legacy_count, 2);

    // Invariant: interaction slices sum exactly to the structured minutes.
    let structured_minutes: i64 = relationship
        .interaction_breakdown
        .iter()
        .map(|slice| slice.total_minutes)
        .sum();
    assert_eq!(structured_minutes, 130);
    assert_eq!(relationship.interaction_breakdown.len(), 3);
    assert_eq!(
        relationship.interaction_breakdown[0].interaction_type_id,
        "walk"
    );
    assert_eq!(relationship.interaction_breakdown[0].total_minutes, 60);
    assert_eq!(
        relationship.interaction_breakdown[1].interaction_type_id,
        "conversation"
    );
    assert_eq!(relationship.interaction_breakdown[1].total_minutes, 40);
    assert_eq!(
        relationship.interaction_breakdown[2].interaction_type_id,
        "phone-call"
    );
    assert_eq!(relationship.interaction_breakdown[2].total_minutes, 30);

    assert_eq!(relationship.people_engagement.len(), 3);
    // Order: sessions desc, then name asc: Мама (2), Участник А (2), Участник Б (1).
    let mama = &relationship.people_engagement[0];
    assert_eq!(mama.name, "Мама");
    assert_eq!(mama.sessions, 2);
    assert_eq!(mama.total_minutes, 90);
    let mama_minutes: i64 = mama
        .interaction_breakdown
        .iter()
        .map(|slice| slice.total_minutes)
        .sum();
    assert_eq!(
        mama_minutes, mama.total_minutes,
        "per-person breakdown must sum to the per-person total"
    );

    let participant_a = &relationship.people_engagement[1];
    assert_eq!(participant_a.name, "Участник А");
    assert_eq!(
        participant_a.sessions, 2,
        "a participant of a legacy row still earns a session"
    );
    assert_eq!(
        participant_a.total_minutes, 60,
        "legacy participation carries no interaction minutes; only the structured shared task counts"
    );
    assert_eq!(participant_a.interaction_breakdown.len(), 1);
    assert_eq!(participant_a.interaction_breakdown[0].interaction_type_id, "walk");
    assert_eq!(participant_a.interaction_breakdown[0].total_minutes, 60);

    let participant_b = &relationship.people_engagement[2];
    assert_eq!(participant_b.name, "Участник Б");
    assert_eq!(participant_b.sessions, 1);
    assert_eq!(participant_b.total_minutes, 40);
    let participant_b_minutes: i64 = participant_b
        .interaction_breakdown
        .iter()
        .map(|slice| slice.total_minutes)
        .sum();
    assert_eq!(participant_b_minutes, participant_b.total_minutes);

    // Shared time never feeds the dashboard totals: 190 relationship minutes
    // plus the 999-minute ordinary task, counted once each.
    assert_eq!(dashboard.total_minutes, 1189);
    let relationship_root = dashboard
        .root_share_items
        .iter()
        .find(|item| item.category_id == "10036")
        .expect("expected relationship root share");
    assert_eq!(relationship_root.total_minutes, 190);
    let records = &relationship.records;
    assert_eq!(records.len(), 5);
    assert_eq!(records.iter().map(|r| r.minutes).sum::<i64>(), relationship_root.total_minutes);
    let shared = records.iter().find(|r| r.task_id == walk_task.to_string()).unwrap();
    assert_eq!(shared.minutes, 60);
    assert_eq!(shared.person_ids, vec![people[0].to_string(), people[1].to_string()]);
    assert!(records.iter().any(|r| r.person_ids == [people[2].to_string()] && r.minutes == 40));
    assert!(records.iter().any(|r| r.person_ids.is_empty() && r.minutes == 25));

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}

#[test]
fn relationship_block_handles_legacy_only_and_empty_periods() {
    let database_path =
        crate::test_support::unique_temp_database_path("analytics-rel-edge-periods");
    let category_file_path = crate::test_support::unique_temp_json_path("rel-edge-categories");
    crate::test_support::seed_minimal_category_file(&category_file_path);
    crate::storage::init_database_at_path(&database_path).unwrap();
    let connection =
        crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date) VALUES ('10037', 25, '2026-03-18')",
            [],
        )
        .unwrap();
    drop(connection);

    let load = |start_date: &str, end_date: &str| {
        crate::storage::with_test_database_path(&database_path, || {
            crate::storage::with_test_category_tree_path(&category_file_path, || {
                load_dashboard(AnalyticsDashboardInput {
                    start_date: start_date.to_string(),
                    end_date: end_date.to_string(),
                })
            })
        })
        .unwrap()
    };

    // Legacy-only period: no interaction slices and no engagement rows, but
    // legacy minutes and counts still surface.
    let legacy_only = load("2026-03-18", "2026-03-18");
    let relationship = &legacy_only.relationship;
    assert_eq!(relationship.total_minutes, 25);
    assert_eq!(relationship.task_count, 1);
    assert_eq!(relationship.structured_count, 0);
    assert_eq!(relationship.legacy_count, 1);
    assert!(
        relationship.interaction_breakdown.is_empty(),
        "a legacy-only period has no interaction slices"
    );
    assert!(
        relationship.people_engagement.is_empty(),
        "a legacy-only period has no participant links, so no engagement rows"
    );
    assert_eq!(legacy_only.total_minutes, 25);

    // Zero-length period with no tasks: all relationship numbers stay at
    // zero/empty instead of failing or leaking other periods.
    let empty = load("2026-03-20", "2026-03-20");
    assert_eq!(empty.relationship.total_minutes, 0);
    assert_eq!(empty.relationship.task_count, 0);
    assert_eq!(empty.relationship.structured_count, 0);
    assert_eq!(empty.relationship.legacy_count, 0);
    assert!(empty.relationship.interaction_breakdown.is_empty());
    assert!(empty.relationship.people_engagement.is_empty());
    assert_eq!(empty.total_minutes, 0);
    assert_eq!(empty.daily_series.len(), 1);
    assert_eq!(empty.daily_series[0].total_minutes, 0);

    crate::test_support::cleanup_database_artifacts(&database_path);
    crate::test_support::cleanup_file(&category_file_path);
}
