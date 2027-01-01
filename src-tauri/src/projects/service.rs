use super::{repository, CreateTaskProjectInput, TaskProjectNode};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

pub fn load_task_project_list() -> Result<Vec<TaskProjectNode>, String> {
    let connection = crate::storage::open_app_database_connection()?;

    repository::load_task_project_list_from_connection(&connection)
}

pub fn load_active_task_project_list() -> Result<Vec<TaskProjectNode>, String> {
    let connection = crate::storage::open_app_database_connection()?;

    repository::load_active_task_project_list_from_connection(&connection)
}

pub fn add_task_project(input: CreateTaskProjectInput) -> Result<TaskProjectNode, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let result = add_task_project_in_transaction(&transaction, input)?;
    transaction.commit().map_err(|e| e.to_string())?;
    Ok(result)
}
pub(crate) fn add_task_project_in_transaction(
    transaction: &Connection,
    input: CreateTaskProjectInput,
) -> Result<TaskProjectNode, String> {
    let normalized_label = crate::storage::normalize_non_empty_text(&input.label, "project name")?;
    let normalized_project_category_id =
        crate::storage::normalize_optional_text(input.project_category_id);

    if let Some(project_category_id) = normalized_project_category_id.as_deref() {
        crate::project_categories::validate_project_category_id_exists(project_category_id)?;
    }
    let allowed = input
        .allowed_category_ids
        .map(validate_allowed_categories)
        .transpose()?;

    let created_project_id = repository::insert_task_project_into_connection(
        &transaction,
        &normalized_label,
        normalized_project_category_id.as_deref(),
    )?;

    if let Some(allowed) = allowed {
        replace_allowed_categories(&transaction, created_project_id, &allowed)?;
    }
    if let Some(goal_ids) = &input.goal_ids {
        let normalized = crate::goals::normalize_goal_id_list(&transaction, goal_ids, &[])?;
        for goal_id in normalized {
            transaction
                .execute(
                    "INSERT INTO project_goals (project_id, goal_id) VALUES (?1, ?2)",
                    params![created_project_id, goal_id],
                )
                .map_err(|error| format!("failed to link project goal: {error}"))?;
        }
    }
    let project =
        repository::load_project_by_id(&transaction, created_project_id)?.ok_or_else(|| {
            format!("failed to reload newly inserted project id {created_project_id}")
        })?;
    Ok(project)
}

pub fn set_task_project_allowed_categories(
    project_id: String,
    category_ids: Vec<String>,
) -> Result<(), String> {
    let parsed_project_id = crate::storage::parse_optional_i64_id(Some(project_id), "project_id")?
        .ok_or_else(|| "project_id cannot be empty".to_string())?;
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let category_ids = validate_allowed_categories(category_ids)?;
    replace_allowed_categories(&transaction, parsed_project_id, &category_ids)?;
    transaction.commit().map_err(|error| error.to_string())
}

fn validate_allowed_categories(mut category_ids: Vec<String>) -> Result<Vec<String>, String> {
    if category_ids.is_empty() {
        return Err("Выбери хотя бы одну основную категорию проекта.".into());
    }
    let tree = crate::categories::load_task_category_tree()?;
    for category_id in &mut category_ids {
        *category_id = category_id.trim().to_string();
        if !tree.iter().any(|node| {
            node.id == *category_id && crate::storage::project_capture::root_allows_projects(node)
        }) {
            return Err(format!("Категория {category_id} недоступна для проектов."));
        }
    }
    category_ids.sort_unstable();
    category_ids.dedup();
    Ok(category_ids)
}

