use super::{repository, CreateTaskInput, RelationshipMetadataUpdate, TaskRecord, UpdateTaskInput};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior};

use super::day_limit::{validate_task_date, validate_task_duration};
use super::project_context::{
    replace_record_context, resolve_new_project_context, resolve_project_context_with_catalogs,
    validate_project_category,
};

pub fn create_task_record(input: CreateTaskInput) -> Result<TaskRecord, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let created = create_task_record_in_transaction(&transaction, input)?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(created)
}

pub(crate) fn create_task_record_in_transaction(
    transaction: &Transaction<'_>,
    input: CreateTaskInput,
) -> Result<TaskRecord, String> {
    let tree = crate::categories::load_task_category_tree()?;
    let has_project_type = match &input.project_id {
        Some(id) => transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND project_category_id IS NOT NULL)",
            [id], |row| row.get::<_, bool>(0),
        ).map_err(|error| format!("failed to inspect project type: {error}"))?,
        None => false,
    };
    let types = if has_project_type {
        crate::project_categories::load_project_category_list()?
    } else {
        Vec::new()
    };
    create_task_record_with_catalogs(transaction, input, &tree, &types, "user")
}

pub(crate) fn create_task_record_with_catalogs(
    transaction: &Transaction<'_>,
    input: CreateTaskInput,
    tree: &[crate::categories::TaskCategoryNode],
    types: &[crate::project_categories::ProjectCategoryNode],
    author: &str,
) -> Result<TaskRecord, String> {
    let normalized_category_id =
        crate::storage::normalize_non_empty_text(&input.category_id, "category_id")?;
    let normalized_task_date = crate::storage::normalize_iso_date(&input.task_date, "task_date")?;
    let normalized_note = crate::storage::normalize_optional_text(input.note);

    validate_task_date(&normalized_task_date)?;

    let parsed_project_id = crate::storage::parse_optional_i64_id(input.project_id, "project_id")?;
    if input.is_project_closing_task && parsed_project_id.is_none() {
        return Err(
            "isProjectClosingTask cannot be true when the task has no selected project".to_string(),
        );
    }

    validate_task_duration(
        transaction,
        &normalized_task_date,
        input.duration_minutes,
        None,
    )?;
    let (category_id, project_id, closing, interaction_id, people) = match input.relationship {
        Some(metadata) => {
            if normalized_category_id != crate::relationships::CATEGORY_ID {
                return Err("relationship data is allowed only in category 10036".into());
            }
            if parsed_project_id.is_some() || input.is_project_closing_task {
                return Err(
                    "structured relationship tasks cannot belong to or close a project".into(),
                );
            }
            if crate::storage::project_capture::get_category_root(
                tree,
                crate::relationships::CATEGORY_ID,
            )
            .is_none()
            {
                return Err("relationship category does not exist".into());
            }
            let (interaction, people) = crate::relationships::validate_metadata(
                transaction,
                &metadata.interaction_type_id,
                &metadata.person_ids,
                None,
                &[],
            )?;
            (
                crate::relationships::CATEGORY_ID.to_string(),
                None,
                false,
                Some(interaction),
                people,
            )
        }
        None => {
            if normalized_category_id == crate::relationships::CATEGORY_ID {
                return Err("new relationship tasks require relationship data".into());
            }
            validate_new_category_with_tree(&normalized_category_id, tree)?;
            (
                normalized_category_id,
                parsed_project_id,
                input.is_project_closing_task,
                None,
                vec![],
            )
        }
    };
    let project_context = resolve_project_context_with_catalogs(
        transaction,
        &category_id,
        project_id,
        input.action_id.as_deref(),
        tree,
        types,
    )?;
    let created_task_id = repository::insert_task_into_connection(
        transaction,
        &category_id,
        input.duration_minutes,
        &normalized_task_date,
        project_id,
        closing,
        normalized_note.as_deref(),
        interaction_id.as_deref(),
    )?;
    if let Some(context) = project_context.as_ref() {
        replace_record_context(transaction, created_task_id, Some(context))?;
    }
    if interaction_id.is_some() {
        crate::relationships::replace_participants(transaction, created_task_id, &people)?;
    }
    if let Some(goal_ids) = &input.goal_ids {
        let normalized = crate::goals::normalize_goal_id_list(transaction, goal_ids, &[])?;
        for goal_id in normalized {
            transaction
                .execute(
                    "INSERT INTO task_goals (task_id, goal_id) VALUES (?1, ?2)",
                    rusqlite::params![created_task_id, goal_id],
                )
                .map_err(|error| format!("failed to link task goal: {error}"))?;
            crate::goals::bump_goal_for_record_change(
                transaction,
                goal_id,
                author,
                "record_linked",
                &serde_json::json!({
                    "taskId": created_task_id.to_string(),
                    "taskDate": normalized_task_date,
                    "durationMinutes": input.duration_minutes,
                    "projectId": project_id.map(|id| id.to_string()),
                }),
            )?;
        }
    }
    repository::load_task_record_by_id(transaction, created_task_id)?
        .ok_or_else(|| format!("failed to reload newly inserted task id {created_task_id}"))
}

