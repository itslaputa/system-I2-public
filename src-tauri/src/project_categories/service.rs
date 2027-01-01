use super::ProjectCategoryNode;
use rusqlite::{params, Connection, TransactionBehavior};
use std::path::Path;

pub fn load_project_category_list() -> Result<Vec<ProjectCategoryNode>, String> {
    super::io::load_project_category_list()
}

pub fn save_project_category_list(categories: Vec<ProjectCategoryNode>) -> Result<(), String> {
    let project_category_list_path =
        crate::storage::runtime_bundle_paths::load_project_category_list_path()?;
    let mut connection = crate::storage::open_app_database_connection()?;

    save_project_category_list_to_path(&mut connection, &project_category_list_path, categories)
}

pub(crate) fn validate_project_category_id_exists(category_id: &str) -> Result<(), String> {
    let normalized_category_id =
        crate::storage::normalize_non_empty_text(category_id, "project_category_id")?;
    let categories = load_project_category_list()?;

    if categories
        .iter()
        .any(|category| category.id == normalized_category_id && !category.is_archived)
    {
        return Ok(());
    }

    Err(format!(
        "project_category_id '{normalized_category_id}' does not exist"
    ))
}

pub(crate) fn save_project_category_list_to_path(
    connection: &mut Connection,
    path: &Path,
    categories: Vec<ProjectCategoryNode>,
) -> Result<(), String> {
    let path = path
        .to_str()
        .ok_or_else(|| format!("path '{}' is not valid utf-8", path.display()))?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to lock project types for saving: {error}"))?;
    let previous = super::io::read_project_category_list_from_path(path)?;
    let mut next = super::normalize::normalize_project_category_list(&categories)?;
    for mut old_type in previous {
        if let Some(project_type) = next.iter_mut().find(|category| category.id == old_type.id) {
            for mut old_action in old_type.actions {
                if !project_type
                    .actions
                    .iter()
                    .any(|action| action.id == old_action.id)
                {
                    old_action.is_archived = true;
                    project_type.actions.push(old_action);
                }
            }
        } else {
            old_type.is_archived = true;
            old_type.order = next.len();
            next.push(old_type);
        }
    }
    super::io::save_project_category_list_to_path(path, &next)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to finish project type save: {error}"))
}

pub(crate) fn set_project_category_id(
    connection: &Connection,
    project_id: i64,
    project_category_id: Option<&str>,
) -> Result<(), String> {
    let updated_rows = connection
        .execute(
            "UPDATE projects
             SET project_category_id = ?2
             WHERE id = ?1",
            params![project_id, project_category_id],
        )
        .map_err(|error| {
            format!("failed to update project category for project {project_id}: {error}")
        })?;

    if updated_rows == 0 {
        return Err(format!("project id {project_id} does not exist"));
    }

    Ok(())
}
