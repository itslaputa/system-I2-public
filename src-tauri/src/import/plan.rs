use super::{assessment::assess_in_transaction, batch_fingerprint, Assessment, ImportBatch};
use rusqlite::{types::ValueRef, Connection, Transaction, TransactionBehavior};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedPlan {
    pub ready_to_commit: bool,
    pub plan_token: Option<String>,
    #[serde(flatten)]
    pub assessment: Assessment,
}

/// The caller must resolve and protect the runtime paths before use.
pub fn prepare_plan(
    connection: &mut Connection,
    batch: &ImportBatch,
    category_path: &Path,
    project_path: &Path,
) -> Result<PreparedPlan, String> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => {
                format!("DATABASE_BUSY: {error}")
            }
            _ => format!("failed to lock import plan: {error}"),
        })?;
    let category_catalog = std::fs::read(category_path)
        .map_err(|error| format!("failed to read category catalog: {error}"))?;
    let project_catalog = std::fs::read(project_path)
        .map_err(|error| format!("failed to read project catalog: {error}"))?;
    let plan = prepare_in_transaction(&transaction, batch, &category_catalog, &project_catalog)?;
    transaction
        .rollback()
        .map_err(|error| format!("failed to close import plan: {error}"))?;
    Ok(plan)
}

pub(crate) fn prepare_in_transaction(
    transaction: &Transaction<'_>,
    batch: &ImportBatch,
    category_catalog: &[u8],
    project_catalog: &[u8],
) -> Result<PreparedPlan, String> {
    let tree: Vec<crate::categories::TaskCategoryNode> =
        serde_json::from_slice(category_catalog)
            .map_err(|error| format!("invalid category catalog: {error}"))?;
    let tree = crate::categories::normalize_category_tree(&tree)?;
    let types: Vec<crate::project_categories::ProjectCategoryNode> =
        serde_json::from_slice(project_catalog)
            .map_err(|error| format!("invalid project catalog: {error}"))?;
    let types = crate::project_categories::normalize_project_category_list(&types)?;
    let assessment = assess_in_transaction(transaction, batch, &tree, &types)?;
    let ready = assessment.rows.iter().all(|row| row.status != "blocked")
        && assessment.days.iter().all(|day| !day.limit_exceeded);
    let plan_token = if ready {
        Some(plan_fingerprint(
            transaction,
            batch,
            category_catalog,
            project_catalog,
        )?)
    } else {
        None
    };
    Ok(PreparedPlan {
        ready_to_commit: ready,
        plan_token,
        assessment,
    })
}

