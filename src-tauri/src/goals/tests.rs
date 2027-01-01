#[cfg(test)]
mod tests {
    use crate::goals::*;
    use crate::planning::*;
    use crate::storage;
    use crate::test_support;
    use serde_json::json;

    fn setup() -> (
        std::path::PathBuf,
        std::path::PathBuf,
        std::path::PathBuf,
        std::path::PathBuf,
    ) {
        let db = test_support::unique_temp_database_path("goals-planning");
        let categories = test_support::unique_temp_json_path("goals-categories");
        let types = test_support::unique_temp_json_path("goals-types");
        test_support::seed_minimal_category_file(&categories);
        test_support::seed_minimal_project_category_file(&types);
        storage::init_database_at_path(&db).unwrap();
        let config = test_support::unique_temp_json_path("goals-config");
        std::fs::write(
            &config,
            json!({"schemaVersion":1,"bundleDir": db.parent().unwrap()}).to_string(),
        )
        .unwrap();
        (db, categories, types, config)
    }

    fn cleanup(
        db: &std::path::Path,
        categories: &std::path::Path,
        types: &std::path::Path,
        config: &std::path::Path,
    ) {
        test_support::cleanup_database_artifacts(db);
        test_support::cleanup_file(categories);
        test_support::cleanup_file(types);
        test_support::cleanup_file(config);
    }

    fn number_goal(title: &str, start: &str, target: &str) -> GoalDetail {
        create_goal(GoalCreateInput {
            title: title.into(),
            direction_id: None,
            motivation: None,
            notes: None,
            due_date: "2027-02-01".into(),
            kind: "number".into(),
            unit: Some("₽".into()),
            scale: Some(2),
            start_value: Some(start.into()),
            target_value: Some(target.into()),
            steps: None,
        })
        .unwrap()
    }

    fn add(
        goal_id: &str,
        request_id: &str,
        operation: &str,
        value: &str,
        date: &str,
    ) -> Result<GoalDetail, String> {
        add_result(ResultAddInput {
            request_id: Some(request_id.into()),
            goal_id: goal_id.into(),
            expected_revision: None,
            operation: operation.into(),
            value: value.into(),
            fact_date: date.into(),
            project_id: None,
            note: None,
            author: None,
        })
    }

