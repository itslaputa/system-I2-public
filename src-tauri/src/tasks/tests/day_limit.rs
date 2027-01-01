use super::{
    create_task_record, load_task_records, update_task_record, CreateTaskInput, UpdateTaskInput,
};
use crate::{storage, test_support};
use std::{path::Path, sync::Barrier, thread};

const DAY: &str = "2026-03-10";
const NEXT_DAY: &str = "2026-03-11";

fn create(date: &str, minutes: i64) -> CreateTaskInput {
    CreateTaskInput {
        category_id: "logic-math".into(),
        project_id: None,
        action_id: None,
        task_date: date.into(),
        duration_minutes: minutes,
        is_project_closing_task: false,
        note: None,
        relationship: None,
        goal_ids: None,
    }
}

fn update(id: &str, date: &str, minutes: i64) -> UpdateTaskInput {
    UpdateTaskInput {
        task_id: id.into(),
        category_id: "logic-math".into(),
        project_id: None,
        task_date: date.into(),
        duration_minutes: minutes,
        is_project_closing_task: false,
        note: Some("Исправление заметки".into()),
        relationship: Default::default(),
        goal_ids: None,
    }
}

fn in_fixture<T>(db: &Path, tree: &Path, run: impl FnOnce() -> T) -> T {
    storage::with_test_database_path(db, || storage::with_test_category_tree_path(tree, run))
}

#[test]
fn daily_limit_applies_to_new_entries_and_preserves_historical_corrections() {
    let db = test_support::unique_temp_database_path("day-limit");
    let tree = test_support::unique_temp_json_path("day-limit-tree");
    test_support::seed_minimal_category_file(&tree);
    storage::init_database_at_path(&db).unwrap();

    {
        let connection = storage::open_app_database_connection_for_tests(&db).unwrap();
        connection
            .execute_batch(
                "INSERT INTO tasks (id, category_id, time_length, date) VALUES
                (71, 'logic-math', 4500, '2026-03-09'),
                (72, 'logic-math', 165, '2026-03-09'),
                (73, 'logic-math', 0, '2026-03-09');",
            )
            .unwrap();
    }

    in_fixture(&db, &tree, || {
        create_task_record(create(DAY, 1410)).unwrap();
        assert!(create_task_record(create(DAY, 31))
            .unwrap_err()
            .contains("30 мин"));
        let last = create_task_record(create(DAY, 30)).unwrap();
        assert!(create_task_record(create(DAY, 1)).is_err());
        update_task_record(update(&last.id, DAY, 30)).unwrap();
        assert!(update_task_record(update(&last.id, DAY, 31)).is_err());

        assert!(create_task_record(create(NEXT_DAY, 0)).is_err());
        assert!(create_task_record(create(NEXT_DAY, -1)).is_err());
        assert!(create_task_record(create(NEXT_DAY, 1441)).is_err());
        create_task_record(create(NEXT_DAY, 1440)).unwrap();
        assert!(update_task_record(update(&last.id, NEXT_DAY, 30)).is_err());

        assert!(create_task_record(create("2099-01-01", 1))
            .unwrap_err()
            .contains("будущем"));
        assert!(create_task_record(create("2026-02-30", 1)).is_err());
        assert!(create_task_record(create("2026-03-09", 1)).is_err());
        assert_eq!(
            update_task_record(update("71", "2026-03-09", 4500))
                .unwrap()
                .time_length,
            4500
        );
        assert_eq!(
            update_task_record(update("73", "2026-03-09", 0))
                .unwrap()
                .time_length,
            0
        );
        assert!(update_task_record(update("71", "2026-03-09", 4501)).is_err());
        assert_eq!(
            update_task_record(update("71", "2026-03-09", 4400))
                .unwrap()
                .time_length,
            4400
        );
    });

    test_support::cleanup_database_artifacts(&db);
    test_support::cleanup_file(&tree);
}

#[test]
fn concurrent_creates_cannot_both_use_the_same_remaining_minutes() {
    let db = test_support::unique_temp_database_path("day-limit-concurrent");
    let tree = test_support::unique_temp_json_path("day-limit-concurrent-tree");
    test_support::seed_minimal_category_file(&tree);
    storage::init_database_at_path(&db).unwrap();
    in_fixture(&db, &tree, || create_task_record(create(DAY, 1380))).unwrap();

    let start = Barrier::new(2);
    let results = thread::scope(|scope| {
        let submit = || {
            in_fixture(&db, &tree, || {
                start.wait();
                create_task_record(create(DAY, 45))
            })
        };
        let first = scope.spawn(submit);
        let second = scope.spawn(submit);
        [first.join().unwrap(), second.join().unwrap()]
    });

    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(results
        .into_iter()
        .find_map(Result::err)
        .unwrap()
        .contains("15 мин"));
    let rows = in_fixture(&db, &tree, load_task_records).unwrap();
    assert_eq!(rows.iter().map(|row| row.time_length).sum::<i64>(), 1425);

    test_support::cleanup_database_artifacts(&db);
    test_support::cleanup_file(&tree);
}
