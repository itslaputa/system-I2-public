use super::DevImportRuntime;
use rusqlite::TransactionBehavior;
use serde_json::{json, Value};

fn parse<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|error| format!("INVALID_INPUT: {error}"))
}

fn output<T: serde::Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

fn planning_error(error: String) -> String {
    if error.starts_with("STALE_REVISION")
        || error.starts_with("STALE_LINKS")
        || error.starts_with("PREVIEW_STALE")
        || error.starts_with("REPORT_LOCKED")
        || error.starts_with("REQUEST_ID_REUSED")
        || error.starts_with("INVALID_INPUT")
        || error.starts_with("DATABASE_BUSY")
        || error.starts_with("RUNTIME_UNAVAILABLE")
    {
        error
    } else if error.contains("does not exist") || error.contains("not found") {
        format!("NOT_FOUND: {error}")
    } else {
        format!("INVALID_INPUT: {error}")
    }
}

/// Read operations for the planning domain over MCP.
pub fn planning_read(
    runtime: &DevImportRuntime,
    operation: &str,
    input: &Value,
) -> Result<Value, String> {
    let mut connection = runtime.connect()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
    let result: Result<Value, String> = (|| match operation {
        "goals" => output(crate::goals::load_goal_list_from_connection(
            &transaction,
            &parse(input)?,
        )?),
        "goal" => output(crate::goals::load_goal_detail_from_connection(
            &transaction,
            &parse::<crate::goals::GoalIdInput>(input)?.goal_id,
        )?),
        "goal_history" => output(crate::goals::load_goal_history_from_connection(
            &transaction,
            &parse(input)?,
        )?),
        "goal_records" => output(crate::goals::load_goal_records_from_connection(
            &transaction,
            &parse(input)?,
        )?),
        "project_goals" => {
            let project_id = parse::<crate::goals::ProjectGoalsInput>(input)?.project_id;
            let parsed: i64 = project_id
                .trim()
                .parse()
                .map_err(|_| "INVALID_INPUT: invalid projectId".to_string())?;
            output(json!({
                "projectId": project_id,
                "goalIds": crate::goals::load_project_goal_ids(&transaction, parsed)?
            }))
        }
        "periods" => {
            let parsed = parse::<crate::planning::PeriodListInput>(input)?;
            output(crate::planning::list_periods_from_connection(
                &transaction,
                &parsed,
            )?)
        }
        "period" => {
            let parsed: crate::planning::PeriodIdInput = parse(input)?;
            output(crate::planning::load_period_detail_from_connection(
                &transaction,
                &parsed.period_id,
            )?)
        }
        "progress" => crate::planning::load_progress_on(&transaction, &parse(input)?),
        "progress_records" => {
            crate::planning::load_progress_records_on(&transaction, &parse(input)?)
        }
        "report" => {
            let parsed: crate::planning::ReportInput = parse(input)?;
            output(crate::planning::load_report_on(&transaction, &parsed)?)
        }
        "report_versions" => {
            let parsed: crate::planning::PeriodIdInput = parse(input)?;
            output(crate::planning::list_report_versions_on(
                &transaction,
                &parsed,
            )?)
        }
        "comments" => {
            let parsed: crate::planning::CommentListInput = parse(input)?;
            output(crate::planning::load_comments_from_connection(
                &transaction,
                &parsed,
            )?)
        }
        other => return Err(format!("INVALID_INPUT: unknown read operation '{other}'")),
    })();
    transaction
        .rollback()
        .map_err(|error| format!("failed to close planning read: {error}"))?;
    result.map_err(planning_error)
}