    #[test]
    fn exact_preview_is_read_only_and_respects_chronology_and_revision() {
        let _date = test_date("2027-02-02");
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || storage::with_test_category_tree_path(&categories, || {
            let goal = number_goal("Example", "0", "100");
            assert_eq!(goal.card.status, "overdue");
            let id = goal.card.id;
            let load = || load_goal(GoalIdInput { goal_id: id.clone() }).unwrap();
            {
                let _due = test_date("2027-02-01");
                assert_eq!(load().card.status, "active");
            }
            assert_eq!(today_local(), "2027-02-02");
            let saved = add(&id, "start", "set", "80.00", "2026-03-10").unwrap();
            let input = |date: &str, value: &str| ResultAddInput {
                goal_id: id.clone(), expected_revision: Some(load().card.revision), request_id: None,
                operation: "add".into(), value: value.into(), fact_date: date.into(),
                project_id: None, note: None, author: None,
            };
            let earlier = input("2026-03-09", "5,00");
            let p = service::preview_result(earlier.clone()).unwrap();
            assert!(p.later_set);
            assert_eq!(p.next_value, "80.00");
            assert_eq!(json!(saved), json!(load()));
            assert_eq!(add_result(earlier.clone()).unwrap().card.current_value.unwrap(), p.next_value);
            assert!(service::preview_result(earlier).err().unwrap().contains("STALE_REVISION"));
            let later = input("2026-03-10", "0,10");
            let p = service::preview_result(later.clone()).unwrap();
            assert!(!p.later_set);
            assert_eq!(p.next_value, "80.10");
            assert_eq!(add_result(later).unwrap().card.current_value.unwrap(), p.next_value);
            void_result(ResultVoidInput {
                goal_id: id.clone(), result_id: saved.results[0].id.clone(), reason: "Correction".into(),
                replacement: None, request_id: None, author: None, expected_revision: None,
            }).unwrap();
            let correction = input("2026-03-09", "0.20");
            let p = service::preview_result(correction.clone()).unwrap();
            assert_eq!(p.next_value, "5.30");
            assert_eq!(add_result(correction).unwrap().card.current_value.unwrap(), p.next_value);
            let huge = input("2026-03-11", "92233720368547758.07");
            let before = json!(load());
            assert!(service::preview_result(huge.clone()).is_err());
            assert!(add_result(huge).is_err());
            assert_eq!(json!(load()), before);
        }));
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn goal_number_growth_decline_percentages_and_validation() {
        let _today = crate::goals::types::test_date("2026-12-20");
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let growth = number_goal("Earn", "0", "70000.00");
                assert_eq!(growth.card.status, "active");
                let detail =
                    add(&growth.card.id, "pay-1", "add", "35000.00", "2026-12-15").unwrap();
                assert_eq!(detail.card.current_value.as_deref(), Some("35000.00"));
                assert_eq!(detail.card.progress_percent, 50);

                // 999 of 1000 must not show 100%.
                let hundred = number_goal("Almost", "0", "1000.00");
                let detail =
                    add(&hundred.card.id, "almost-1", "add", "999.00", "2026-12-15").unwrap();
                assert_eq!(detail.card.progress_percent, 99);
                assert!(!detail.card.achieved);

                // Decline 85 -> 75; set 80 gives 50%.
                let decline = number_goal("Lose", "85.00", "75.00");
                let detail =
                    add(&decline.card.id, "decline-1", "set", "80.00", "2026-12-15").unwrap();
                assert_eq!(detail.card.progress_percent, 50);
                assert!(!detail.card.achieved);
                let detail =
                    add(&decline.card.id, "decline-2", "set", "75.00", "2026-12-15").unwrap();
                assert!(detail.card.achieved);
                assert_eq!(detail.card.progress_percent, 100);

                // T == S rejected.
                let err = create_goal(GoalCreateInput {
                    title: "Same".into(),
                    direction_id: None,
                    motivation: None,
                    notes: None,
                    due_date: "2027-02-01".into(),
                    kind: "number".into(),
                    unit: Some("x".into()),
                    scale: Some(0),
                    start_value: Some("5".into()),
                    target_value: Some("5".into()),
                    steps: None,
                })
                .unwrap_err();
                assert!(err.contains("differ"), "{err}");

                // Empty title rejected.
                assert!(create_goal(GoalCreateInput {
                    title: "  ".into(),
                    direction_id: None,
                    motivation: None,
                    notes: None,
                    due_date: "2027-02-01".into(),
                    kind: "steps".into(),
                    unit: None,
                    scale: None,
                    start_value: None,
                    target_value: None,
                    steps: None,
                })
                .is_err());

                // Leap date accepted; invalid date rejected.
                assert!(create_goal(GoalCreateInput {
                    title: "Leap".into(),
                    direction_id: None,
                    motivation: None,
                    notes: None,
                    due_date: "2028-02-29".into(),
                    kind: "steps".into(),
                    unit: None,
                    scale: None,
                    start_value: None,
                    target_value: None,
                    steps: None,
                })
                .is_ok());
                assert!(create_goal(GoalCreateInput {
                    title: "Bad".into(),
                    direction_id: None,
                    motivation: None,
                    notes: None,
                    due_date: "2027-02-30".into(),
                    kind: "steps".into(),
                    unit: None,
                    scale: None,
                    start_value: None,
                    target_value: None,
                    steps: None,
                })
                .is_err());

                // Future fact date rejected.
                let err = add(&growth.card.id, "future", "add", "1.00", "2999-01-01").unwrap_err();
                assert!(err.contains("future"), "{err}");
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn steps_goal_tracks_visible_share_and_manual_close_reopen() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let goal = create_goal(GoalCreateInput {
                    title: "Steps".into(),
                    direction_id: None,
                    motivation: None,
                    notes: None,
                    due_date: "2027-02-01".into(),
                    kind: "steps".into(),
                    unit: None,
                    scale: None,
                    start_value: None,
                    target_value: None,
                    steps: Some(vec![
                        StepDraft {
                            title: "one".into(),
                            done: true,
                        },
                        StepDraft {
                            title: "two".into(),
                            done: false,
                        },
                    ]),
                })
                .unwrap();
                assert_eq!(goal.card.progress_percent, 50);
                let detail = save_steps(StepsSaveInput {
                    goal_id: goal.card.id.clone(),
                    expected_revision: Some(1),
                    steps: vec![StepSaveItem {
                        id: None,
                        title: "three".into(),
                        done: true,
                        removed: false,
                    }],
                })
                .unwrap();
                assert_eq!(detail.card.steps_total, 1);
                assert_eq!(detail.card.progress_percent, 100);
                assert_eq!(detail.card.status, "achieved");
                let closed = set_goal_state(GoalStateInput {
                    goal_id: goal.card.id.clone(),
                    action: "close".into(),
                    expected_revision: None,
                })
                .unwrap();
                assert_eq!(closed.card.status, "closed");
                let reopened = set_goal_state(GoalStateInput {
                    goal_id: goal.card.id.clone(),
                    action: "reopen".into(),
                    expected_revision: None,
                })
                .unwrap();
                assert_eq!(reopened.card.status, "achieved");
                let archived = set_goal_state(GoalStateInput {
                    goal_id: goal.card.id.clone(),
                    action: "archive".into(),
                    expected_revision: None,
                })
                .unwrap();
                assert_eq!(archived.card.status, "archived");
                assert!(archived
                    .history
                    .iter()
                    .any(|item| item.event_kind == "archived"));
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn receipt_replay_returns_saved_result_and_rejects_changed_payload() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let goal = number_goal("Receipt", "0", "100.00");
                let first = add_result(ResultAddInput {
                    request_id: Some("pay-1".into()),
                    goal_id: goal.card.id.clone(),
                    expected_revision: Some(1),
                    operation: "add".into(),
                    value: "35.00".into(),
                    fact_date: "2026-12-15".into(),
                    project_id: None,
                    note: None,
                    author: None,
                })
                .unwrap();
                assert_eq!(first.card.current_value.as_deref(), Some("35.00"));
                let second = add_result(ResultAddInput {
                    request_id: Some("pay-1".into()),
                    goal_id: goal.card.id.clone(),
                    expected_revision: Some(1),
                    operation: "add".into(),
                    value: "35.00".into(),
                    fact_date: "2026-12-15".into(),
                    project_id: None,
                    note: None,
                    author: None,
                })
                .unwrap();
                assert_eq!(second.card.current_value.as_deref(), Some("35.00"));
                assert_eq!(second.results.len(), 1);
                let err = add_result(ResultAddInput {
                    request_id: Some("pay-1".into()),
                    goal_id: goal.card.id.clone(),
                    expected_revision: None,
                    operation: "add".into(),
                    value: "40.00".into(),
                    fact_date: "2026-12-15".into(),
                    project_id: None,
                    note: None,
                    author: None,
                })
                .unwrap_err();
                assert!(err.contains("REQUEST_ID_REUSED"), "{err}");
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn plan_progress_math_matches_spec_example() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                // 4 days 2026-04-01..04-04 (Wed..Sat), weights [2,0,1,2], T=600.
                // F after 2 days = 180 (90 on 04-01, 90 on 04-02 despite zero weight).
                for (date, minutes) in [("2026-04-01", 90), ("2026-04-02", 90)] {
                    crate::tasks::create_task_record(crate::tasks::CreateTaskInput {
                        category_id: "logic".into(),
                        project_id: None,
                        action_id: None,
                        task_date: date.into(),
                        duration_minutes: minutes,
                        is_project_closing_task: false,
                        note: None,
                        relationship: None,
                        goal_ids: None,
                    })
                    .unwrap();
                }
                let period = create_period(PeriodCreateInput {
                    title: "Math".into(),
                    start_date: "2026-04-01".into(),
                    end_date: "2026-04-04".into(),
                    focus: None,
                    notes: None,
                    available_minutes: None,
                    reserved_minutes: None,
                    items: vec![],
                    targets: vec![TargetInput {
                        id: None,
                        title: "Logic".into(),
                        mode: "minimum".into(),
                        target_minutes: 600,
                        category_id: Some("logic".into()),
                        notes: None,
                        unresolved_rule: None,
                        members: vec![],
                        exclusions: vec![],
                        weights: vec![
                            WeightInput {
                                kind: "date".into(),
                                day_key: "2026-04-01".into(),
                                weight: 2,
                            },
                            WeightInput {
                                kind: "date".into(),
                                day_key: "2026-04-02".into(),
                                weight: 0,
                            },
                            WeightInput {
                                kind: "date".into(),
                                day_key: "2026-04-03".into(),
                                weight: 1,
                            },
                            WeightInput {
                                kind: "date".into(),
                                day_key: "2026-04-04".into(),
                                weight: 2,
                            },
                        ],
                    }],
                })
                .unwrap();
                let connection = storage::open_app_database_connection_for_tests(&db).unwrap();
                let doc = crate::planning::progress::compute_progress_document(
                    &connection,
                    period.summary.id.parse().unwrap(),
                    Some("2026-04-02"),
                    false,
                    "2026-04-05",
                )
                .unwrap();
                let row = &doc["rows"][0];
                assert_eq!(row["factMinutes"], 180);
                assert_eq!(row["expectedMinutes"], 240);
                assert_eq!(row["deviationMinutes"], -60);
                assert_eq!(row["forecastMinutes"], 450);
                assert_eq!(row["remainingMinutes"], 420);
                assert_eq!(row["averageRequiredPerDay"], 210);
                assert_eq!(row["nextDayRequiredMinutes"], 140);
                assert_eq!(row["weightTotal"], 5);
                assert_eq!(row["weightElapsed"], 2);
                assert_eq!(row["weightFuture"], 3);
                assert_eq!(doc["sliceFactMinutes"], 180);
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn period_budget_and_47_days_boundary_and_goal_independence() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let period = create_period(PeriodCreateInput {
                    title: "47 days".into(),
                    start_date: "2026-12-16".into(),
                    end_date: "2027-01-31".into(),
                    focus: None,
                    notes: None,
                    available_minutes: Some(1113 * 60),
                    reserved_minutes: Some(376 * 60),
                    items: vec![],
                    targets: vec![
                        TargetInput {
                            id: None,
                            title: "Деньги".into(),
                            mode: "reference".into(),
                            target_minutes: 200 * 60,
                            category_id: Some("logic".into()),
                            notes: None,
                            unresolved_rule: None,
                            members: vec![],
                            exclusions: vec![],
                            weights: vec![],
                        },
                        TargetInput {
                            id: None,
                            title: "Логика".into(),
                            mode: "minimum".into(),
                            target_minutes: 25 * 60,
                            category_id: Some("mind".into()),
                            notes: None,
                            unresolved_rule: None,
                            members: vec![],
                            exclusions: vec![],
                            weights: vec![],
                        },
                        TargetInput {
                            id: None,
                            title: "Полезная работа".into(),
                            mode: "reference".into(),
                            target_minutes: 225 * 60,
                            category_id: None,
                            notes: None,
                            unresolved_rule: None,
                            members: vec!["0".into(), "1".into()],
                            exclusions: vec![],
                            weights: vec![],
                        },
                    ],
                })
                .unwrap();
                assert_eq!(period.summary.calendar_days, 47);
                assert_eq!(period.summary.end_date, "2027-01-31");
                assert_eq!(period.summary.end_date_exclusive, "2027-02-01");
                let connection = storage::open_app_database_connection_for_tests(&db).unwrap();
                let doc = crate::planning::progress::compute_progress_document(
                    &connection,
                    period.summary.id.parse().unwrap(),
                    None,
                    false,
                    "2026-12-16",
                )
                .unwrap();
                // base minimums+references: 200h + 25h = 225h (group is excluded from budget)
                assert_eq!(doc["budget"]["committedMinutes"], 225 * 60);
                assert_eq!(doc["budget"]["freeMinutes"], (1113 - 376 - 225) * 60);
                assert_eq!(doc["budget"]["deficitMinutes"], 0);
                // group present with members, and base rows only in budget
                assert_eq!(doc["rows"].as_array().unwrap().len(), 3);
                assert_eq!(doc["rows"][2]["isGroup"], true);
                // partial first day warning
                assert!(doc["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|w| w["code"] == "PARTIAL_FIRST_DAY"));
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn project_and_task_goal_links_and_no_double_count() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let minutes_goal = create_goal(GoalCreateInput {
                    title: "Time goal".into(),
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
                let project =
                    crate::projects::add_task_project(crate::projects::CreateTaskProjectInput {
                        label: "Proj".into(),
                        project_category_id: None,
                        allowed_category_ids: Some(vec!["logic".into()]),
                        goal_ids: Some(vec![minutes_goal.card.id.clone()]),
                    })
                    .unwrap();
                assert_eq!(project.goal_ids, vec![minutes_goal.card.id.clone()]);
                let task = crate::tasks::create_task_record(crate::tasks::CreateTaskInput {
                    category_id: "logic".into(),
                    project_id: Some(project.id.clone()),
                    action_id: None,
                    task_date: "2026-12-15".into(),
                    duration_minutes: 120,
                    is_project_closing_task: false,
                    note: None,
                    relationship: None,
                    goal_ids: Some(vec![minutes_goal.card.id.clone()]),
                })
                .unwrap();
                assert_eq!(task.goal_ids, vec![minutes_goal.card.id.clone()]);
                let goal = load_goal(GoalIdInput {
                    goal_id: minutes_goal.card.id.clone(),
                })
                .unwrap();
                assert_eq!(goal.card.linked_minutes, 120);
                assert_eq!(goal.card.progress_percent, 20);
                // deleting the task removes effort, keeps the goal
                crate::tasks::delete_task_record(task.id.clone()).unwrap();
                let goal = load_goal(GoalIdInput {
                    goal_id: minutes_goal.card.id.clone(),
                })
                .unwrap();
                assert_eq!(goal.card.linked_minutes, 0);
            });
        });
        cleanup(&db, &categories, &types, &config);
    }
}

