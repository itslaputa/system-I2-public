use super::{batch_fingerprint, facts_fingerprint, plan::prepare_in_transaction, ImportBatch};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReceipt {
    pub batch_id: String,
    pub committed_at: String,
    pub created_count: usize,
    pub created_minutes: i64,
    pub rows: Vec<ImportReceiptRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReceiptRow {
    pub client_row_id: String,
    pub status: String,
    pub task_id: String,
}

/// The caller supplies the protected paths of the selected runtime.
pub fn commit_batch(
    connection: &mut Connection,
    batch: &ImportBatch,
    plan_token: &str,
    category_path: &Path,
    project_path: &Path,
) -> Result<ImportReceipt, String> {
    let fingerprint = batch_fingerprint(batch)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("DATABASE_BUSY: {error}"))?;

    let existing: Option<(String, String)> = transaction
        .query_row(
            "SELECT payload_fingerprint, receipt_json FROM import_batch_receipts WHERE batch_id=?1",
            [&batch.batch_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("failed to read import receipt: {error}"))?;
    if let Some((stored_fingerprint, receipt)) = existing {
        if stored_fingerprint != fingerprint {
            return Err("BATCH_ID_REUSED".into());
        }
        return serde_json::from_str(&receipt)
            .map_err(|error| format!("failed to read saved import receipt: {error}"));
    }

    let category_catalog = std::fs::read(category_path)
        .map_err(|error| format!("failed to read category catalog: {error}"))?;
    let project_catalog = std::fs::read(project_path)
        .map_err(|error| format!("failed to read project catalog: {error}"))?;
    let plan = prepare_in_transaction(&transaction, batch, &category_catalog, &project_catalog)?;
    if !plan.ready_to_commit || plan.plan_token.as_deref() != Some(plan_token) {
        return Err("PLAN_STALE".into());
    }
    let tree: Vec<crate::categories::TaskCategoryNode> = serde_json::from_slice(&category_catalog)
        .map_err(|error| format!("invalid category catalog: {error}"))?;
    let tree = crate::categories::normalize_category_tree(&tree)?;
    let types: Vec<crate::project_categories::ProjectCategoryNode> =
        serde_json::from_slice(&project_catalog)
            .map_err(|error| format!("invalid project catalog: {error}"))?;
    let types = crate::project_categories::normalize_project_category_list(&types)?;

    let mut receipt = ImportReceipt {
        batch_id: batch.batch_id.clone(),
        committed_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        created_count: 0,
        created_minutes: 0,
        rows: Vec::with_capacity(batch.entries.len()),
    };
    for (entry, assessed) in batch.entries.iter().zip(&plan.assessment.rows) {
        let (task_id, status) = match assessed.status {
            "ready" => {
                let task = crate::tasks::create_task_record_with_catalogs(
                    &transaction,
                    crate::tasks::CreateTaskInput {
                        category_id: entry.category_id.clone(),
                        project_id: entry.project_id.clone(),
                        action_id: entry.action_id.clone(),
                        task_date: entry.task_date.clone(),
                        duration_minutes: entry.duration_minutes,
                        is_project_closing_task: false,
                        note: entry.note.clone(),
                        relationship: entry.relationship.as_ref().map(|relationship| {
                            crate::tasks::RelationshipMetadataInput {
                                interaction_type_id: relationship.interaction_type_id.clone(),
                                person_ids: relationship.person_ids.clone(),
                            }
                        }),
                        goal_ids: entry.goal_ids.clone(),
                    },
                    &tree,
                    &types,
                    "import",
                )?;
                receipt.created_count += 1;
                receipt.created_minutes += entry.duration_minutes;
                (task.id, "created")
            }
            "alreadyImported" => (
                assessed.task_id.clone().ok_or("missing imported task ID")?,
                "alreadyImported",
            ),
            "linkExisting" => (
                assessed.task_id.clone().ok_or("missing linked task ID")?,
                "linkedExisting",
            ),
            _ => return Err("PLAN_STALE".into()),
        };
        let numeric_id = task_id.parse::<i64>().map_err(|_| "invalid task ID")?;
        let facts = facts_fingerprint(entry)?;
        for source in &entry.source_refs {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO import_source_refs
                 (provider, scope, event_id, task_id, original_task_id, facts_fingerprint)
                 VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
                    params![
                        source.provider,
                        source.scope,
                        source.event_id,
                        numeric_id,
                        facts
                    ],
                )
                .map_err(|error| format!("failed to save source reference: {error}"))?;
        }
        receipt.rows.push(ImportReceiptRow {
            client_row_id: entry.client_row_id.clone(),
            status: status.to_string(),
            task_id,
        });
    }
    let receipt_json = serde_json::to_string(&receipt).map_err(|error| error.to_string())?;
    transaction.execute(
        "INSERT INTO import_batch_receipts (batch_id, payload_fingerprint, receipt_json) VALUES (?1, ?2, ?3)",
        params![batch.batch_id, fingerprint, receipt_json],
    ).map_err(|error| format!("failed to save import receipt: {error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit import: {error}"))?;
    Ok(receipt)
}