pub fn load_task_records() -> Result<Vec<TaskRecord>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    repository::load_task_records_from_connection(&connection)
}

pub fn update_task_record(input: UpdateTaskInput) -> Result<TaskRecord, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let updated = update_task_record_in_transaction(&transaction, input, "user")?;
    transaction.commit().map_err(|e| e.to_string())?;
    Ok(updated)
}

pub(crate) fn update_task_record_in_transaction(
    transaction: &Transaction<'_>,
    input: UpdateTaskInput,
    author: &str,
) -> Result<TaskRecord, String> {
    let parsed_task_id = crate::storage::parse_optional_i64_id(Some(input.task_id), "task_id")?
        .ok_or_else(|| "task_id cannot be empty".to_string())?;
    let normalized_category_id =
        crate::storage::normalize_non_empty_text(&input.category_id, "category_id")?;
    let normalized_task_date = crate::storage::normalize_iso_date(&input.task_date, "task_date")?;
    let normalized_note = crate::storage::normalize_optional_text(input.note);

    validate_task_date(&normalized_task_date)?;

    let parsed_project_id = crate::storage::parse_optional_i64_id(input.project_id, "project_id")?;
    if input.is_project_closing_task && parsed_project_id.is_none() {
        return Err(
            "isProjectClosingTask cannot be true when the task has no selected project".to_string(),
        );
    }

    let existing = repository::load_task_record_by_id(&transaction, parsed_task_id)?
        .ok_or_else(|| format!("task id {parsed_task_id} does not exist"))?;
    validate_task_duration(
        &transaction,
        &normalized_task_date,
        input.duration_minutes,
        Some(&existing),
    )?;
    let existing_interaction = existing
        .relationship
        .as_ref()
        .map(|value| value.interaction_type.id.as_str());
    let existing_people = crate::relationships::task_participant_ids(&transaction, parsed_task_id)?;
    let (category_id, project_id, closing, interaction_id, people, replace_people) = match input
        .relationship
    {
        RelationshipMetadataUpdate::Set {
            interaction_type_id,
            person_ids,
        } => {
            crate::storage::validate_category_id_exists(crate::relationships::CATEGORY_ID)?;
            let (interaction, people) = crate::relationships::validate_metadata(
                &transaction,
                &interaction_type_id,
                &person_ids,
                existing_interaction,
                &existing_people,
            )?;
            (
                crate::relationships::CATEGORY_ID.to_string(),
                None,
                false,
                Some(interaction),
                people,
                true,
            )
        }
        RelationshipMetadataUpdate::Clear => {
            if normalized_category_id == crate::relationships::CATEGORY_ID {
                return Err(
                    "clearing relationship data requires a non-relationship category".into(),
                );
            }
            validate_new_task_category_is_assignable(&normalized_category_id)?;
            (
                normalized_category_id,
                parsed_project_id,
                input.is_project_closing_task,
                None,
                vec![],
                true,
            )
        }
        RelationshipMetadataUpdate::Keep => {
            if existing.relationship.is_some() {
                if normalized_category_id != crate::relationships::CATEGORY_ID
                    || parsed_project_id.is_some()
                    || input.is_project_closing_task
                {
                    return Err("structured relationship tasks must stay in category 10036 without a project or closing flag".into());
                }
            } else if normalized_category_id != crate::relationships::CATEGORY_ID {
                validate_update_task_category_is_assignable(
                    &existing.category_id,
                    &normalized_category_id,
                )?;
            } else if existing.category_id != crate::relationships::CATEGORY_ID {
                return Err("new relationship tasks require relationship data".into());
            }
            (
                normalized_category_id,
                parsed_project_id,
                input.is_project_closing_task,
                existing_interaction.map(str::to_string),
                vec![],
                false,
            )
        }
    };
    let previous_goal_ids = crate::goals::load_task_goal_ids(&transaction, parsed_task_id)?;
    let project_changed = existing.project_id != project_id.map(|id| id.to_string());
    let next_context = if project_changed {
        resolve_new_project_context(&transaction, &category_id, project_id, None)?
    } else {
        if let Some(id) = project_id.filter(|_| category_id != existing.category_id) {
            validate_project_category(&transaction, id, &category_id)?;
        }
        None
    };
    repository::update_task_in_connection(
        &transaction,
        parsed_task_id,
        &category_id,
        input.duration_minutes,
        &normalized_task_date,
        project_id,
        closing,
        normalized_note.as_deref(),
        interaction_id.as_deref(),
    )?;
    if project_changed {
        replace_record_context(&transaction, parsed_task_id, next_context.as_ref())?;
    }
    if replace_people {
        crate::relationships::replace_participants(&transaction, parsed_task_id, &people)?;
    }
    let facts_changed = existing.time_length != input.duration_minutes
        || existing.date != normalized_task_date
        || existing.project_id != project_id.map(|id| id.to_string());
    if let Some(goal_ids) = &input.goal_ids {
        crate::goals::set_task_goals_in_transaction(
            &transaction,
            &crate::goals::SetGoalLinksInput {
                request_id: None,
                target_id: parsed_task_id.to_string(),
                goal_ids: goal_ids.clone(),
                previous_goal_ids: None,
            },
            author,
        )?;
    }
    if facts_changed {
        let current_goal_ids = crate::goals::load_task_goal_ids(&transaction, parsed_task_id)?;
        let mut affected: Vec<i64> = previous_goal_ids
            .iter()
            .chain(current_goal_ids.iter())
            .filter_map(|id| id.parse().ok())
            .collect();
        affected.sort_unstable();
        affected.dedup();
        for goal_id in affected {
            crate::goals::bump_goal_for_record_change(
                &transaction,
                goal_id,
                author,
                "record_updated",
                &serde_json::json!({
                    "taskId": parsed_task_id.to_string(),
                    "previousDate": existing.date,
                    "newDate": normalized_task_date,
                    "previousDurationMinutes": existing.time_length,
                    "newDurationMinutes": input.duration_minutes,
                    "previousProjectId": existing.project_id,
                    "newProjectId": project_id.map(|id| id.to_string()),
                }),
            )?;
        }
    }
    let updated = repository::load_task_record_by_id(&transaction, parsed_task_id)?
        .ok_or_else(|| format!("failed to reload updated task id {parsed_task_id}"))?;
    Ok(updated)
}