#[cfg(test)]
mod acceptance_tests {
    use crate::goals::*;
    use crate::planning::*;
    use crate::storage;
    use crate::test_support;
    use serde_json::json;

    fn setup() -> (
        std::path::PathBuf,
        std::path::PathBuf,
        std::path::PathBuf,
        std::path::PathBuf,
    ) {
        let db = test_support::unique_temp_database_path("acceptance");
        let categories = test_support::unique_temp_json_path("acceptance-cats");
        let types = test_support::unique_temp_json_path("acceptance-types");
        test_support::seed_minimal_category_file(&categories);
        test_support::seed_minimal_project_category_file(&types);
        storage::init_database_at_path(&db).unwrap();
        let config = test_support::unique_temp_json_path("acceptance-config");
        std::fs::write(
            &config,
            json!({"schemaVersion":1,"bundleDir": db.parent().unwrap()}).to_string(),
        )
        .unwrap();
        (db, categories, types, config)
    }

    fn cleanup(
        db: &std::path::Path,
        categories: &std::path::Path,
        types: &std::path::Path,
        config: &std::path::Path,
    ) {
        test_support::cleanup_database_artifacts(db);
        test_support::cleanup_file(categories);
        test_support::cleanup_file(types);
        test_support::cleanup_file(config);
    }