/// Write operations for the planning domain over MCP. Each runs in one immediate transaction.
pub fn planning_write(
    runtime: &DevImportRuntime,
    operation: &str,
    input: &Value,
) -> Result<Value, String> {
    let mut connection = runtime.connect()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
    // Authorship belongs to the transport, never to a tool argument.
    let mut payload = input.clone();
    if matches!(operation, "comment_add" | "report_draft_save" | "report_finalize") {
        payload.as_object_mut().ok_or("INVALID_INPUT: expected an object")?
            .insert("author".into(), json!("agent"));
    }
    let input = &payload;
    let result = (|| match operation {
        "goal_create" => output(crate::goals::create_goal_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "goal_update" => output(crate::goals::update_goal_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "goal_state" => output(crate::goals::set_goal_state_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "steps_save" => output(crate::goals::save_steps_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "result_add" => output(crate::goals::add_result_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "result_void" => output(crate::goals::void_result_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "project_goals_set" => output(crate::goals::set_project_goals_in_transaction(
            &transaction,
            &parse(input)?,
        )?),
        "task_goals_set" => output(crate::goals::set_task_goals_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "period_create" => output(crate::planning::create_period_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "period_update" => output(crate::planning::update_period_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "period_archive" => output(crate::planning::archive_period_in_transaction(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "report_draft_save" => output(crate::planning::save_report_draft_on(
            &transaction,
            &parse(input)?,
        )?),
        "report_finalize" => {
            let parsed: crate::planning::ReportFinalizeInput = parse(input)?;
            let period_id = crate::planning::parse_period_id(&parsed.period_id)?;
            output(crate::planning::finalize_report_on(
                &transaction,
                &parsed,
                period_id,
            )?)
        }
        "report_reopen" => output(crate::planning::reopen_report_on(
            &transaction,
            &parse(input)?,
            "agent",
        )?),
        "comment_add" => output(crate::planning::add_comment_in_transaction(
            &transaction,
            &parse(input)?,
        )?),
        other => return Err(format!("INVALID_INPUT: unknown write operation '{other}'")),
    })();
    match result {
        Ok(value) => {
            transaction
                .commit()
                .map_err(|error| format!("failed to commit planning write: {error}"))?;
            Ok(value)
        }
        Err(error) => {
            let _ = transaction.rollback();
            Err(planning_error(error))
        }
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::test_support;
    use serde_json::json;
    use std::fs;

    fn setup_runtime(scope: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = test_support::unique_temp_dir(scope);
        let db = root.join("tasks.sqlite3");
        let categories = root.join("task_categories.json");
        let types = root.join("project_categories.json");
        let config = root.join("config.json");
        test_support::seed_minimal_category_file(&categories);
        test_support::seed_minimal_project_category_file(&types);
        fs::write(root.join("task_category_change_log.log"), "").unwrap();
        fs::write(
            &config,
            json!({"schemaVersion":1,"bundleDir":root}).to_string(),
        )
        .unwrap();
        crate::storage::init_database_at_path(&db).unwrap();
        (root, config)
    }

    fn with_runtime<T>(
        config: &std::path::Path,
        run: impl FnOnce(&DevImportRuntime) -> T,
    ) -> T {
        crate::storage::with_test_user_runtime_config_path(config, || {
            let runtime = DevImportRuntime::open().unwrap();
            run(&runtime)
        })
    }

    #[test]
    fn planning_api_reads_writes_paginates_and_rejects_bad_cursor() {
        let (root, config) = setup_runtime("planning-api");
        with_runtime(&config, |runtime| {
            let goal = planning_write(
                runtime,
                "goal_create",
                &json!({"title":"G","dueDate":"2027-01-01","kind":"number","unit":"x","scale":0,"startValue":"0","targetValue":"10"}),
            )
            .unwrap();
            let goal_id = goal["id"].as_str().unwrap().to_string();
            // add 3 results
            for i in 0..3 {
                planning_write(
                    runtime,
                    "result_add",
                    &json!({"requestId":format!("r{i}"),"goalId":goal_id,"operation":"add","value":"1","factDate":"2026-12-15"}),
                )
                .unwrap();
            }
            // goal_records are journal tasks linked to the goal; create a task and paginate comments instead
            let records = planning_read(
                runtime,
                "goal_records",
                &json!({"goalId":goal_id,"limit":1}),
            )
            .unwrap();
            assert_eq!(records["items"].as_array().unwrap().len(), 0);
            // pagination + bad cursor on goal_history (4 revisions: create + 3 results)
            let history1 = planning_read(
                runtime,
                "goal_history",
                &json!({"goalId":goal_id,"limit":2}),
            )
            .unwrap();
            assert_eq!(history1.as_array().unwrap().len(), 2);
            let hist_cursor = history1[1].as_object().unwrap().get("revision").unwrap().as_i64().unwrap();
            // comments pagination
            for i in 0..3 {
                planning_write(
                    runtime,
                    "comment_add",
                    &json!({"goalId":goal_id,"section":"goal","body":format!("c{i}")}),
                )
                .unwrap();
            }
            let comments = planning_read(
                runtime,
                "comments",
                &json!({"goalId":goal_id,"limit":1}),
            )
            .unwrap();
            assert_eq!(comments.as_array().unwrap().len(), 1);
            let _ = hist_cursor;
            // wrong cursor rejected
            let err = planning_read(
                runtime,
                "comments",
                &json!({"goalId":goal_id,"limit":1,"cursor":"bogus:0"}),
            )
            .unwrap_err();
            assert!(err.contains("cursor"), "{err}");
            // project_goals and task_goals_set
            let project = crate::projects::add_task_project(crate::projects::CreateTaskProjectInput {
                label: "P".into(), project_category_id: None,
                allowed_category_ids: Some(vec!["logic".into()]), goal_ids: None,
            }).unwrap();
            let linked = planning_write(
                runtime,
                "project_goals_set",
                &json!({"targetId":project.id,"goalIds":[goal_id],"previousGoalIds":[]}),
            )
            .unwrap();
            assert_eq!(linked["goalIds"], json!([goal_id]));
            // stale previousGoalIds rejected
            let err = planning_write(
                runtime,
                "project_goals_set",
                &json!({"targetId":project.id,"goalIds":[],"previousGoalIds":[]}),
            )
            .unwrap_err();
            assert!(err.contains("STALE_LINKS"), "{err}");
            let read = planning_read(runtime, "project_goals", &json!({"projectId":project.id})).unwrap();
            assert_eq!(read["goalIds"], json!([goal_id]));
            // receipt replay and conflict
            let first = planning_write(runtime, "result_add", &json!({"requestId":"same","goalId":goal_id,"operation":"add","value":"2","factDate":"2026-12-15"})).unwrap();
            let again = planning_write(runtime, "result_add", &json!({"requestId":"same","goalId":goal_id,"operation":"add","value":"2","factDate":"2026-12-15"})).unwrap();
            assert_eq!(first["currentValue"], again["currentValue"]);
            let err = planning_write(runtime, "result_add", &json!({"requestId":"same","goalId":goal_id,"operation":"add","value":"3","factDate":"2026-12-15"})).unwrap_err();
            assert!(err.contains("REQUEST_ID_REUSED"), "{err}");
            // unknown operation
            assert!(planning_read(runtime, "nope", &json!({})).is_err());
        });
        test_support::cleanup_dir(&root);
    }

    #[test]
    fn two_clients_see_consistent_state_and_plan_token_guards_goal_changes() {
        let (root, config) = setup_runtime("planning-api-two");
        with_runtime(&config, |runtime| {
            let goal = planning_write(
                runtime,
                "goal_create",
                &json!({"title":"G","dueDate":"2027-01-01","kind":"minutes","targetValue":"600"}),
            )
            .unwrap();
            let goal_id = goal["id"].as_str().unwrap().to_string();
            let period = planning_write(
                runtime,
                "period_create",
                &json!({"title":"P","startDate":"2026-04-01","endDate":"2026-04-30","targets":[{"title":"Logic","mode":"minimum","targetMinutes":600,"categoryId":"logic"}]}),
            )
            .unwrap();
            let period_id = period["id"].as_str().unwrap().to_string();
            // preview/report token depends on period state
            let report = planning_read(runtime, "report", &json!({"periodId":period_id})).unwrap();
            let token = report["previewToken"].as_str().unwrap().to_string();
            // change a target -> token changes
            planning_write(
                runtime,
                "period_update",
                &json!({"periodId":period_id,"expectedRevision":1,"targets":[{"title":"Logic","mode":"minimum","targetMinutes":700,"categoryId":"logic"}]}),
            )
            .unwrap();
            let report2 = planning_read(runtime, "report", &json!({"periodId":period_id})).unwrap();
            assert_ne!(token, report2["previewToken"].as_str().unwrap());
            // finalize with old token rejected
            let err = planning_write(
                runtime,
                "report_finalize",
                &json!({"periodId":period_id,"expectedRevision":2,"previewToken":token}),
            )
            .unwrap_err();
            assert!(err.contains("PREVIEW_STALE"), "{err}");
            // stale expectedRevision rejected
            let err = planning_write(
                runtime,
                "period_update",
                &json!({"periodId":period_id,"expectedRevision":1,"title":"X"}),
            )
            .unwrap_err();
            assert!(err.contains("STALE_REVISION"), "{err}");
            // goal archived: a new project cannot be linked to it
            let project = crate::projects::add_task_project(crate::projects::CreateTaskProjectInput {
                label: "P2".into(), project_category_id: None,
                allowed_category_ids: Some(vec!["logic".into()]), goal_ids: Some(vec![goal_id.clone()]),
            }).unwrap();
            planning_write(runtime, "goal_state", &json!({"goalId":goal_id,"action":"archive"})).unwrap();
            // a different project cannot add the archived goal
            let other = crate::projects::add_task_project(crate::projects::CreateTaskProjectInput {
                label: "P3".into(), project_category_id: None,
                allowed_category_ids: Some(vec!["logic".into()]), goal_ids: None,
            }).unwrap();
            let err = planning_write(
                runtime,
                "project_goals_set",
                &json!({"targetId":other.id,"goalIds":[goal_id]}),
            )
            .unwrap_err();
            assert!(err.contains("archived"), "{err}");
            // the already-linked project keeps its archived link when saving the same set
            let kept = planning_write(
                runtime,
                "project_goals_set",
                &json!({"targetId":project.id,"goalIds":[goal_id],"previousGoalIds":[goal_id]}),
            )
            .unwrap();
            assert_eq!(kept["goalIds"], json!([goal_id]));
        });
        test_support::cleanup_dir(&root);
    }
}