pub(crate) fn delete_task_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    task_id: i64,
    author: &str,
) -> Result<usize, String> {
    let existing: Option<(String, i64, Option<i64>)> = transaction
        .query_row(
            "SELECT date, time_length, project_id FROM tasks WHERE id=?1",
            [task_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| format!("failed to load task {task_id}: {error}"))?;
    let Some((task_date, duration, project_id)) = existing else {
        return Ok(0);
    };
    let goal_ids = crate::goals::load_task_goal_ids(transaction, task_id)?;
    let deleted_rows = transaction
        .execute("DELETE FROM tasks WHERE id = ?1", [task_id])
        .map_err(|error| format!("failed to delete task {task_id}: {error}"))?;
    for goal_id in goal_ids {
        if let Ok(parsed) = goal_id.parse::<i64>() {
            crate::goals::bump_goal_for_record_change(
                transaction,
                parsed,
                author,
                "record_deleted",
                &serde_json::json!({
                    "taskId": task_id.to_string(),
                    "taskDate": task_date,
                    "durationMinutes": duration,
                    "projectId": project_id.map(|id| id.to_string()),
                }),
            )?;
        }
    }
    Ok(deleted_rows)
}

fn validate_new_task_category_is_assignable(category_id: &str) -> Result<(), String> {
    let tree = crate::categories::load_task_category_tree()?;
    validate_new_category_with_tree(category_id, &tree)
}

fn validate_new_category_with_tree(
    category_id: &str,
    tree: &[crate::categories::TaskCategoryNode],
) -> Result<(), String> {
    if crate::storage::project_capture::get_category_root(tree, category_id).is_none() {
        return Err(format!(
            "category_id '{category_id}' does not exist in the current codificator"
        ));
    }
    if crate::categories::is_legacy_relationship_category_id(&tree, category_id) {
        return Err(
            "legacy relationship categories are read-only history and cannot receive new tasks"
                .to_string(),
        );
    }
    if crate::categories::is_category_archived_for_new_tasks(&tree, category_id) {
        return Err("archived task categories cannot receive new tasks".to_string());
    }
    Ok(())
}

fn validate_update_task_category_is_assignable(
    existing_category_id: &str,
    next_category_id: &str,
) -> Result<(), String> {
    crate::storage::validate_category_id_exists(next_category_id)?;
    let tree = crate::categories::load_task_category_tree()?;
    if crate::categories::is_legacy_relationship_category_id(&tree, next_category_id)
        && existing_category_id != next_category_id
    {
        return Err(
            "legacy relationship categories can only remain on their existing historical task"
                .to_string(),
        );
    }
    if existing_category_id != next_category_id
        && crate::categories::is_category_archived_for_new_tasks(&tree, next_category_id)
    {
        return Err(
            "archived task categories can only remain on their existing historical task"
                .to_string(),
        );
    }
    Ok(())
}

pub fn delete_task_record(task_id: String) -> Result<(), String> {
    let parsed_task_id = crate::storage::parse_optional_i64_id(Some(task_id), "task_id")?
        .ok_or_else(|| "task_id cannot be empty".to_string())?;
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start task delete: {error}"))?;
    let deleted_rows = delete_task_in_transaction(&transaction, parsed_task_id, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit task delete: {error}"))?;
    let _ = deleted_rows;
    Ok(())
}