fn replace_allowed_categories(
    connection: &Connection,
    project_id: i64,
    category_ids: &[String],
) -> Result<(), String> {
    connection
        .execute(
            "DELETE FROM project_allowed_categories WHERE project_id = ?1",
            [project_id],
        )
        .map_err(|error| error.to_string())?;
    for category_id in category_ids {
        connection
            .execute(
                "INSERT INTO project_allowed_categories (project_id, category_id) VALUES (?1, ?2)",
                params![project_id, category_id],
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn set_task_project_category(
    project_id: String,
    project_category_id: Option<String>,
) -> Result<(), String> {
    let parsed_project_id = crate::storage::parse_optional_i64_id(Some(project_id), "project_id")?
        .ok_or_else(|| "project_id cannot be empty".to_string())?;
    let normalized_project_category_id =
        crate::storage::normalize_optional_text(project_category_id);

    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    if let Some(category_id) = normalized_project_category_id.as_deref() {
        crate::project_categories::validate_project_category_id_exists(category_id)?;
    }

    crate::project_categories::set_project_category_id(
        &transaction,
        parsed_project_id,
        normalized_project_category_id.as_deref(),
    )?;
    transaction.commit().map_err(|error| error.to_string())
}

pub fn set_task_project_note(project_id: String, note: Option<String>) -> Result<(), String> {
    let parsed_project_id = crate::storage::parse_optional_i64_id(Some(project_id), "project_id")?
        .ok_or_else(|| "project_id cannot be empty".to_string())?;
    let normalized_note = crate::storage::normalize_optional_text(note);
    let connection = crate::storage::open_app_database_connection()?;

    repository::update_task_project_note_in_connection(
        &connection,
        parsed_project_id,
        normalized_note.as_deref(),
    )
}

pub fn delete_task_project(project_id: String) -> Result<(), String> {
    let parsed_project_id = crate::storage::parse_optional_i64_id(Some(project_id), "project_id")?
        .ok_or_else(|| "project_id cannot be empty".to_string())?;
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("failed to start project delete transaction: {error}"))?;

    transaction
        .execute(
            "UPDATE tasks
             SET project_id = NULL,
                 is_project_closing_task = 0
             WHERE project_id = ?1",
            [parsed_project_id],
        )
        .map_err(|error| {
            format!("failed to detach tasks from project {parsed_project_id}: {error}")
        })?;

    let deleted_rows = transaction
        .execute("DELETE FROM projects WHERE id = ?1", [parsed_project_id])
        .map_err(|error| format!("failed to delete project {parsed_project_id}: {error}"))?;

    if deleted_rows == 0 {
        return Err(format!("project id {parsed_project_id} does not exist"));
    }

    transaction
        .commit()
        .map_err(|error| format!("failed to commit project delete transaction: {error}"))?;

    Ok(())
}

pub fn close_task_project(project_id: String) -> Result<(), String> {
    let parsed_project_id = crate::storage::parse_optional_i64_id(Some(project_id), "project_id")?
        .ok_or_else(|| "project_id cannot be empty".to_string())?;
    let connection = crate::storage::open_app_database_connection()?;

    let project_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
            [parsed_project_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("failed to verify project {parsed_project_id}: {error}"))?
        != 0;

    if !project_exists {
        return Err(format!("project id {parsed_project_id} does not exist"));
    }

    let latest_task_id = connection
        .query_row(
            "SELECT id
             FROM tasks
             WHERE project_id = ?1
             ORDER BY date DESC, id DESC
             LIMIT 1",
            [parsed_project_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|error| {
            format!("failed to load latest task for project {parsed_project_id}: {error}")
        })?;

    if let Some(latest_task_id) = latest_task_id {
        connection
            .execute(
                "UPDATE tasks
                 SET is_project_closing_task = CASE
                     WHEN id = ?2 THEN 1
                     ELSE 0
                 END
                 WHERE project_id = ?1",
                [parsed_project_id, latest_task_id],
            )
            .map_err(|error| format!("failed to close project {parsed_project_id}: {error}"))?;
    } else {
        connection
            .execute(
                "UPDATE projects
                 SET is_done = 1
                 WHERE id = ?1",
                [parsed_project_id],
            )
            .map_err(|error| {
                format!("failed to close empty project {parsed_project_id}: {error}")
            })?;
    }

    Ok(())
}

pub fn reopen_task_project(project_id: String) -> Result<(), String> {
    let parsed_project_id = crate::storage::parse_optional_i64_id(Some(project_id), "project_id")?
        .ok_or_else(|| "project_id cannot be empty".to_string())?;
    let connection = crate::storage::open_app_database_connection()?;

    let project_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
            [parsed_project_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("failed to verify project {parsed_project_id}: {error}"))?
        != 0;

    if !project_exists {
        return Err(format!("project id {parsed_project_id} does not exist"));
    }

    connection
        .execute(
            "UPDATE tasks
             SET is_project_closing_task = 0
             WHERE project_id = ?1
               AND is_project_closing_task = 1",
            [parsed_project_id],
        )
        .map_err(|error| format!("failed to reopen project {parsed_project_id}: {error}"))?;

    connection
        .execute(
            "UPDATE projects
             SET is_done = 0,
                 end_date = NULL
             WHERE id = ?1",
            [parsed_project_id],
        )
        .map_err(|error| format!("failed to sync reopened project {parsed_project_id}: {error}"))?;

    Ok(())
}
