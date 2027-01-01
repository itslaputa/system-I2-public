use crate::analytics::dimensions::{build_time_breakdown, TimeBreakdownInput, TimeGroupBy};
use serde_json::json;

#[test]
fn ana_01_reconciles_groups_filtered_records_and_captured_context() {
    let path = crate::test_support::unique_temp_database_path("ana-01");
    crate::storage::init_database_at_path(&path).expect("initialize ANA-01 fixture");
    let connection =
        crate::storage::open_app_database_connection_for_tests(&path).expect("open ANA-01");
    let categories = serde_json::from_value::<Vec<_>>(json!([
        {"id": "money", "label": "Деньги", "children": [
            {"id": "previous", "label": "Историческая ветка", "isArchivedForNewTasks": true}
        ]},
        {"id": "logic", "label": "Логика"},
        {"id": "routine", "label": "Рутина"},
        {"id": "10036", "label": "Отношения"}
    ]))
    .unwrap();
    let types = serde_json::from_value::<Vec<_>>(json!([
        {"id": "video", "label": "Видео", "order": 0, "actions": [
            {"id": "voice", "label": "Озвучка", "isArchived": true}
        ]},
        {"id": "film", "label": "Фильм", "order": 1}
    ]))
    .unwrap();
    connection.execute_batch("
        INSERT INTO projects (id, name, project_category_id) VALUES (1, 'A', 'video'), (2, 'B', 'video');
        INSERT INTO project_allowed_categories VALUES (1, 'money'), (2, 'money'), (2, 'logic');
        INSERT INTO tasks (id, category_id, date, time_length, project_id) VALUES
            (1, 'money',    '2026-03-31', 45, 1),
            (2, 'routine',  '2026-03-31', 20, NULL),
            (3, 'logic',    '2026-04-01', 30, 2),
            (4, 'previous', '2026-04-01', 25, 2);
        INSERT INTO task_project_context VALUES
            (1, 'video', 'voice', 1),
            (3, 'video', 'voice', 1),
            (4, 'video', NULL, 0);
    ").unwrap();
    let report = |group_by,
                  category_id: Option<&str>,
                  project_id: Option<&str>,
                  type_id: Option<&str>,
                  action_id: Option<&str>| {
        build_time_breakdown(
            &connection,
            &categories,
            &types,
            &TimeBreakdownInput {
                from_date: "2026-03-31".into(),
                to_date: "2026-04-01".into(),
                group_by,
                category_id: category_id.map(str::to_owned),
                project_id: project_id.map(str::to_owned),
                project_type_id: type_id.map(str::to_owned),
                action_id: action_id.map(str::to_owned),
            },
        )
        .unwrap()
    };
    let projects = report(Some(TimeGroupBy::Project), None, None, None, None);
    assert_eq!(projects.totals.total_minutes, 120);
    assert_eq!(projects.totals.record_count, 4);
    assert_eq!(
        projects
            .totals
            .groups
            .iter()
            .map(|group| (
                group.key.as_deref(),
                group.total_minutes,
                group.record_count
            ))
            .collect::<Vec<_>>(),
        [(Some("2"), 55, 2), (Some("1"), 45, 1), (None, 20, 1)]
    );
    let types_report = report(Some(TimeGroupBy::ProjectType), None, None, None, None);
    assert_eq!(
        types_report
            .totals
            .groups
            .iter()
            .map(|group| (group.key.as_deref(), group.total_minutes))
            .collect::<Vec<_>>(),
        [(Some("video"), 100), (None, 20)]
    );
    let actions = report(Some(TimeGroupBy::Action), None, None, Some("video"), None);
    assert_eq!(
        actions
            .totals
            .groups
            .iter()
            .map(|group| (group.label.as_str(), group.total_minutes))
            .collect::<Vec<_>>(),
        [("Озвучка", 75), ("Без действия", 25)]
    );
    let matched = report(None, None, Some("2"), Some("video"), Some("voice"));
    assert_eq!(matched.totals.total_minutes, 30);
    assert_eq!(matched.totals.record_count, 1);
    assert!(matched.totals.groups.is_empty());
    assert_eq!(matched.records[0].task_id, "3");
    assert_eq!(matched.records[0].action_label.as_deref(), Some("Озвучка"));
    assert_eq!(matched.filter_options.projects.len(), 2);
    let by_day = report(Some(TimeGroupBy::Day), None, None, None, None);
    assert_eq!(
        by_day
            .totals
            .groups
            .iter()
            .map(|group| (group.label.as_str(), group.total_minutes))
            .collect::<Vec<_>>(),
        [("2026-03-31", 65), ("2026-04-01", 55)]
    );
    let money = report(Some(TimeGroupBy::Category), Some("money"), None, None, None);
    assert_eq!(money.totals.total_minutes, 70);
    assert_eq!(money.totals.groups.len(), 1);
    assert_eq!(money.totals.groups[0].key.as_deref(), Some("money"));
    assert_eq!(money.records[0].category_label, "Историческая ветка");
    assert_eq!(money.records[0].recorded_at_capture, Some(false));

    connection.execute_batch("
        UPDATE projects SET project_category_id = 'film' WHERE id = 2;
        INSERT INTO tasks (id, category_id, date, time_length, project_id) VALUES (5, 'logic', '2026-04-01', 15, 2);
        INSERT INTO task_project_context VALUES (5, 'film', NULL, 1);
    ").unwrap();
    let changed = report(Some(TimeGroupBy::ProjectType), None, Some("2"), None, None);
    assert_eq!(
        changed
            .totals
            .groups
            .iter()
            .map(|group| (group.key.as_deref(), group.total_minutes))
            .collect::<Vec<_>>(),
        [(Some("video"), 55), (Some("film"), 15)]
    );
    let contract = serde_json::to_value(changed).unwrap();
    assert_eq!(contract["totalMinutes"], 70);
    assert_eq!(contract["recordCount"], 3);
    assert_eq!(contract["records"][0]["recordedAtCapture"], true);
    assert_eq!(contract["records"][0]["projectTypeId"], "film");

    drop(connection);
    crate::test_support::cleanup_file(&path);
}

#[test]
fn keeps_empty_dates_distinct_from_zero_and_counts_participants_once() {
    let path = crate::test_support::unique_temp_database_path("analytics-daily-counts");
    crate::storage::init_database_at_path(&path).unwrap();
    let connection = crate::storage::open_app_database_connection_for_tests(&path).unwrap();
    connection
        .execute_batch(
            "
        INSERT INTO tasks (id, category_id, date, time_length, interaction_type_id) VALUES
            (1, 'legacy', '2026-11-05', 0, NULL),
            (2, 'legacy', '2026-11-07', 4500, NULL),
            (3, '10036', '2026-11-07', 165, 'walk');
        INSERT INTO relationship_people (id, name) VALUES (1, 'A'), (2, 'B');
        INSERT INTO task_relationship_participants VALUES (3, 1), (3, 2);
    ",
        )
        .unwrap();
    let input: TimeBreakdownInput = serde_json::from_value(json!({
        "fromDate":"2026-11-05", "toDate":"2026-11-07", "groupBy":"day"
    }))
    .unwrap();
    let report = build_time_breakdown(&connection, &[], &[], &input).unwrap();
    assert_eq!(report.totals.record_count, 3);
    assert_eq!(report.totals.total_minutes, 4665);
    assert_eq!(
        report
            .totals
            .groups
            .iter()
            .map(|group| (
                group.label.as_str(),
                group.total_minutes,
                group.record_count
            ))
            .collect::<Vec<_>>(),
        [
            ("2026-11-05", 0, 1),
            ("2026-11-06", 0, 0),
            ("2026-11-07", 4665, 2)
        ]
    );
    let empty = build_time_breakdown(
        &connection,
        &[],
        &[],
        &TimeBreakdownInput {
            from_date: "2026-12-01".into(),
            to_date: "2026-12-31".into(),
            ..input
        },
    )
    .unwrap();
    assert_eq!(empty.totals.record_count, 0);
    assert_eq!(empty.totals.groups.len(), 31);
    assert!(empty.records.is_empty());
    drop(connection);
    crate::test_support::cleanup_file(&path);
}
