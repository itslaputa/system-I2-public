use super::{lookup_sources, DuplicateResolution, ImportBatch, ImportEntry, SourceLookup};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub rows: Vec<AssessedRow>,
    pub days: Vec<AssessedDay>,
    pub counts: AssessmentCounts,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentCounts {
    pub ready: usize,
    pub already_imported: usize,
    pub link_existing: usize,
    pub blocked: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessedDay {
    pub task_date: String,
    pub existing_minutes: i64,
    pub new_minutes: i64,
    pub remaining_minutes: i64,
    pub limit_exceeded: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessedRow {
    pub client_row_id: String,
    pub status: &'static str,
    pub task_id: Option<String>,
    pub candidate_task_ids: Vec<String>,
    pub issues: Vec<AssessmentIssue>,
}

#[derive(Debug, Serialize)]
pub struct AssessmentIssue {
    pub code: String,
    pub message: String,
}

fn issue(message: String) -> Vec<AssessmentIssue> {
    let code = match message.as_str() {
        "SOURCE_REMOVED" | "SOURCE_CHANGED" | "SOURCE_CONFLICT" | "REFERENCE_NOT_FOUND" => {
            message.as_str()
        }
        "POSSIBLE_DUPLICATE" | "POSSIBLE_DUPLICATE_IN_BATCH" => "POSSIBLE_DUPLICATE",
        "Этот проект закрыт."
        | "archived task categories cannot receive new tasks"
        | "legacy relationship categories are read-only history and cannot receive new tasks" => {
            "REFERENCE_UNAVAILABLE"
        }
        _ if message.contains(" is archived") => "REFERENCE_UNAVAILABLE",
        _ if message.contains("does not exist")
            || (message.starts_with("Проект ") && message.ends_with(" не найден.")) =>
        {
            "REFERENCE_NOT_FOUND"
        }
        _ if message.starts_with("Проект недоступен в категории")
            || message == "В этой категории проекты недоступны." =>
        {
            "CATEGORY_PROJECT_MISMATCH"
        }
        "Для действия нужен проект с типом."
        | "Выбери действующее действие этого типа проекта." => {
            "PROJECT_ACTION_MISMATCH"
        }
        "new relationship tasks require relationship data" => "RELATIONSHIP_REQUIRED",
        _ if message.contains("Доступно для этой записи") => {
            "DAILY_LIMIT_EXCEEDED"
        }
        _ if message.contains("будущем") => "INVALID_DATE",
        _ => "INVALID_INPUT",
    };
    vec![AssessmentIssue {
        code: code.to_owned(),
        message,
    }]
}

/// Runs domain validation and duplicate detection inside a transaction that is always rolled back.
/// This is an internal assessment; a commit token requires additional state and catalog checks.
pub fn assess_batch(
    connection: &mut Connection,
    batch: &ImportBatch,
) -> Result<Assessment, String> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to lock import assessment: {error}"))?;
    let tree = crate::categories::load_task_category_tree()?;
    let types = if batch.entries.iter().any(|entry| entry.project_id.is_some()) {
        crate::project_categories::load_project_category_list()?
    } else {
        Vec::new()
    };
    let result = assess_in_transaction(&transaction, batch, &tree, &types)?;
    transaction
        .rollback()
        .map_err(|error| format!("failed to roll back import assessment: {error}"))?;
    Ok(result)
}

pub(crate) fn assess_in_transaction(
    transaction: &Transaction<'_>,
    batch: &ImportBatch,
    tree: &[crate::categories::TaskCategoryNode],
    types: &[crate::project_categories::ProjectCategoryNode],
) -> Result<Assessment, String> {
    let mut days = BTreeMap::new();
    for entry in &batch.entries {
        if !days.contains_key(&entry.task_date) {
            let existing_minutes: i64 = transaction
                .query_row(
                    "SELECT COALESCE(SUM(time_length), 0) FROM tasks WHERE date=?1",
                    [&entry.task_date],
                    |row| row.get(0),
                )
                .map_err(|error| format!("failed to calculate import day: {error}"))?;
            days.insert(
                entry.task_date.clone(),
                AssessedDay {
                    task_date: entry.task_date.clone(),
                    existing_minutes,
                    new_minutes: 0,
                    remaining_minutes: (1440 - existing_minutes).max(0),
                    limit_exceeded: false,
                },
            );
        }
    }
    transaction
        .execute_batch("SAVEPOINT import_assessment")
        .map_err(|error| format!("failed to start import simulation: {error}"))?;
    let result = (|| -> Result<Vec<AssessedRow>, String> {
        let initial_max_id: i64 = transaction
            .query_row("SELECT COALESCE(MAX(id), 0) FROM tasks", [], |row| {
                row.get(0)
            })
            .map_err(|error| format!("failed to inspect import history: {error}"))?;
        let mut rows = Vec::with_capacity(batch.entries.len());
        for entry in &batch.entries {
            let mut row = AssessedRow {
                client_row_id: entry.client_row_id.clone(),
                status: "blocked",
                task_id: None,
                candidate_task_ids: Vec::new(),
                issues: Vec::new(),
            };
            match lookup_sources(&transaction, entry)? {
                SourceLookup::Imported { task_id } => {
                    row.status = "alreadyImported";
                    row.task_id = Some(task_id.to_string());
                    if let Some(goal_ids) = &entry.goal_ids {
                        if !goal_links_match(&transaction, &task_id.to_string(), goal_ids)? {
                            row.issues.push(AssessmentIssue {
                                code: "GOAL_LINKS_DIFFER".into(),
                                message: "Запрошенные цели отличаются от сохранённых связей записи; измените их отдельно через task_goals_set.".into(),
                            });
                        }
                    }
                }
                SourceLookup::Removed { task_id } => {
                    row.task_id = Some(task_id.to_string());
                    row.issues = issue("SOURCE_REMOVED".into());
                }
                SourceLookup::Changed { task_id } => {
                    row.task_id = Some(task_id.to_string());
                    row.issues = issue("SOURCE_CHANGED".into());
                }
                SourceLookup::Conflict => row.issues = issue("SOURCE_CONFLICT".into()),
                SourceLookup::New => {
                    if !matches!(
                        entry.duplicate_resolution,
                        Some(DuplicateResolution::LinkExisting { .. })
                    ) && crate::storage::project_capture::get_category_root(
                        tree,
                        &entry.category_id,
                    )
                    .is_some_and(|root| {
                        root.id != crate::storage::project_capture::ROUTINE_CATEGORY_ID
                            && root.id != entry.category_id
                    }) {
                        row.issues = vec![AssessmentIssue {
                            code: "REFERENCE_UNAVAILABLE".into(),
                            message: "Исторические подкатегории доступны только для просмотра. Для новой записи выберите основную категорию.".into(),
                        }];
                        rows.push(row);
                        continue;
                    }
                    row.candidate_task_ids = find_candidates(&transaction, entry)?;
                    row.candidate_task_ids
                        .retain(|id| id.parse::<i64>().is_ok_and(|id| id <= initial_max_id));
                    match &entry.duplicate_resolution {
                        Some(DuplicateResolution::LinkExisting { task_id }) => {
                            if row.candidate_task_ids.contains(task_id)
                                && matches_complete_classification(&transaction, entry, task_id)?
                            {
                                row.status = "linkExisting";
                                row.task_id = Some(task_id.clone());
                                if let Some(goal_ids) = &entry.goal_ids {
                                    if !goal_links_match(&transaction, task_id, goal_ids)? {
                                        row.issues.push(AssessmentIssue {
                                            code: "GOAL_LINKS_DIFFER".into(),
                                            message: "Запрошенные цели отличаются от сохранённых связей записи; linkExisting не переназначает связи, измените их отдельно через task_goals_set.".into(),
                                        });
                                    }
                                }
                            } else {
                                row.issues = issue("REFERENCE_NOT_FOUND".into());
                            }
                        }
                        _ => {
                            let day = days
                                .get_mut(&entry.task_date)
                                .expect("batch day is present");
                            day.new_minutes += entry.duration_minutes;
                            day.remaining_minutes =
                                (1440 - day.existing_minutes - day.new_minutes).max(0);
                            day.limit_exceeded = day.existing_minutes + day.new_minutes > 1440;
                            let input = crate::tasks::CreateTaskInput {
                                category_id: entry.category_id.clone(),
                                project_id: entry.project_id.clone(),
                                action_id: entry.action_id.clone(),
                                task_date: entry.task_date.clone(),
                                duration_minutes: entry.duration_minutes,
                                is_project_closing_task: false,
                                note: entry.note.clone(),
                                relationship: entry.relationship.as_ref().map(|relationship| {
                                    crate::tasks::RelationshipMetadataInput {
                                        interaction_type_id: relationship
                                            .interaction_type_id
                                            .clone(),
                                        person_ids: relationship.person_ids.clone(),
                                    }
                                }),
                                goal_ids: entry.goal_ids.clone(),
                            };
                            match crate::tasks::create_task_record_with_catalogs(
                                &transaction,
                                input,
                                tree,
                                types,
                                "import",
                            ) {
                                Ok(_) => row.status = "ready",
                                Err(error) => {
                                    let archived_action = if error
                                        == "Выбери действующее действие этого типа проекта."
                                    {
                                        let project_type: Option<String> = transaction.query_row(
                                            "SELECT project_category_id FROM projects WHERE id=?1",
                                            [entry.project_id.as_deref()],
                                            |row| row.get(0),
                                        ).optional().map_err(|error| error.to_string())?.flatten();
                                        types
                                            .iter()
                                            .find(|item| {
                                                Some(item.id.as_str()) == project_type.as_deref()
                                            })
                                            .is_some_and(|item| {
                                                item.is_archived
                                                    || item.actions.iter().any(|action| {
                                                        Some(action.id.as_str())
                                                            == entry.action_id.as_deref()
                                                            && action.is_archived
                                                    })
                                            })
                                    } else {
                                        false
                                    };
                                    row.issues = if archived_action {
                                        vec![AssessmentIssue {
                                            code: "REFERENCE_UNAVAILABLE".into(),
                                            message: error,
                                        }]
                                    } else {
                                        issue(error)
                                    };
                                }
                            }
                        }
                    }
                }
            }
            rows.push(row);
        }
        Ok(rows)
    })();
    transaction
        .execute_batch("ROLLBACK TO import_assessment; RELEASE import_assessment")
        .map_err(|error| format!("failed to roll back import simulation: {error}"))?;
    let rows = result?;
    let mut counts = AssessmentCounts::default();
    for row in &rows {
        match row.status {
            "ready" => counts.ready += 1,
            "alreadyImported" => counts.already_imported += 1,
            "linkExisting" => counts.link_existing += 1,
            _ => counts.blocked += 1,
        }
    }
    Ok(Assessment {
        rows,
        days: days.into_values().collect(),
        counts,
    })
}

fn goal_links_match(
    connection: &Connection,
    task_id: &str,
    requested: &[String],
) -> Result<bool, String> {
    let parsed_task: i64 = task_id.parse().map_err(|_| "invalid task id".to_string())?;
    let existing = crate::goals::load_task_goal_ids(connection, parsed_task)?;
    let mut normalized: Vec<String> = requested.iter().map(|id| id.trim().to_string()).collect();
    normalized.sort();
    Ok(existing == normalized)
}

fn matches_complete_classification(
    connection: &Connection,
    entry: &ImportEntry,
    task_id: &str,
) -> Result<bool, String> {
    let (action_id, interaction_id): (Option<String>, Option<String>) = connection
        .query_row(
            "SELECT ctx.action_id, t.interaction_type_id FROM tasks t
         LEFT JOIN task_project_context ctx ON ctx.task_id=t.id WHERE t.id=?1",
            [task_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|error| format!("failed to load duplicate classification: {error}"))?;
    if action_id != entry.action_id {
        return Ok(false);
    }
    let mut statement = connection
        .prepare(
            "SELECT CAST(person_id AS TEXT) FROM task_relationship_participants WHERE task_id=?1",
        )
        .map_err(|error| format!("failed to prepare duplicate participants: {error}"))?;
    let mut people = statement
        .query_map([task_id], |row| row.get::<_, String>(0))
        .map_err(|error| format!("failed to query duplicate participants: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read duplicate participants: {error}"))?;
    people.sort();
    Ok(match &entry.relationship {
        Some(relationship) => {
            interaction_id.as_deref() == Some(&relationship.interaction_type_id)
                && people == relationship.person_ids
        }
        None => interaction_id.is_none() && people.is_empty(),
    })
}

fn find_candidates(connection: &Connection, entry: &ImportEntry) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id FROM tasks WHERE date=?1 AND time_length=?2 AND category_id=?3
         AND CAST(project_id AS TEXT) IS ?4 ORDER BY id DESC",
        )
        .map_err(|error| format!("failed to prepare duplicate search: {error}"))?;
    let rows = statement
        .query_map(
            rusqlite::params![
                entry.task_date,
                entry.duration_minutes,
                entry.category_id,
                entry.project_id
            ],
            |row| row.get::<_, i64>(0).map(|id| id.to_string()),
        )
        .map_err(|error| format!("failed to search duplicates: {error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read duplicates: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_issues_expose_actionable_codes() {
        for (message, expected) in [
            ("Этот проект закрыт.", "REFERENCE_UNAVAILABLE"),
            (
                "relationship person id 3 is archived",
                "REFERENCE_UNAVAILABLE",
            ),
            (
                "category_id 'missing' does not exist in the current codificator",
                "REFERENCE_NOT_FOUND",
            ),
            ("Проект 34 не найден.", "REFERENCE_NOT_FOUND"),
            (
                "Проект недоступен в категории «Логика».",
                "CATEGORY_PROJECT_MISMATCH",
            ),
            (
                "Выбери действующее действие этого типа проекта.",
                "PROJECT_ACTION_MISMATCH",
            ),
            (
                "new relationship tasks require relationship data",
                "RELATIONSHIP_REQUIRED",
            ),
        ] {
            assert_eq!(issue(message.to_string())[0].code, expected);
        }
    }
    use serde_json::json;

    #[test]
    fn new_capture_hides_non_routine_subcategories_but_allows_routine() {
        let database = crate::test_support::unique_temp_database_path("import-category-policy");
        crate::storage::init_database_at_path(&database).unwrap();
        let mut db = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        let tree: Vec<crate::categories::TaskCategoryNode> = serde_json::from_value(json!([
            {"id":"logic","label":"Логика","children":[{"id":"logic-math","label":"Числовые головоломки"}]},
            {"id":"10053","label":"Рутина","children":[{"id":"routine-clean","label":"Уборка"}]}
        ]))
        .unwrap();
        let packet = json!({"apiVersion":1,"batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec","entries":[
            {"clientRowId":"old","taskDate":"2026-03-12","durationMinutes":15,"categoryId":"logic-math","sourceRefs":[{"provider":"notes","scope":"day","eventId":"a"}]},
            {"clientRowId":"routine","taskDate":"2026-03-12","durationMinutes":20,"categoryId":"routine-clean","sourceRefs":[{"provider":"notes","scope":"day","eventId":"b"}]}
        ]});
        let batch = super::super::parse_batch(&serde_json::to_vec(&packet).unwrap()).unwrap();
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let assessment = assess_in_transaction(&tx, &batch, &tree, &[]).unwrap();
        assert_eq!(assessment.rows[0].issues[0].code, "REFERENCE_UNAVAILABLE");
        assert_eq!(assessment.rows[1].status, "ready");
        tx.rollback().unwrap();
        drop(db);
        crate::test_support::cleanup_database_artifacts(&database);
    }

    #[test]
    fn assessment_checks_combined_daily_limit_and_leaves_database_unchanged() {
        let database = crate::test_support::unique_temp_database_path("import-assessment");
        let categories = crate::test_support::unique_temp_json_path("import-categories");
        crate::test_support::seed_minimal_category_file(&categories);
        crate::storage::init_database_at_path(&database).unwrap();
        let mut db = crate::storage::open_app_database_connection_for_tests(&database).unwrap();
        let packet = json!({
            "apiVersion":1, "batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec",
            "entries":[
                {"clientRowId":"one","taskDate":"2026-03-12","durationMinutes":1000,
                 "categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"daily","eventId":"a"}]},
                {"clientRowId":"two","taskDate":"2026-03-12","durationMinutes":441,
                 "categoryId":"logic","sourceRefs":[{"provider":"notes","scope":"daily","eventId":"b"}]}
            ]
        });
        let batch = super::super::parse_batch(&serde_json::to_vec(&packet).unwrap()).unwrap();
        let assessment = crate::storage::with_test_category_tree_path(&categories, || {
            assess_batch(&mut db, &batch).unwrap()
        });
        assert_eq!(assessment.rows[0].status, "ready");
        assert_eq!(assessment.rows[1].status, "blocked");
        assert!(assessment.rows[1].issues[0].message.contains("440"));
        assert_eq!(assessment.days.len(), 1);
        assert_eq!(assessment.days[0].existing_minutes, 0);
        assert_eq!(assessment.days[0].new_minutes, 1441);
        assert_eq!(assessment.days[0].remaining_minutes, 0);
        assert!(assessment.days[0].limit_exceeded);
        crate::storage::with_test_category_tree_path(&categories, || {
            let transaction = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .unwrap();
            transaction.execute(
                "INSERT INTO tasks (category_id, date, time_length) VALUES ('logic', '2026-03-11', 10)",
                [],
            ).unwrap();
            let tree = crate::categories::load_task_category_tree().unwrap();
            let result = assess_in_transaction(&transaction, &batch, &tree, &[]).unwrap();
            assert_eq!(result.days[0].new_minutes, 1441);
            let count: i64 = transaction
                .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
                .unwrap();
            assert_eq!(
                count, 1,
                "assessment must preserve the caller's prior changes"
            );
            transaction.rollback().unwrap();
        });
        assert_eq!(
            db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(db);
        crate::test_support::cleanup_database_artifacts(&database);
        crate::test_support::cleanup_file(&categories);
    }
}