    fn period_for(start: &str, end: &str, targets: Vec<TargetInput>) -> PlanningPeriodDetail {
        create_period(PeriodCreateInput {
            title: "Test".into(),
            start_date: start.into(),
            end_date: end.into(),
            focus: None,
            notes: None,
            available_minutes: None,
            reserved_minutes: None,
            items: vec![],
            targets,
        })
        .unwrap()
    }

    fn task(category: &str, date: &str, minutes: i64, project: Option<&str>, goals: Option<Vec<String>>) {
        crate::tasks::create_task_record(crate::tasks::CreateTaskInput {
            category_id: category.into(),
            project_id: project.map(str::to_string),
            action_id: None,
            task_date: date.into(),
            duration_minutes: minutes,
            is_project_closing_task: false,
            note: None,
            relationship: None,
            goal_ids: goals,
        })
        .unwrap();
    }

    fn progress_doc(db: &std::path::Path, period_id: &str, through: &str, include_today: bool, today: &str) -> serde_json::Value {
        let connection = storage::open_app_database_connection_for_tests(db).unwrap();
        crate::planning::progress::compute_progress_document(
            &connection,
            period_id.parse().unwrap(),
            Some(through),
            include_today,
            today,
        )
        .unwrap()
    }

    #[test]
    fn math_exclusions_archived_categories_missing_refs_and_equal_durations() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let project = crate::projects::add_task_project(crate::projects::CreateTaskProjectInput {
                    label: "P".into(),
                    project_category_id: None,
                    allowed_category_ids: Some(vec!["logic".into()]),
                    goal_ids: None,
                })
                .unwrap();
                task("logic-math", "2026-04-01", 60, None, None);
                task("logic-math", "2026-04-01", 60, Some(&project.id), None);
                task("logic", "2026-04-02", 30, Some(&project.id), None);
                task("mind-reading", "2026-04-02", 30, None, None);
                // Archived category keeps counting history: mark logic-math archived in the
                // category file directly (test override tree) after its tasks exist.
                {
                    let mut raw: serde_json::Value = serde_json::from_str(
                        &std::fs::read_to_string(&categories).unwrap(),
                    )
                    .unwrap();
                    for node in raw.as_array_mut().unwrap() {
                        if node["id"] == "logic" {
                            node["children"][0]["isArchivedForNewTasks"] = serde_json::json!(true);
                        }
                    }
                    std::fs::write(&categories, raw.to_string()).unwrap();
                }
                let tree = crate::categories::load_task_category_tree().unwrap();
                assert!(crate::categories::is_category_archived_for_new_tasks(&tree, "logic-math"));
                // same task linked to two goals must not double count minutes in one goal's fact
                let g1 = create_goal(GoalCreateInput {
                    title: "G1".into(), direction_id: None, motivation: None, notes: None,
                    due_date: "2027-01-01".into(), kind: "minutes".into(), unit: None,
                    scale: None, start_value: None, target_value: Some("600".into()), steps: None,
                }).unwrap();
                let g2 = create_goal(GoalCreateInput {
                    title: "G2".into(), direction_id: None, motivation: None, notes: None,
                    due_date: "2027-01-01".into(), kind: "minutes".into(), unit: None,
                    scale: None, start_value: None, target_value: Some("600".into()), steps: None,
                }).unwrap();
                task("logic", "2026-04-03", 45, None, Some(vec![g1.card.id.clone(), g2.card.id.clone()]));

