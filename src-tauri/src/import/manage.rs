use super::DevImportRuntime;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

fn parse<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| format!("INVALID_INPUT: {e}"))
}
fn field(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|v| !v.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("INVALID_INPUT: {key} is required"))
}
fn output<T: serde::Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

fn create_once(
    runtime: &DevImportRuntime,
    operation: &str,
    input: &Value,
) -> Result<Value, String> {
    use rusqlite::OptionalExtension;
    use sha2::{Digest, Sha256};
    let request_id = field(input, "requestId")?;
    if request_id.len() > 256 {
        return Err("INVALID_INPUT: requestId is too long".into());
    }
    let mut payload = input.clone();
    payload
        .as_object_mut()
        .ok_or("INVALID_INPUT: input must be object")?
        .remove("requestId");
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&payload).map_err(|e| e.to_string())?)
    );
    let mut db = runtime.connect()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS agent_create_receipts (operation TEXT NOT NULL, request_id TEXT NOT NULL, fingerprint TEXT NOT NULL, result_json TEXT NOT NULL, PRIMARY KEY(operation, request_id))").map_err(|e|e.to_string())?;
    let existing:Option<(String,String)>=tx.query_row("SELECT fingerprint,result_json FROM agent_create_receipts WHERE operation=?1 AND request_id=?2",rusqlite::params![operation,request_id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
    if let Some((stored, result)) = existing {
        if stored != fingerprint {
            return Err("REQUEST_ID_REUSED".into());
        }
        return serde_json::from_str(&result).map_err(|e| e.to_string());
    }
    let result = match operation {
        "project_create" => {
            let p: crate::projects::CreateTaskProjectInput = parse(&payload)?;
            if p.allowed_category_ids.as_ref().is_none_or(Vec::is_empty) {
                return Err("INVALID_INPUT: allowedCategoryIds is required".into());
            }
            output(crate::projects::add_task_project_in_transaction(&tx, p)?)?
        }
        "person_create" => output(crate::people::add_relationship_person_in_transaction(
            &tx,
            parse(&payload)?,
        )?)?,
        _ => return Err("INVALID_INPUT: unknown operation".into()),
    };
    tx.execute(
        "INSERT INTO agent_create_receipts VALUES (?1,?2,?3,?4)",
        rusqlite::params![operation, request_id, fingerprint, result.to_string()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

/// Mutations use the same validated services as the GUI and verify runtime identity first.
pub fn manage(runtime: &DevImportRuntime, operation: &str, input: &Value) -> Result<Value, String> {
    drop(runtime.connect()?);
    let done = || Ok(json!({"ok":true}));
    match operation {
        "project_create" | "person_create" => create_once(runtime, operation, input),
        "backup" => output(crate::runtime::create_runtime_bundle_backup_at_path(
            crate::runtime::RuntimeExportFileInput {
                target_path: field(input, "targetPath")?,
            },
        )?),
        "export_excel" => output(crate::runtime::export_runtime_excel_to_path(
            crate::runtime::RuntimeExportFileInput {
                target_path: field(input, "targetPath")?,
            },
        )?),
        "project_rename" => {
            let id = field(input, "projectId")?;
            let label = field(input, "label")?;
            let db = runtime.connect()?;
            let duplicate: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM projects WHERE trim(name)=?1 AND id<>?2)",
                    rusqlite::params![label.trim(), id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if duplicate {
                return Err("INVALID_INPUT: project name already exists".into());
            }
            let changed = db
                .execute(
                    "UPDATE projects SET name=?1 WHERE id=?2",
                    rusqlite::params![label.trim(), id],
                )
                .map_err(|e| e.to_string())?;
            if changed != 1 {
                return Err("INVALID_INPUT: project not found".into());
            }
            done()
        }
        "category_log" => {
            let limit = match input.get("limit") {
                None => 50,
                Some(value) => value
                    .as_u64()
                    .filter(|n| (1..=200).contains(n))
                    .ok_or("INVALID_INPUT: limit must be between 1 and 200")?,
            };
            let mut items = crate::categories::load_task_category_change_log()?;
            items.truncate(limit as usize);
            Ok(json!({"items":items}))
        }
        "people_analytics" | "dashboard" => {
            let start_date = field(input, "fromDate")?;
            let end_date = field(input, "toDate")?;
            super::runtime::validate_read_range(&start_date, &end_date)?;
            let report =
                crate::analytics::load_dashboard(crate::analytics::AnalyticsDashboardInput {
                    start_date,
                    end_date,
                })?;
            if operation == "dashboard" {
                output(report)
            } else {
                output(report.relationship)
            }
        }
        "record_update" => {
            let mut db = runtime.connect()?;
            let tx = db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(|e| format!("DATABASE_BUSY: {e}"))?;
            let result =
                crate::tasks::update_task_record_in_transaction(&tx, parse(input)?, "agent")?;
            tx.commit().map_err(|e| e.to_string())?;
            output(result)
        }
        "records_batch_update" => {
            let items = input
                .get("records")
                .and_then(Value::as_array)
                .ok_or("INVALID_INPUT: records is required")?;
            if items.is_empty() || items.len() > 100 {
                return Err("INVALID_INPUT: expected 1 to 100 records".into());
            }
            let mut db = runtime.connect()?;
            let transaction = db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
            let mut result = Vec::new();
            for item in items {
                result.push(crate::tasks::update_task_record_in_transaction(
                    &transaction,
                    parse(item)?,
                    "agent",
                )?);
            }
            transaction.commit().map_err(|e| e.to_string())?;
            Ok(json!({"items":result}))
        }
        "record_delete" | "records_batch_delete" => {
            let ids: Vec<String> = if operation == "record_delete" {
                vec![field(input, "taskId")?]
            } else {
                parse(
                    input
                        .get("taskIds")
                        .ok_or("INVALID_INPUT: taskIds is required")?,
                )?
            };
            if ids.is_empty() || ids.len() > 100 {
                return Err("INVALID_INPUT: expected 1 to 100 task IDs".into());
            }
            let mut db = runtime.connect()?;
            let tx = db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
            for id in ids {
                let task_id = id
                    .parse::<i64>()
                    .map_err(|_| "INVALID_INPUT: invalid taskId")?;
                let n = crate::tasks::delete_task_in_transaction(&tx, task_id, "agent")?;
                if n != 1 {
                    return Err("INVALID_INPUT: task not found or repeated".into());
                }
            }
            tx.commit().map_err(|e| e.to_string())?;
            done()
        }
        "project_categories" => {
            crate::projects::set_task_project_allowed_categories(
                field(input, "projectId")?,
                parse(
                    input
                        .get("categoryIds")
                        .ok_or("INVALID_INPUT: categoryIds is required")?,
                )?,
            )?;
            done()
        }
        "project_type" => {
            crate::projects::set_task_project_category(
                field(input, "projectId")?,
                parse(
                    input
                        .get("projectTypeId")
                        .ok_or("INVALID_INPUT: projectTypeId is required")?,
                )?,
            )?;
            done()
        }
        "project_note" => {
            crate::projects::set_task_project_note(
                field(input, "projectId")?,
                parse(input.get("note").ok_or("INVALID_INPUT: note is required")?)?,
            )?;
            done()
        }
        "project_close" => {
            crate::projects::close_task_project(field(input, "projectId")?)?;
            done()
        }
        "project_reopen" => {
            crate::projects::reopen_task_project(field(input, "projectId")?)?;
            done()
        }
        "project_delete" => {
            crate::projects::delete_task_project(field(input, "projectId")?)?;
            done()
        }
        "record_set_created_at" => {
            let task_id = field(input, "taskId")?;
            let db = runtime.connect()?;
            let exists: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM tasks WHERE id=?1)",
                    [&task_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if !exists {
                return Err("INVALID_INPUT: task not found".into());
            }
            match input.get("createdAt") {
                Some(Value::Null) => {
                    db.execute(
                        "DELETE FROM task_created_times WHERE task_id=?1",
                        [&task_id],
                    )
                    .map_err(|e| e.to_string())?;
                }
                Some(Value::String(value)) => {
                    let timestamp = chrono::DateTime::parse_from_rfc3339(value).map_err(|_| {
                        "INVALID_INPUT: createdAt must include date, time and UTC offset"
                    })?;
                    db.execute("INSERT INTO task_created_times(task_id,created_at) VALUES(?1,?2) ON CONFLICT(task_id) DO UPDATE SET created_at=excluded.created_at",rusqlite::params![task_id,timestamp.to_rfc3339()]).map_err(|e|e.to_string())?;
                }
                _ => return Err("INVALID_INPUT: createdAt is required (RFC3339 or null)".into()),
            }
            done()
        }
        "person_update" => output(crate::people::update_relationship_person(parse(input)?)?),
        "person_archive" => output(crate::people::set_relationship_person_archived(parse(
            input,
        )?)?),
        "person_delete" => {
            crate::people::delete_relationship_person(parse(input)?)?;
            done()
        }
        "interaction_create" => output(crate::people::add_interaction_type(parse(input)?)?),
        "interaction_update" => output(crate::people::update_interaction_type(parse(input)?)?),
        "category_upsert" => {
            fn locate<'a>(
                nodes: &'a mut [crate::categories::TaskCategoryNode],
                id: &str,
            ) -> Option<&'a mut crate::categories::TaskCategoryNode> {
                for node in nodes {
                    if node.id == id {
                        return Some(node);
                    }
                    if let Some(children) = node.children.as_mut() {
                        if let Some(found) = locate(children, id) {
                            return Some(found);
                        }
                    }
                }
                None
            }
            let id = field(input, "id")?;
            let mut tree = crate::categories::load_task_category_tree()?;
            if let Some(node) = locate(&mut tree, &id) {
                if let Some(label) = input.get("label") {
                    node.label = parse(label)?;
                }
                if let Some(archived) = input.get("archived") {
                    node.is_archived_for_new_tasks = parse(archived)?;
                }
            } else {
                let node = crate::categories::TaskCategoryNode {
                    id,
                    label: field(input, "label")?,
                    is_archived_for_new_tasks: false,
                    children: None,
                };
                if let Some(parent_id) = input.get("parentId").and_then(Value::as_str) {
                    let root = tree
                        .iter_mut()
                        .find(|n| n.id == "10053")
                        .ok_or("INVALID_INPUT: Routine missing")?;
                    let parent = if parent_id == root.id {
                        root
                    } else {
                        locate(root.children.as_deref_mut().unwrap_or(&mut []), parent_id)
                            .ok_or("INVALID_INPUT: parent must belong to Routine")?
                    };
                    parent.children.get_or_insert_with(Vec::new).push(node);
                } else {
                    tree.push(node)
                }
            }
            crate::categories::save_task_category_tree(tree, chrono::Utc::now().to_rfc3339())?;
            done()
        }
        "project_type_upsert" => {
            let id = field(input, "id")?;
            let mut types = crate::project_categories::load_project_category_list()?;
            if let Some(item) = types.iter_mut().find(|v| v.id == id) {
                if let Some(label) = input.get("label") {
                    item.label = parse(label)?;
                }
                if let Some(archived) = input.get("archived") {
                    item.is_archived = parse(archived)?;
                }
            } else {
                let order = types.len();
                types.push(crate::project_categories::ProjectCategoryNode {
                    id,
                    label: field(input, "label")?,
                    order,
                    is_archived: false,
                    actions: vec![],
                });
            }
            crate::project_categories::save_project_category_list(types)?;
            done()
        }
        "action_upsert" => {
            let type_id = field(input, "projectTypeId")?;
            let id = field(input, "id")?;
            let mut types = crate::project_categories::load_project_category_list()?;
            let item = types
                .iter_mut()
                .find(|v| v.id == type_id)
                .ok_or("INVALID_INPUT: project type not found")?;
            if let Some(action) = item.actions.iter_mut().find(|v| v.id == id) {
                if let Some(label) = input.get("label") {
                    action.label = parse(label)?;
                }
                if let Some(archived) = input.get("archived") {
                    action.is_archived = parse(archived)?;
                }
            } else {
                item.actions
                    .push(crate::project_categories::ProjectTypeAction {
                        id,
                        label: field(input, "label")?,
                        is_archived: false,
                    });
            }
            crate::project_categories::save_project_category_list(types)?;
            done()
        }
        "categories_read" => Ok(json!({"items":crate::categories::load_task_category_tree()?})),
        "categories_save" => {
            crate::categories::save_task_category_tree(
                parse(input.get("tree").ok_or("INVALID_INPUT: tree is required")?)?,
                chrono::Utc::now().to_rfc3339(),
            )?;
            done()
        }
        "project_types_read" => {
            Ok(json!({"items":crate::project_categories::load_project_category_list()?}))
        }
        "project_types_save" => {
            crate::project_categories::save_project_category_list(parse(
                input
                    .get("types")
                    .ok_or("INVALID_INPUT: types is required")?,
            )?)?;
            done()
        }
        _ => Err("INVALID_INPUT: unknown operation".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{storage, test_support};

    #[test]
    fn management_uses_real_services_on_isolated_runtime() {
        let root = test_support::unique_temp_dir("mcp-manage");
        let db = root.join("tasks.sqlite3");
        let categories = root.join("task_categories.json");
        let types = root.join("project_categories.json");
        let config = root.join("config.json");
        test_support::seed_minimal_category_file(&categories);
        test_support::seed_minimal_project_category_file(&types);
        std::fs::write(root.join("task_category_change_log.log"), "").unwrap();
        std::fs::write(
            &config,
            json!({"schemaVersion":1,"bundleDir":root}).to_string(),
        )
        .unwrap();
        storage::init_database_at_path(&db).unwrap();
        storage::with_test_user_runtime_config_path(&config, || {
            storage::with_test_database_path(&db, || {
                storage::with_test_category_tree_path(&categories, || {
                    let runtime = DevImportRuntime::open().unwrap();
                    let project = manage(&runtime,"project_create",&json!({"requestId":"project-test","label":"Test","allowedCategoryIds":["logic"]})).unwrap();
                    assert_eq!(project,manage(&runtime,"project_create",&json!({"requestId":"project-test","label":"Test","allowedCategoryIds":["logic"]})).unwrap());
                    assert!(manage(&runtime,"project_create",&json!({"requestId":"project-test","label":"Different","allowedCategoryIds":["logic"]})).is_err());
                    let id = project["id"].as_str().unwrap();
                    manage(
                        &runtime,
                        "project_note",
                        &json!({"projectId":id,"note":"next"}),
                    )
                    .unwrap();
                    let person = manage(&runtime,"person_create",&json!({"requestId":"person-test","name":"Test person","relationshipLabel":"friend"})).unwrap();
                    assert_eq!(person,manage(&runtime,"person_create",&json!({"requestId":"person-test","name":"Test person","relationshipLabel":"friend"})).unwrap());
                    assert_eq!(person["name"], "Test person");
                    let interaction = manage(
                        &runtime,
                        "interaction_create",
                        &json!({"label":"Test meeting"}),
                    )
                    .unwrap();
                    assert_eq!(interaction["label"], "Test meeting");
                    let record = crate::tasks::create_task_record(crate::tasks::CreateTaskInput {
                        category_id: "logic".into(),
                        project_id: None,
                        action_id: None,
                        task_date: "2026-03-12".into(),
                        duration_minutes: 20,
                        is_project_closing_task: false,
                        note: None,
                        relationship: None,
                        goal_ids: None,
                    })
                    .unwrap();
                    assert!(record.created_at.is_some());
                    manage(
                        &runtime,
                        "record_set_created_at",
                        &json!({"taskId":record.id,"createdAt":"2026-03-12T08:00:00+03:00"}),
                    )
                    .unwrap();
                    assert_eq!(
                        crate::tasks::load_task_records().unwrap()[0]
                            .created_at
                            .as_deref(),
                        Some("2026-03-12T08:00:00+03:00")
                    );
                    let updated = manage(&runtime,"record_update",&json!({"taskId":record.id,"categoryId":"logic","projectId":null,"taskDate":"2026-03-12","durationMinutes":25,"isProjectClosingTask":false,"note":"edited"})).unwrap();
                    assert_eq!(updated["time_length"], 25);
                    let good = json!({"taskId":record.id,"categoryId":"logic","projectId":null,"taskDate":"2026-03-12","durationMinutes":30,"isProjectClosingTask":false,"note":"changed"});
                    let bad = json!({"taskId":"999999","categoryId":"logic","projectId":null,"taskDate":"2026-03-12","durationMinutes":1,"isProjectClosingTask":false,"note":null});
                    assert!(manage(
                        &runtime,
                        "records_batch_update",
                        &json!({"records":[good,bad]})
                    )
                    .is_err());
                    assert_eq!(
                        crate::tasks::load_task_records().unwrap()[0].time_length,
                        25
                    );
                    let found=runtime.records(serde_json::from_value(json!({"fromDate":"2026-03-12","toDate":"2026-03-12","query":"EDIT"})).unwrap()).unwrap();
                    assert_eq!(found["items"].as_array().unwrap().len(), 1);
                    let report = manage(
                        &runtime,
                        "people_analytics",
                        &json!({"fromDate":"2026-03-12","toDate":"2026-03-12"}),
                    )
                    .unwrap();
                    assert_eq!(report["totalMinutes"], 0);
                    assert!(manage(
                        &runtime,
                        "records_batch_delete",
                        &json!({"taskIds":[record.id,"999999"]})
                    )
                    .is_err());
                    assert_eq!(crate::tasks::load_task_records().unwrap().len(), 1);
                    manage(&runtime, "record_delete", &json!({"taskId":record.id})).unwrap();
                    assert!(crate::tasks::load_task_records().unwrap().is_empty());
                    let tree = manage(&runtime, "categories_read", &json!({})).unwrap();
                    manage(&runtime, "categories_save", &json!({"tree":tree["items"]})).unwrap();
                    manage(
                        &runtime,
                        "category_upsert",
                        &json!({"id":"test-root","label":"Test category"}),
                    )
                    .unwrap();
                    manage(
                        &runtime,
                        "project_type_upsert",
                        &json!({"id":"test-type","label":"Test type"}),
                    )
                    .unwrap();
                    manage(&runtime,"action_upsert",&json!({"projectTypeId":"test-type","id":"test-action","label":"Test action"})).unwrap();
                    let types = manage(&runtime, "project_types_read", &json!({})).unwrap();
                    assert!(types["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|v| v["id"] == "test-type" && v["actions"][0]["id"] == "test-action"));
                    manage(
                        &runtime,
                        "project_types_save",
                        &json!({"types":types["items"]}),
                    )
                    .unwrap();
                    manage(
                        &runtime,
                        "backup",
                        &json!({"targetPath":root.join("backup.zip")}),
                    )
                    .unwrap();
                    manage(
                        &runtime,
                        "export_excel",
                        &json!({"targetPath":root.join("export.xlsx")}),
                    )
                    .unwrap();
                    assert!(root.join("backup.zip").exists() && root.join("export.xlsx").exists());
                    manage(&runtime, "project_close", &json!({"projectId":id})).unwrap();
                    manage(&runtime, "project_reopen", &json!({"projectId":id})).unwrap();
                })
            })
        });
        test_support::cleanup_dir(&root);
    }
}