pub fn import_status(
    connection: &Connection,
    batch_id: &str,
) -> Result<Option<ImportReceipt>, String> {
    let receipt: Option<String> = connection
        .query_row(
            "SELECT receipt_json FROM import_batch_receipts WHERE batch_id=?1",
            [batch_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("failed to load import receipt: {error}"))?;
    receipt
        .map(|value| {
            serde_json::from_str(&value)
                .map_err(|error| format!("failed to read saved import receipt: {error}"))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn identical_activities_are_allowed_but_source_replay_is_idempotent() {
        let db_path = crate::test_support::unique_temp_database_path("repeat-activity");
        let categories = crate::test_support::unique_temp_json_path("repeat-categories");
        let types = crate::test_support::unique_temp_json_path("repeat-types");
        crate::test_support::seed_minimal_category_file(&categories);
        crate::test_support::seed_minimal_project_category_file(&types);
        crate::storage::init_database_at_path(&db_path).unwrap();
        let mut db = crate::storage::open_app_database_connection_for_tests(&db_path).unwrap();
        db.execute(
            "INSERT INTO tasks(category_id,date,time_length) VALUES ('logic','2026-03-12',15)",
            [],
        )
        .unwrap();
        let batch = super::super::parse_batch(&serde_json::to_vec(&json!({
            "apiVersion":1,"batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec",
            "entries":[
                {"clientRowId":"a","taskDate":"2026-03-12","durationMinutes":15,"categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"test","eventId":"a"}]},
                {"clientRowId":"b","taskDate":"2026-03-12","durationMinutes":15,"categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"test","eventId":"b"}]}
            ]
        })).unwrap()).unwrap();
        let plan = super::super::prepare_plan(&mut db, &batch, &categories, &types).unwrap();
        assert!(plan.ready_to_commit);
        let receipt = commit_batch(
            &mut db,
            &batch,
            plan.plan_token.as_deref().unwrap(),
            &categories,
            &types,
        )
        .unwrap();
        assert_eq!(receipt.created_count, 2);
        assert_eq!(
            commit_batch(&mut db, &batch, "expired", &categories, &types).unwrap(),
            receipt
        );
        let mut retry = batch.clone();
        retry.batch_id = "b9213b41-39ba-4cb4-9d63-64c09a7652ed".into();
        let repeat_plan = super::super::prepare_plan(&mut db, &retry, &categories, &types).unwrap();
        assert!(repeat_plan.ready_to_commit);
        assert_eq!(repeat_plan.assessment.counts.already_imported, 2);
        assert_eq!(
            db.query_row("SELECT count(*) FROM task_created_times", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        drop(db);
        crate::test_support::cleanup_database_artifacts(&db_path);
        crate::test_support::cleanup_file(&categories);
        crate::test_support::cleanup_file(&types);
    }

    #[test]
    fn manual_and_imported_records_survive_reopen_and_reconcile_with_analytics() {
        use crate::{analytics, storage, tasks, test_support};

        let database = test_support::unique_temp_database_path("import-manual-analytics");
        let categories = test_support::unique_temp_json_path("import-manual-categories");
        let types = test_support::unique_temp_json_path("import-manual-types");
        test_support::seed_minimal_category_file(&categories);
        test_support::seed_minimal_project_category_file(&types);
        storage::init_database_at_path(&database).unwrap();

        storage::with_test_database_path(&database, || {
            storage::with_test_category_tree_path(&categories, || {
                let manual = tasks::create_task_record(tasks::CreateTaskInput {
                    category_id: "logic".into(),
                    project_id: None,
                    action_id: None,
                    task_date: "2026-03-12".into(),
                    duration_minutes: 60,
                    is_project_closing_task: false,
                    note: Some("Ручная запись".into()),
                    relationship: None,
                    goal_ids: None,
                })
                .unwrap();
                let packet = json!({
                    "apiVersion": 1, "batchId": "b9213b41-39ba-4cb4-9d63-64c09a7652ec",
                    "entries": [{ "clientRowId": "one", "taskDate": "2026-03-13",
                        "durationMinutes": 45, "categoryId": "logic", "note": "Импорт",
                        "sourceRefs": [{"provider": "notes", "scope": "daily", "eventId": "event-1"}] }]
                });
                let batch =
                    super::super::parse_batch(&serde_json::to_vec(&packet).unwrap()).unwrap();
                let mut db = storage::open_app_database_connection_for_tests(&database).unwrap();
                let plan =
                    super::super::prepare_plan(&mut db, &batch, &categories, &types).unwrap();
                assert_eq!(
                    tasks::load_task_records().unwrap().len(),
                    1,
                    "preview must not write"
                );
                tasks::update_task_record(tasks::UpdateTaskInput {
                    task_id: manual.id.clone(),
                    category_id: "logic".into(),
                    project_id: None,
                    task_date: "2026-03-12".into(),
                    duration_minutes: 65,
                    is_project_closing_task: false,
                    note: Some("Ручная запись".into()),
                    relationship: Default::default(),
                    goal_ids: None,
                })
                .unwrap();
                assert!(commit_batch(
                    &mut db,
                    &batch,
                    plan.plan_token.as_deref().unwrap(),
                    &categories,
                    &types
                )
                .unwrap_err()
                .contains("PLAN_STALE"));
                assert_eq!(tasks::load_task_records().unwrap().len(), 1);
                let plan =
                    super::super::prepare_plan(&mut db, &batch, &categories, &types).unwrap();
                let receipt = commit_batch(
                    &mut db,
                    &batch,
                    plan.plan_token.as_deref().unwrap(),
                    &categories,
                    &types,
                )
                .unwrap();
                assert_eq!((receipt.created_count, receipt.created_minutes), (1, 45));
                drop(db);

                tasks::update_task_record(tasks::UpdateTaskInput {
                    task_id: receipt.rows[0].task_id.clone(),
                    category_id: "logic".into(),
                    project_id: None,
                    task_date: "2026-03-13".into(),
                    duration_minutes: 50,
                    is_project_closing_task: false,
                    note: Some("Исправлено вручную".into()),
                    relationship: Default::default(),
                    goal_ids: None,
                })
                .unwrap();

                let mut db = storage::open_app_database_connection_for_tests(&database).unwrap();
                assert_eq!(
                    import_status(&db, &batch.batch_id).unwrap(),
                    Some(receipt.clone())
                );
                assert_eq!(
                    commit_batch(&mut db, &batch, "expired", &categories, &types).unwrap(),
                    receipt
                );
                let records = tasks::load_task_records().unwrap();
                assert_eq!(records.len(), 2);
                assert!(records.iter().any(|record| record.id == manual.id
                    && record.time_length == 65
                    && record.note.as_deref() == Some("Ручная запись")));
                assert!(records
                    .iter()
                    .any(|record| record.id == receipt.rows[0].task_id
                        && record.time_length == 50
                        && record.note.as_deref() == Some("Исправлено вручную")));

                let tree: Vec<crate::categories::TaskCategoryNode> =
                    serde_json::from_slice(&std::fs::read(&categories).unwrap()).unwrap();
                let project_types: Vec<crate::project_categories::ProjectCategoryNode> =
                    serde_json::from_slice(&std::fs::read(&types).unwrap()).unwrap();
                let report = analytics::build_time_breakdown(
                    &db,
                    &tree,
                    &project_types,
                    &analytics::TimeBreakdownInput {
                        from_date: "2026-03-12".into(),
                        to_date: "2026-03-13".into(),
                        ..Default::default()
                    },
                )
                .unwrap();
                let dashboard = analytics::load_dashboard(analytics::AnalyticsDashboardInput {
                    start_date: "2026-03-12".into(),
                    end_date: "2026-03-13".into(),
                })
                .unwrap();
                assert_eq!(
                    (report.totals.total_minutes, report.totals.record_count),
                    (115, 2)
                );
                assert_eq!(dashboard.total_minutes, 115);
                assert_eq!(
                    dashboard
                        .daily_series
                        .iter()
                        .map(|day| day.total_minutes)
                        .collect::<Vec<_>>(),
                    vec![65, 50]
                );

                tasks::delete_task_record(receipt.rows[0].task_id.clone()).unwrap();
                assert!(matches!(
                    super::super::lookup_sources(&db, &batch.entries[0]).unwrap(),
                    super::super::SourceLookup::Removed { .. }
                ));
                let mut retry = batch.clone();
                retry.batch_id = "b9213b41-39ba-4cb4-9d63-64c09a7652ed".into();
                let retry_plan =
                    super::super::prepare_plan(&mut db, &retry, &categories, &types).unwrap();
                assert!(!retry_plan.ready_to_commit);
                assert_eq!(tasks::load_task_records().unwrap().len(), 1);
            })
        });
        test_support::cleanup_database_artifacts(&database);
        test_support::cleanup_file(&categories);
        test_support::cleanup_file(&types);
    }

    #[test]
    fn concurrent_clients_cannot_commit_two_plans_that_overfill_a_day() {
        use std::sync::{Arc, Barrier};
        let database = crate::test_support::unique_temp_database_path("import-concurrent");
        let categories = crate::test_support::unique_temp_json_path("concurrent-categories");
        let types = crate::test_support::unique_temp_json_path("concurrent-types");
        crate::test_support::seed_minimal_category_file(&categories);
        crate::test_support::seed_minimal_project_category_file(&types);
        crate::storage::init_database_at_path(&database).unwrap();
        let mut connection =
            crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        let packet = |id: &str, event: &str| {
            json!({
                "apiVersion":1,"batchId":id,"entries":[{
                    "clientRowId":"one","taskDate":"2026-03-12","durationMinutes":800,
                    "categoryId":"logic",
                    "sourceRefs":[{"provider":"notes","scope":"test","eventId":event}]
                }]
            })
        };
        let first = super::super::parse_batch(
            &serde_json::to_vec(&packet("b9213b41-39ba-4cb4-9d63-64c09a7652ec", "a")).unwrap(),
        )
        .unwrap();
        let second = super::super::parse_batch(
            &serde_json::to_vec(&packet("b9213b41-39ba-4cb4-9d63-64c09a7652ed", "b")).unwrap(),
        )
        .unwrap();
        let first_token = super::super::prepare_plan(&mut connection, &first, &categories, &types)
            .unwrap()
            .plan_token
            .unwrap();
        let second_token =
            super::super::prepare_plan(&mut connection, &second, &categories, &types)
                .unwrap()
                .plan_token
                .unwrap();
        drop(connection);
        let barrier = Arc::new(Barrier::new(2));
        let mut threads = Vec::new();
        for (batch, token) in [(first, first_token), (second, second_token)] {
            let db_path = database.clone();
            let category_path = categories.clone();
            let type_path = types.clone();
            let barrier = Arc::clone(&barrier);
            threads.push(std::thread::spawn(move || {
                let mut db =
                    crate::storage::open_app_database_connection_for_tests(&db_path).unwrap();
                db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
                barrier.wait();
                commit_batch(&mut db, &batch, &token, &category_path, &type_path)
            }));
        }
        let results: Vec<_> = threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(results.iter().any(|result| result
            .as_ref()
            .is_err_and(|error| error.contains("PLAN_STALE"))));
        let connection = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT sum(time_length) FROM tasks", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            800
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM import_batch_receipts", [], |row| row
                    .get::<_, i64>(
                    0
                ))
                .unwrap(),
            1
        );
        drop(connection);
        crate::test_support::cleanup_database_artifacts(&database);
        crate::test_support::cleanup_file(&categories);
        crate::test_support::cleanup_file(&types);
    }

    #[test]
    fn import_is_atomic_replayable_and_rejects_stale_plans() {
        let database = crate::test_support::unique_temp_database_path("import-commit");
        let categories = crate::test_support::unique_temp_json_path("commit-categories");
        let types = crate::test_support::unique_temp_json_path("commit-types");
        let other_categories = crate::test_support::unique_temp_json_path("other-categories");
        crate::test_support::seed_minimal_category_file(&categories);
        std::fs::write(&other_categories, "[]").unwrap();
        crate::test_support::seed_minimal_project_category_file(&types);
        crate::storage::init_database_at_path(&database).unwrap();
        let mut db = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        let packet = json!({
            "apiVersion":1, "batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec",
            "entries":[
                {"clientRowId":"one","taskDate":"2026-03-12","durationMinutes":45,
                 "categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"daily","eventId":"a"}]},
                {"clientRowId":"two","taskDate":"2026-03-12","durationMinutes":30,
                 "categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"daily","eventId":"b"}]}
            ]
        });
        let batch = super::super::parse_batch(&serde_json::to_vec(&packet).unwrap()).unwrap();
        crate::storage::with_test_category_tree_path(&other_categories, || {
            let old = super::super::prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            db.execute("INSERT INTO tasks (category_id, date, time_length) VALUES ('logic','2026-03-12', 10)", []).unwrap();
            assert!(commit_batch(
                &mut db,
                &batch,
                old.plan_token.as_deref().unwrap(),
                &categories,
                &types
            )
            .unwrap_err()
            .contains("PLAN_STALE"));
            assert_eq!(
                db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))
                    .unwrap(),
                1
            );
            let plan = super::super::prepare_plan(&mut db, &batch, &categories, &types).unwrap();
            db.execute_batch(
                "CREATE TRIGGER test_import_failure BEFORE INSERT ON import_source_refs
                 BEGIN SELECT RAISE(ABORT, 'injected failure'); END;",
            )
            .unwrap();
            assert!(commit_batch(
                &mut db,
                &batch,
                plan.plan_token.as_deref().unwrap(),
                &categories,
                &types
            )
            .is_err());
            assert_eq!(
                db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))
                    .unwrap(),
                1
            );
            assert_eq!(
                db.query_row("SELECT count(*) FROM import_source_refs", [], |row| row
                    .get::<_, i64>(0))
                    .unwrap(),
                0
            );
            assert!(import_status(&db, &batch.batch_id).unwrap().is_none());
            db.execute_batch("DROP TRIGGER test_import_failure")
                .unwrap();
            let result = commit_batch(
                &mut db,
                &batch,
                plan.plan_token.as_deref().unwrap(),
                &categories,
                &types,
            )
            .unwrap();
            assert_eq!((result.created_count, result.created_minutes), (2, 75));
            assert_eq!(
                import_status(&db, &batch.batch_id).unwrap(),
                Some(result.clone())
            );
            db.execute(
                "UPDATE tasks SET note='manual edit' WHERE id=?1",
                [&result.rows[0].task_id],
            )
            .unwrap();
            assert_eq!(
                commit_batch(&mut db, &batch, "expired", &categories, &types).unwrap(),
                result
            );
            let mut changed = batch.clone();
            changed.entries[0].duration_minutes = 46;
            assert!(
                commit_batch(&mut db, &changed, "expired", &categories, &types)
                    .unwrap_err()
                    .contains("BATCH_ID_REUSED")
            );
            assert_eq!(
                db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))
                    .unwrap(),
                3
            );
        });
        drop(db);
        crate::test_support::cleanup_database_artifacts(&database);
        crate::test_support::cleanup_file(&categories);
        crate::test_support::cleanup_file(&other_categories);
        crate::test_support::cleanup_file(&types);
    }
}