                let period = period_for("2026-04-01", "2026-04-03", vec![
                    TargetInput {
                        id: None, title: "Logic no P".into(), mode: "minimum".into(), target_minutes: 600,
                        category_id: Some("logic".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![ExclusionInput { kind: "project".into(), reference_id: project.id.clone() }],
                        weights: vec![],
                    },
                    TargetInput {
                        id: None, title: "Mind".into(), mode: "reference".into(), target_minutes: 300,
                        category_id: Some("mind".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![],
                        weights: vec![],
                    },
                    TargetInput {
                        id: None, title: "Missing ref".into(), mode: "reference".into(), target_minutes: 60,
                        category_id: Some("10026".into()), notes: None, unresolved_rule: Some("текстовое условие".into()),
                        members: vec![], exclusions: vec![
                            ExclusionInput { kind: "project".into(), reference_id: "9999".into() },
                            ExclusionInput { kind: "category".into(), reference_id: "ghost".into() },
                        ],
                        weights: vec![],
                    },
                ]);
                let doc = progress_doc(&db, &period.summary.id, "2026-04-03", false, "2026-04-05");
                let rows = doc["rows"].as_array().unwrap();
                // Logic minus project P: 60 (logic-math no project) + 30 (logic no project? logic task has P) + 45 (logic no project) = 105
                assert_eq!(rows[0]["factMinutes"], 105);
                // Mind: 30
                assert_eq!(rows[1]["factMinutes"], 30);
                // Missing ref: no tasks, incomplete warning, unresolved rule preserved
                assert_eq!(rows[2]["factMinutes"], 0);
                assert_eq!(rows[2]["incomplete"], true);
                assert!(rows[2]["warnings"].as_array().unwrap().iter().any(|w| w["code"] == "UNRESOLVED_RULE"));
                assert!(rows[2]["warnings"].as_array().unwrap().iter().any(|w| w["code"] == "INCOMPLETE_FILTER"));
                // group union: both base rows -> unique task ids: 60 + 30 + 45 = 135 (not 105+75=180)
                let group = period_for("2026-04-01", "2026-04-03", vec![
                    TargetInput {
                        id: None, title: "A".into(), mode: "minimum".into(), target_minutes: 60,
                        category_id: Some("logic".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![], weights: vec![],
                    },
                    TargetInput {
                        id: None, title: "B".into(), mode: "minimum".into(), target_minutes: 60,
                        category_id: Some("mind".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![], weights: vec![],
                    },
                    TargetInput {
                        id: None, title: "A+B".into(), mode: "reference".into(), target_minutes: 120,
                        category_id: None, notes: None, unresolved_rule: None,
                        members: vec!["0".into(), "1".into()], exclusions: vec![], weights: vec![],
                    },
                ]);
                let doc = progress_doc(&db, &group.summary.id, "2026-04-03", false, "2026-04-05");
                let rows = doc["rows"].as_array().unwrap();
                assert_eq!(rows[2]["factMinutes"], 225, "group union counts unique task ids once");
                // goal linked minutes counts the 45-min task once despite two goal links
                let g1_detail = load_goal(GoalIdInput { goal_id: g1.card.id.clone() }).unwrap();
                assert_eq!(g1_detail.card.linked_minutes, 45);
                assert_eq!(g2_detail_minutes(&g2.card.id), 45);
                // no NaN/Infinity anywhere in JSON
                let text = doc.to_string();
                assert!(!text.contains("NaN") && !text.contains("Infinity"));
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    fn g2_detail_minutes(goal_id: &str) -> i64 {
        load_goal(GoalIdInput { goal_id: goal_id.into() }).unwrap().card.linked_minutes
    }

    #[test]
    fn math_max_exceeded_min_ahead_zero_weights_before_start_and_finished() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                task("logic", "2026-04-01", 100, None, None);
                task("mind", "2026-04-02", 100, None, None);
                let period = period_for("2026-04-01", "2026-04-04", vec![
                    TargetInput {
                        id: None, title: "Limit".into(), mode: "maximum".into(), target_minutes: 60,
                        category_id: Some("logic".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![], weights: vec![],
                    },
                    TargetInput {
                        id: None, title: "Min".into(), mode: "minimum".into(), target_minutes: 50,
                        category_id: Some("mind".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![], weights: vec![],
                    },
                    TargetInput {
                        id: None, title: "Zero weights".into(), mode: "reference".into(), target_minutes: 60,
                        category_id: Some("10026".into()), notes: None, unresolved_rule: None,
                        members: vec![], exclusions: vec![],
                        weights: vec![
                            WeightInput { kind: "weekday".into(), day_key: "1".into(), weight: 0 },
                            WeightInput { kind: "weekday".into(), day_key: "2".into(), weight: 0 },
                            WeightInput { kind: "weekday".into(), day_key: "3".into(), weight: 0 },
                            WeightInput { kind: "weekday".into(), day_key: "4".into(), weight: 0 },
                            WeightInput { kind: "weekday".into(), day_key: "5".into(), weight: 0 },
                            WeightInput { kind: "weekday".into(), day_key: "6".into(), weight: 0 },
                            WeightInput { kind: "weekday".into(), day_key: "7".into(), weight: 0 },
                        ],
                    },
                ]);
                let doc = progress_doc(&db, &period.summary.id, "2026-04-04", false, "2026-04-05");
                let rows = doc["rows"].as_array().unwrap();
                assert_eq!(rows[0]["status"], "exceeded");
                assert_eq!(rows[0]["statusText"], "превышено");
                assert_eq!(rows[0]["unusedLimitMinutes"], 0);
                assert_eq!(rows[0]["factMinutes"], 100);
                assert_eq!(rows[1]["status"], "achieved");
                assert_eq!(rows[1]["forecastAvailable"], false);
                assert_eq!(rows[1]["forecastReason"], "period_finished");
                assert_eq!(rows[2]["forecastAvailable"], false);
                assert_eq!(rows[2]["forecastReason"], "no_schedule");
                // before start: no slice (default throughDate = yesterday)
                let connection = storage::open_app_database_connection_for_tests(&db).unwrap();
                let doc_before = crate::planning::progress::compute_progress_document(
                    &connection,
                    period.summary.id.parse().unwrap(),
                    None,
                    false,
                    "2026-03-30",
                )
                .unwrap();
                assert_eq!(doc_before["throughDate"], serde_json::Value::Null);
                assert!(doc_before["rows"].as_array().unwrap().iter().all(|r| r["factMinutes"] == 0));
                assert!(doc_before["rows"].as_array().unwrap().iter().all(|r| r["forecastAvailable"] == false));
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn report_lifecycle_stale_revision_unfinished_finalize_once_and_versions() {
        let _today = crate::goals::types::test_date("2026-12-20");
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                task("logic", "2026-04-10", 60, None, None);
                let period = period_for("2026-04-01", "2026-04-30", vec![TargetInput {
                    id: None, title: "Logic".into(), mode: "minimum".into(), target_minutes: 600,
                    category_id: Some("logic".into()), notes: None, unresolved_rule: None,
                    members: vec![], exclusions: vec![], weights: vec![],
                }]);
                // unfinished period: finalize rejected (period ends in the future)
                let future = period_for("2027-01-01", "2027-01-31", vec![]);
                let last_day = crate::goals::types::test_date("2027-01-31");
                let future_report = load_report(ReportInput { period_id: future.summary.id.clone(), version: None }).unwrap();
                assert!(future_report.preview_token.is_some());
                let err = finalize_report(ReportFinalizeInput {
                    period_id: future.summary.id.clone(),
                    expected_revision: Some(future.summary.revision),
                    preview_token: future_report.preview_token.clone().unwrap(),
                    author: None,
                }).unwrap_err();
                assert!(err.contains("cannot be finalized before"), "{err}");
                drop(last_day);
                {
                    let _next = crate::goals::types::test_date("2027-02-01");
                    let next_report = load_report(ReportInput { period_id: future.summary.id.clone(), version: None }).unwrap();
                    finalize_report(ReportFinalizeInput {
                        period_id: future.summary.id.clone(),
                        expected_revision: Some(future.summary.revision),
                        preview_token: next_report.preview_token.unwrap(),
                        author: None,
                    }).unwrap();
                }
                let report = load_report(ReportInput { period_id: period.summary.id.clone(), version: None }).unwrap();
                assert!(report.preview_token.is_some());
                // stale revision rejected on update
                let err = update_period(PeriodUpdateInput {
                    period_id: period.summary.id.clone(),
                    expected_revision: Some(999),
                    title: Some("X".into()), start_date: None, end_date: None,
                    focus: None, notes: None, available_minutes: None, reserved_minutes: None,
                    items: None, targets: None, author: None,
                }).unwrap_err();
                assert!(err.contains("STALE_REVISION"), "{err}");
                // draft save and comment
                let draft = save_report_draft(ReportDraftSaveInput {
                    period_id: period.summary.id.clone(), expected_revision: None,
                    successes: Some("Done".into()), obstacles: None, next_steps: None, author: None,
                }).unwrap();
                assert_eq!(draft.successes.as_deref(), Some("Done"));
                add_comment(CommentAddInput {
                    goal_id: None, period_id: Some(period.summary.id.clone()),
                    section: "report".into(), body: "Отчётный комментарий".into(), author: None,
                }).unwrap();
                // finalize after end date
                let connection = storage::open_app_database_connection_for_tests(&db).unwrap();

                let report = load_report(ReportInput { period_id: period.summary.id.clone(), version: None }).unwrap();
                let frozen = finalize_report(ReportFinalizeInput {
                    period_id: period.summary.id.clone(),
                    expected_revision: Some(period.summary.revision),
                    preview_token: report.preview_token.clone().unwrap(),
                    author: None,
                }).unwrap();
                assert_eq!(frozen.version, Some(1));
                assert_eq!(frozen.is_frozen, true);
                // repeat finalize rejected as already finalized / preview stale
                let again = finalize_report(ReportFinalizeInput {
                    period_id: period.summary.id.clone(),
                    expected_revision: None,
                    preview_token: report.preview_token.clone().unwrap(),
                    author: None,
                });
                assert!(again.is_err());
                // late record changes live calc, not v1
                task("logic", "2026-04-11", 30, None, None);
                let live = load_report(ReportInput { period_id: period.summary.id.clone(), version: None }).unwrap();
                assert_eq!(live.snapshot["progress"]["sliceFactMinutes"], 90);
                let v1 = load_report(ReportInput { period_id: period.summary.id.clone(), version: Some(1) }).unwrap();
                assert_eq!(v1.snapshot["progress"]["sliceFactMinutes"], 60);
                // period locked: update rejected
                let err = update_period(PeriodUpdateInput {
                    period_id: period.summary.id.clone(), expected_revision: None,
                    title: Some("Rename".into()), start_date: None, end_date: None,
                    focus: None, notes: None, available_minutes: None, reserved_minutes: None,
                    items: None, targets: None, author: None,
                }).unwrap_err();
                assert!(err.contains("REPORT_LOCKED"), "{err}");
                // reopen for clarification and finalize v2
                let reopened = reopen_report(ReportReopenInput {
                    period_id: period.summary.id.clone(), expected_revision: None,
                }).unwrap();
                assert_eq!(reopened.summary.locked, false);
                let report2 = load_report(ReportInput { period_id: period.summary.id.clone(), version: None }).unwrap();
                let frozen2 = finalize_report(ReportFinalizeInput {
                    period_id: period.summary.id.clone(),
                    expected_revision: None,
                    preview_token: report2.preview_token.clone().unwrap(),
                    author: None,
                }).unwrap();
                assert_eq!(frozen2.version, Some(2));
                let versions = list_report_versions(PeriodIdInput { period_id: period.summary.id.clone() }).unwrap();
                assert_eq!(versions.len(), 2);
                // v1 still readable unchanged
                let v1_again = load_report(ReportInput { period_id: period.summary.id.clone(), version: Some(1) }).unwrap();
                assert_eq!(v1_again.snapshot["progress"]["sliceFactMinutes"], 60);
                drop(connection);
            });
        });
        cleanup(&db, &categories, &types, &config);
    }

    #[test]
    fn concurrent_comment_adds_and_stale_goal_revision() {
        let (db, categories, types, config) = setup();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let goal = create_goal(GoalCreateInput {
                    title: "G".into(), direction_id: None, motivation: None, notes: None,
                    due_date: "2027-01-01".into(), kind: "number".into(), unit: Some("x".into()),
                    scale: Some(0), start_value: Some("0".into()), target_value: Some("10".into()), steps: None,
                }).unwrap();
                // stale expectedRevision rejected
                let err = add_result(ResultAddInput {
                    request_id: None, goal_id: goal.card.id.clone(), expected_revision: Some(99),
                    operation: "add".into(), value: "1".into(), fact_date: "2026-12-15".into(),
                    project_id: None, note: None, author: None,
                }).unwrap_err();
                assert!(err.contains("STALE_REVISION"), "{err}");
                // concurrent comments from two connections both persist
                let c1 = storage::open_app_database_connection_for_tests(&db).unwrap();
                let c2 = storage::open_app_database_connection_for_tests(&db).unwrap();
                for (conn, body) in [(&c1, "first"), (&c2, "second")] {
                    conn.execute(
                        "INSERT INTO planning_comments (goal_id, section, author, body, created_at) VALUES (?1, 'goal', 'user', ?2, '2026-12-20T10:00:00Z')",
                        rusqlite::params![goal.card.id.parse::<i64>().unwrap(), body],
                    ).unwrap();
                }
                let comments = load_comments(CommentListInput { goal_id: Some(goal.card.id.clone()), period_id: None, section: None, limit: None, cursor: None }).unwrap();
                assert_eq!(comments.len(), 2);
                // comment author is server-assigned
                let agent_comment = add_comment(CommentAddInput {
                    goal_id: Some(goal.card.id.clone()), period_id: None, section: "goal".into(),
                    body: "agent note".into(), author: Some("agent".into()),
                }).unwrap();
                assert_eq!(agent_comment.author, "agent");
            });
        });
        cleanup(&db, &categories, &types, &config);
    }
}