fn plan_fingerprint(
    transaction: &Transaction<'_>,
    batch: &ImportBatch,
    category_catalog: &[u8],
    project_catalog: &[u8],
) -> Result<String, String> {
    let mut hash = Sha256::new();
    hash_part(&mut hash, b"system-i2-import-plan-v1");
    hash_part(&mut hash, batch_fingerprint(batch)?.as_bytes());
    hash_part(&mut hash, category_catalog);
    hash_part(&mut hash, project_catalog);
    // Stable logical rows include all state that can affect validation or duplicate matching.
    let mut queries: Vec<String> = vec![
        "SELECT singleton, runtime_id FROM import_runtime ORDER BY singleton".to_string(),
        "SELECT id, category_id, time_length, date, project_id, interaction_type_id FROM tasks ORDER BY id".to_string(),
        "SELECT id, project_category_id, is_done FROM projects ORDER BY id".to_string(),
        "SELECT project_id, category_id FROM project_allowed_categories ORDER BY project_id, category_id".to_string(),
        "SELECT task_id, project_type_id, action_id, recorded_at_capture FROM task_project_context ORDER BY task_id".to_string(),
        "SELECT task_id, person_id FROM task_relationship_participants ORDER BY task_id, person_id".to_string(),
        "SELECT id, is_archived, is_legacy FROM relationship_people ORDER BY id".to_string(),
        "SELECT id, is_archived FROM interaction_types ORDER BY id".to_string(),
        "SELECT provider, scope, event_id, task_id, original_task_id, facts_fingerprint FROM import_source_refs ORDER BY provider, scope, event_id".to_string(),
    ];
    if batch.entries.iter().any(|entry| entry.goal_ids.is_some()) {
        queries.push("SELECT id, archived_at, revision FROM goals ORDER BY id".to_string());
        queries
            .push("SELECT task_id, goal_id FROM task_goals ORDER BY task_id, goal_id".to_string());
        queries.push("SELECT id, revision FROM goals ORDER BY id, revision".to_string());
    }
    for query in queries {
        hash_part(&mut hash, query.as_bytes());
        let mut statement = transaction
            .prepare(&query)
            .map_err(|error| format!("failed to prepare import state: {error}"))?;
        let columns = statement.column_count();
        let mut rows = statement
            .query([])
            .map_err(|error| format!("failed to query import state: {error}"))?;
        while let Some(row) = rows
            .next()
            .map_err(|error| format!("failed to read import state: {error}"))?
        {
            hash_part(&mut hash, b"row");
            for column in 0..columns {
                match row.get_ref(column).map_err(|error| error.to_string())? {
                    ValueRef::Null => hash_part(&mut hash, b"null"),
                    ValueRef::Integer(value) => {
                        hash_part(&mut hash, b"integer");
                        hash_part(&mut hash, &value.to_be_bytes());
                    }
                    ValueRef::Text(value) => {
                        hash_part(&mut hash, b"text");
                        hash_part(&mut hash, value);
                    }
                    _ => return Err("unexpected import state value".into()),
                }
            }
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn hash_part(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_be_bytes());
    hash.update(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn locked_database_returns_retryable_busy_for_preview() {
        let database = crate::test_support::unique_temp_database_path("import-plan-busy");
        crate::storage::init_database_at_path(&database).unwrap();
        let mut holder = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        let mut client = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        client.busy_timeout(std::time::Duration::ZERO).unwrap();
        let lock = holder
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let packet = json!({"apiVersion":1,"batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec",
            "entries":[{"clientRowId":"a","taskDate":"2026-03-12","durationMinutes":30,
              "categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"daily","eventId":"1"}]}]});
        let batch = super::super::parse_batch(&serde_json::to_vec(&packet).unwrap()).unwrap();
        let error = prepare_plan(
            &mut client,
            &batch,
            Path::new("unused"),
            Path::new("unused"),
        )
        .unwrap_err();
        assert!(error.starts_with("DATABASE_BUSY:"), "{error}");
        lock.rollback().unwrap();
        drop(client);
        drop(holder);
        crate::test_support::cleanup_database_artifacts(&database);
    }

    #[test]
    fn plan_changes_when_day_catalog_or_runtime_changes_and_never_inserts_tasks() {
        let database = crate::test_support::unique_temp_database_path("import-plan");
        let categories = crate::test_support::unique_temp_json_path("plan-categories");
        crate::test_support::seed_minimal_category_file(&categories);
        let types = crate::test_support::unique_temp_json_path("plan-types");
        std::fs::write(&types, "[]").unwrap();
        crate::storage::init_database_at_path(&database).unwrap();
        let mut db = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        let packet = json!({
            "apiVersion":1,"batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec",
            "entries":[{"clientRowId":"a","taskDate":"2026-03-12","durationMinutes":30,
              "categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"daily","eventId":"1"}]}]
        });
        let batch = super::super::parse_batch(&serde_json::to_vec(&packet).unwrap()).unwrap();
        crate::storage::with_test_category_tree_path(&categories, || {
            let first = prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            assert!(first.ready_to_commit);
            assert_eq!(first.plan_token.as_ref().unwrap().len(), 64);
            let repeated = prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            assert_eq!(first.plan_token, repeated.plan_token);
            std::fs::write(&types, "[ ]").unwrap();
            let catalog_changed = prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            std::fs::write(&types, "[]").unwrap();
            assert_ne!(first.plan_token, catalog_changed.plan_token);
            db.execute(
                "INSERT INTO tasks (category_id,date,time_length) VALUES ('logic','2026-03-12',10)",
                [],
            )
            .unwrap();
            let day_changed = prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            assert_ne!(first.plan_token, day_changed.plan_token);
            assert_eq!(
                db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))
                    .unwrap(),
                1
            );
            db.execute(
                "UPDATE import_runtime SET runtime_id='11111111111111111111111111111111'",
                [],
            )
            .unwrap();
            let runtime_changed = prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            assert_ne!(day_changed.plan_token, runtime_changed.plan_token);
        });
        drop(db);
        crate::test_support::cleanup_database_artifacts(&database);
        crate::test_support::cleanup_file(&categories);
        crate::test_support::cleanup_file(&types);
    }
}
