use super::DevImportRuntime;
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Validates a planning transfer package without touching the database.
fn preview_inner(package: &Value) -> Result<Value, String> {
    let objects = package["objects"]
        .as_array()
        .ok_or("package.objects is required")?;
    let mut result = Vec::new();
    let mut has_errors = false;
    let mut keys = BTreeSet::new();
    for object in objects {
        let kind = object["kind"].as_str().unwrap_or("");
        let key = object["sourceKey"].as_str().unwrap_or("");
        let errors = object["errors"].as_array().cloned().unwrap_or_default();
        let warnings = object["warnings"].as_array().cloned().unwrap_or_default();
        if !errors.is_empty() {
            has_errors = true;
        }
        if !keys.insert(key.to_string()) {
            has_errors = true;
        }
        result.push(json!({
            "sourceKey": key,
            "kind": kind,
            "title": object["payload"]["title"],
            "errors": errors,
            "warnings": warnings,
            "computed": object["computed"],
        }));
    }
    Ok(json!({
        "ready": !has_errors,
        "objects": result,
        "excluded": package["excluded"],
    }))
}

pub fn apply_package(runtime: &DevImportRuntime, package: &Value, source_hash: &str) -> Result<Value, String> {
    let preview = preview_inner(package)?;
    if preview["ready"] != json!(true) {
        return Err("PACKAGE_INVALID: package has errors".into());
    }
    if let Some(expected) = package.get("sourceSha256").and_then(Value::as_str) {
        if expected != source_hash {
            return Err("SOURCE_CHANGED: package source hash does not match".into());
        }
    }
    let mut connection = runtime.connect()?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
    let objects = package["objects"].as_array().ok_or("objects required")?;
    let mut created = Vec::new();
    for object in objects {
        let key = object["sourceKey"].as_str().ok_or("sourceKey required")?;
        let content_sha = object["contentSha256"]
            .as_str()
            .ok_or("contentSha256 required")?;
        if content_sha.len() != 64 {
            return Err(format!("invalid contentSha256 for {key}"));
        }
        let existing: Option<(String, Option<i64>, Option<i64>)> = transaction
            .query_row(
                "SELECT content_sha256, goal_id, period_id FROM planning_sources WHERE source_key=?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("failed to read planning source: {error}"))?;
        if let Some((stored_sha, goal_id, period_id)) = existing {
            if stored_sha == content_sha {
                created.push(json!({
                    "sourceKey": key,
                    "status": "skipped_identical",
                    "goalId": goal_id.map(|id| id.to_string()),
                    "periodId": period_id.map(|id| id.to_string()),
                }));
                continue;
            }
            return Err(format!(
                "SOURCE_CONFLICT: source {key} changed since import; review manually"
            ));
        }
        let kind = object["kind"].as_str().unwrap_or("");
        let payload = object["payload"].clone();
        match kind {
            "goal" => {
                let input: crate::goals::GoalCreateInput =
                    serde_json::from_value(payload).map_err(|e| format!("INVALID_INPUT: {e}"))?;
                let detail = crate::goals::create_goal_in_transaction(
                    &transaction,
                    &input,
                    "import",
                )?;
                // Initial current value different from start: record as initial measurement on import date.
                let current = object["computed"]["current"].as_str().unwrap_or("");
                let start = object["computed"]["start"].as_str().unwrap_or("");
                let mut result_id = None;
                if !current.is_empty() && current != start {
                    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
                    let detail = crate::goals::add_result_in_transaction(
                        &transaction,
                        &crate::goals::ResultAddInput {
                            request_id: None,
                            goal_id: detail.card.id.clone(),
                            expected_revision: None,
                            operation: "set".into(),
                            value: current.to_string(),
                            fact_date: today,
                            project_id: None,
                            note: Some("Исходный замер при переносе; дата изменения в источнике неизвестна".into()),
                            author: Some("import".into()),
                        },
                        "import",
                    )?;
                    result_id = detail.results.last().map(|r| r.id.clone());
                }
                transaction
                    .execute(
                        "INSERT INTO planning_sources (source_key, content_sha256, goal_id, imported_at)
                         VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![
                            key,
                            content_sha,
                            detail.card.id.parse::<i64>().map_err(|e| e.to_string())?,
                            chrono::Utc::now().to_rfc3339()
                        ],
                    )
                    .map_err(|error| format!("failed to record planning source: {error}"))?;
                created.push(json!({
                    "sourceKey": key, "status": "created",
                    "goalId": detail.card.id, "initialResultId": result_id,
                }));
            }
            "period" => {
                let input: crate::planning::PeriodCreateInput =
                    serde_json::from_value(payload).map_err(|e| format!("INVALID_INPUT: {e}"))?;
                let detail = crate::planning::create_period_in_transaction(
                    &transaction,
                    &input,
                    "import",
                )?;
                transaction
                    .execute(
                        "INSERT INTO planning_sources (source_key, content_sha256, period_id, imported_at)
                         VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![
                            key,
                            content_sha,
                            detail.summary.id.parse::<i64>().map_err(|e| e.to_string())?,
                            chrono::Utc::now().to_rfc3339()
                        ],
                    )
                    .map_err(|error| format!("failed to record planning source: {error}"))?;
                created.push(json!({
                    "sourceKey": key, "status": "created",
                    "periodId": detail.summary.id,
                }));
            }
            other => return Err(format!("unknown object kind '{other}'")),
        }
    }
    transaction
        .commit()
        .map_err(|error| format!("failed to commit planning import: {error}"))?;
    Ok(json!({"applied": created}))
}


pub fn preview_package(package: &Value) -> Result<Value, String> {
    preview_inner(package)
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

    fn goal_package(content_sha: &str) -> Value {
        json!({
            "formatVersion": 1,
            "objects": [{
                "sourceKey": "sample:goal.md",
                "kind": "goal",
                "contentSha256": content_sha,
                "payload": {
                    "title": "Goal", "dueDate": "2027-02-01", "kind": "number",
                    "unit": "₽", "scale": 0, "startValue": "0", "targetValue": "100"
                },
                "computed": {"start": "0", "current": "0"},
                "errors": [], "warnings": []
            }]
        })
    }

    #[test]
    fn preview_does_not_write_and_apply_is_idempotent_and_detects_changed_source() {
        let (root, config) = setup_runtime("planning-package");
        with_runtime(&config, |runtime| {
            let package = goal_package(&"a".repeat(64));
            let preview = preview_package(&package).unwrap();
            assert_eq!(preview["ready"], true);
            let count: i64 = runtime
                .connect()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM goals", [], |row| row.get(0))
                .unwrap();
            assert_eq!(count, 0, "preview must not write");

            let applied = apply_package(runtime, &package, "").unwrap();
            assert_eq!(applied["applied"][0]["status"], "created");
            let repeated = apply_package(runtime, &package, "").unwrap();
            assert_eq!(repeated["applied"][0]["status"], "skipped_identical");

            let changed = goal_package(&"b".repeat(64));
            let err = apply_package(runtime, &changed, "").unwrap_err();
            assert!(err.contains("SOURCE_CONFLICT"), "{err}");
        });
        test_support::cleanup_dir(&root);
    }

    #[test]
    fn invalid_due_date_is_rejected_in_preview_and_not_created() {
        let (root, config) = setup_runtime("planning-package-invalid");
        with_runtime(&config, |runtime| {
            let mut package = goal_package(&"a".repeat(64));
            package["objects"][0]["payload"]["dueDate"] = json!("2027-02-30");
            package["objects"][0]["errors"] = json!(["goal due date is invalid"]);
            let preview = preview_package(&package).unwrap();
            assert_eq!(preview["ready"], false);
            let err = apply_package(runtime, &package, "").unwrap_err();
            assert!(err.contains("PACKAGE_INVALID"), "{err}");
            let count: i64 = runtime
                .connect()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM goals", [], |row| row.get(0))
                .unwrap();
            assert_eq!(count, 0);
        });
        test_support::cleanup_dir(&root);
    }

    #[test]
    fn failed_second_object_rolls_back_the_whole_package() {
        let (root, config) = setup_runtime("planning-package-rollback");
        with_runtime(&config, |runtime| {
            let package = json!({
                "formatVersion": 1,
                "objects": [
                    {
                        "sourceKey": "sample:goal.md", "kind": "goal", "contentSha256": "a".repeat(64),
                        "payload": {"title": "Goal", "dueDate": "2027-02-01", "kind": "number", "unit": "₽", "scale": 0, "startValue": "0", "targetValue": "100"},
                        "computed": {"start": "0", "current": "0"}, "errors": [], "warnings": []
                    },
                    {
                        "sourceKey": "sample:period.md", "kind": "period", "contentSha256": "b".repeat(64),
                        "payload": {"title": "Bad", "startDate": "2026-12-16", "endDate": "2026-12-10", "items": [], "targets": []},
                        "computed": {}, "errors": [], "warnings": []
                    }
                ]
            });
            let err = apply_package(runtime, &package, "").unwrap_err();
            assert!(!err.is_empty());
            let connection = runtime.connect().unwrap();
            let goals: i64 = connection.query_row("SELECT COUNT(*) FROM goals", [], |row| row.get(0)).unwrap();
            let periods: i64 = connection.query_row("SELECT COUNT(*) FROM planning_periods", [], |row| row.get(0)).unwrap();
            let sources: i64 = connection.query_row("SELECT COUNT(*) FROM planning_sources", [], |row| row.get(0)).unwrap();
            assert_eq!((goals, periods, sources), (0, 0, 0), "failed package must roll back fully");
        });
        test_support::cleanup_dir(&root);
    }

    #[test]
    fn duplicate_source_key_in_package_is_rejected_by_preview() {
        let package = json!({
            "formatVersion": 1,
            "objects": [
                {"sourceKey": "sample:dup.md", "kind": "goal", "contentSha256": "a".repeat(64), "payload": {}, "computed": {}, "errors": [], "warnings": []},
                {"sourceKey": "sample:dup.md", "kind": "goal", "contentSha256": "a".repeat(64), "payload": {}, "computed": {}, "errors": [], "warnings": []}
            ]
        });
        let preview = preview_package(&package).unwrap();
        assert_eq!(preview["ready"], false);
    }
}
