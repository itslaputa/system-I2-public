use rusqlite::{params, Connection, OptionalExtension};

use super::TaskProjectContext;

pub(super) fn resolve_new_project_context(
    connection: &Connection,
    category_id: &str,
    project_id: Option<i64>,
    action_id: Option<&str>,
) -> Result<Option<TaskProjectContext>, String> {
    let tree = crate::categories::load_task_category_tree()?;
    let has_type = match project_id {
        Some(id) => connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND project_category_id IS NOT NULL)",
            [id], |row| row.get::<_, bool>(0),
        ).map_err(|error| error.to_string())?,
        None => false,
    };
    let types = if has_type {
        crate::project_categories::load_project_category_list()?
    } else {
        Vec::new()
    };
    resolve_project_context_with_catalogs(
        connection,
        category_id,
        project_id,
        action_id,
        &tree,
        &types,
    )
}

pub(super) fn resolve_project_context_with_catalogs(
    connection: &Connection,
    category_id: &str,
    project_id: Option<i64>,
    action_id: Option<&str>,
    tree: &[crate::categories::TaskCategoryNode],
    types: &[crate::project_categories::ProjectCategoryNode],
) -> Result<Option<TaskProjectContext>, String> {
    let action_id = action_id.map(str::trim);
    let Some(project_id) = project_id else {
        return if action_id.is_some() {
            Err("Для действия нужен проект с типом.".into())
        } else {
            Ok(None)
        };
    };
    validate_project_category_with_tree(connection, project_id, category_id, tree)?;
    let project_type_id: Option<String> = connection
        .query_row(
            "SELECT project_category_id FROM projects WHERE id = ?1",
            [project_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if let Some(project_type_id) = project_type_id {
        if let Some(project_type) = types.iter().find(|item| item.id == project_type_id) {
            if action_id.is_some_and(|id| {
                project_type.is_archived
                    || !project_type
                        .actions
                        .iter()
                        .any(|action| action.id == id && !action.is_archived)
            }) {
                return Err("Выбери действующее действие этого типа проекта.".into());
            }
            return Ok(Some(TaskProjectContext {
                project_type_id,
                action_id: action_id.map(str::to_string),
                recorded_at_capture: true,
            }));
        }
    }
    if action_id.is_some() {
        return Err("Для действия нужен проект с типом.".into());
    }
    Ok(None)
}

pub(super) fn validate_project_category(
    connection: &Connection,
    project_id: i64,
    category_id: &str,
) -> Result<(), String> {
    let tree = crate::categories::load_task_category_tree()?;
    validate_project_category_with_tree(connection, project_id, category_id, &tree)
}

fn validate_project_category_with_tree(
    connection: &Connection,
    project_id: i64,
    category_id: &str,
    tree: &[crate::categories::TaskCategoryNode],
) -> Result<(), String> {
    let root = crate::storage::project_capture::get_category_root(tree, category_id)
        .filter(|root| crate::storage::project_capture::root_allows_projects(root))
        .ok_or_else(|| "В этой категории проекты недоступны.".to_string())?;
    let is_done: Option<bool> = connection
        .query_row(
            "SELECT is_done FROM projects WHERE id = ?1",
            [project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    match is_done {
        None => return Err(format!("Проект {project_id} не найден.")),
        Some(true) => return Err("Этот проект закрыт.".into()),
        Some(false) => {}
    }
    let allowed: bool = connection
        .query_row(
            "SELECT EXISTS (
            SELECT 1 FROM project_allowed_categories WHERE project_id = ?1 AND category_id = ?2
        )",
            params![project_id, root.id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !allowed {
        return Err(format!("Проект недоступен в категории «{}».", root.label));
    }
    Ok(())
}

pub(super) fn replace_record_context(
    connection: &Connection,
    task_id: i64,
    context: Option<&TaskProjectContext>,
) -> Result<(), String> {
    if let Some(context) = context {
        connection.execute(
            "INSERT INTO task_project_context (task_id, project_type_id, action_id, recorded_at_capture)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(task_id) DO UPDATE SET project_type_id = excluded.project_type_id,
                 action_id = excluded.action_id, recorded_at_capture = excluded.recorded_at_capture",
            params![task_id, context.project_type_id, context.action_id, context.recorded_at_capture],
        )
    } else {
        connection.execute("DELETE FROM task_project_context WHERE task_id = ?1", [task_id])
    }.map_err(|error| error.to_string())?;
    Ok(())
}