#[cfg(test)]
mod import_goal_tests {
    use crate::goals::*;
    use crate::import::*;
    use crate::storage;
    use crate::test_support;
    use serde_json::json;

    #[test]
    fn import_goal_ids_are_saved_and_link_existing_does_not_relink() {
        let db = test_support::unique_temp_database_path("import-goal-links");
        let categories = test_support::unique_temp_json_path("import-goal-cats");
        let types = test_support::unique_temp_json_path("import-goal-types");
        test_support::seed_minimal_category_file(&categories);
        test_support::seed_minimal_project_category_file(&types);
        storage::init_database_at_path(&db).unwrap();
        storage::with_test_database_path(&db, || {
            storage::with_test_category_tree_path(&categories, || {
                let goal = create_goal(GoalCreateInput {
                    title: "G".into(), direction_id: None, motivation: None, notes: None,
                    due_date: "2027-01-01".into(), kind: "minutes".into(), unit: None,
                    scale: None, start_value: None, target_value: Some("600".into()), steps: None,
                }).unwrap();
                let mut connection = storage::open_app_database_connection_for_tests(&db).unwrap();
                let batch_json = json!({
                    "apiVersion": 1, "batchId": "b9213b41-39ba-4cb4-9d63-64c09a7652ec",
                    "entries": [{
                        "clientRowId": "a", "taskDate": "2026-03-12", "durationMinutes": 45,
                        "categoryId": "logic", "goalIds": [goal.card.id.clone()],
                        "sourceRefs": [{"provider":"notes","scope":"daily","eventId":"1"}]
                    }]
                });
                let batch = parse_batch(&serde_json::to_vec(&batch_json).unwrap()).unwrap();
                let plan = prepare_plan(&mut connection, &batch, &categories, &types).unwrap();
                assert!(plan.ready_to_commit);
                let receipt = commit_batch(&mut connection, &batch, plan.plan_token.as_deref().unwrap(), &categories, &types).unwrap();
                let task_id = receipt.rows[0].task_id.clone();
                let linked = load_task_goal_ids(&connection, task_id.parse().unwrap()).unwrap();
                assert_eq!(linked, vec![goal.card.id.clone()]);
                // second batch with linkExisting and a different goal set: no relink, flagged
                let goal2 = create_goal(GoalCreateInput {
                    title: "G2".into(), direction_id: None, motivation: None, notes: None,
                    due_date: "2027-01-01".into(), kind: "minutes".into(), unit: None,
                    scale: None, start_value: None, target_value: Some("600".into()), steps: None,
                }).unwrap();
                let batch2_json = json!({
                    "apiVersion": 1, "batchId": "c9213b41-39ba-4cb4-9d63-64c09a7652ed",
                    "entries": [{
                        "clientRowId": "a", "taskDate": "2026-03-12", "durationMinutes": 45,
                        "categoryId": "logic", "goalIds": [goal2.card.id.clone()],
                        "duplicateResolution": {"decision":"linkExisting","taskId": task_id},
                        "sourceRefs": [{"provider":"notes","scope":"daily","eventId":"2"}]
                    }]
                });
                let batch2 = parse_batch(&serde_json::to_vec(&batch2_json).unwrap()).unwrap();
                let plan2 = prepare_plan(&mut connection, &batch2, &categories, &types).unwrap();
                assert_eq!(plan2.assessment.rows[0].status, "linkExisting");
                assert!(plan2.assessment.rows[0].issues.iter().any(|issue| issue.code == "GOAL_LINKS_DIFFER"));
                let _ = commit_batch(&mut connection, &batch2, plan2.plan_token.as_deref().unwrap(), &categories, &types).unwrap();
                let linked_after = load_task_goal_ids(&connection, task_id.parse().unwrap()).unwrap();
                assert_eq!(linked_after, vec![goal.card.id.clone()], "linkExisting must not relink");
                // old JSON without goalIds still parses
                let old_batch = parse_batch(&serde_json::to_vec(&json!({
                    "apiVersion": 1, "batchId": "d9213b41-39ba-4cb4-9d63-64c09a7652ed",
                    "entries": [{"clientRowId": "b", "taskDate": "2026-03-13", "durationMinutes": 15,
                        "categoryId": "logic", "sourceRefs": [{"provider":"notes","scope":"daily","eventId":"3"}]}]
                })).unwrap()).unwrap();
                assert!(old_batch.entries[0].goal_ids.is_none());
            });
        });
        test_support::cleanup_database_artifacts(&db);
        test_support::cleanup_file(&categories);
        test_support::cleanup_file(&types);
    }
}
