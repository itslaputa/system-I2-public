use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use std::{collections::BTreeMap, path::Path};

use crate::categories::TaskCategoryNode;

use super::runtime_bundle_paths::{CATEGORY_TREE_FILE_NAME, PROJECT_CATEGORY_LIST_FILE_NAME};

pub(crate) const ROUTINE_CATEGORY_ID: &str = "10053";
const PROJECT_CAPTURE_SCHEMA_VERSION: i64 = 1;

pub(super) fn migrate_project_capture(
    connection: &Connection,
    database_path: &Path,
) -> Result<(), String> {
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(migration_error)?;
    let version = transaction
        .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
        .map_err(migration_error)?;
    if version >= PROJECT_CAPTURE_SCHEMA_VERSION {
        return Ok(());
    }

    transaction.execute_batch("
        CREATE TABLE project_allowed_categories (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            category_id TEXT NOT NULL,
            PRIMARY KEY (project_id, category_id)
        );
        CREATE INDEX idx_project_allowed_category ON project_allowed_categories(category_id, project_id);
        CREATE TABLE task_project_context (
            task_id INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE,
            project_type_id TEXT NOT NULL,
            action_id TEXT NULL,
            recorded_at_capture INTEGER NOT NULL CHECK (recorded_at_capture IN (0, 1))
        );
        CREATE INDEX idx_task_project_context_type_action ON task_project_context(project_type_id, action_id);
    ").map_err(migration_error)?;

    let tree_path = database_path.with_file_name(CATEGORY_TREE_FILE_NAME);
    if tree_path.is_file() {
        super::ensure_dev_path_is_outside_release(&tree_path)?;
        let tree = crate::categories::load_task_category_tree_from_path(
            tree_path
                .to_str()
                .ok_or("task category path is not UTF-8")?,
        )?;
        migrate_allowed_categories(&transaction, &tree)?;
    }

    let types_path = database_path.with_file_name(PROJECT_CATEGORY_LIST_FILE_NAME);
    if types_path.is_file() {
        super::ensure_dev_path_is_outside_release(&types_path)?;
        let types = crate::project_categories::read_project_category_list_from_path(
            types_path
                .to_str()
                .ok_or("project type path is not UTF-8")?,
        )?;
        let mut insert = transaction
            .prepare(
                "
            INSERT INTO task_project_context (task_id, project_type_id, recorded_at_capture)
            SELECT tasks.id, projects.project_category_id, 0
            FROM tasks JOIN projects ON projects.id = tasks.project_id
            WHERE projects.project_category_id = ?1
        ",
            )
            .map_err(migration_error)?;
        for project_type in types {
            insert.execute([project_type.id]).map_err(migration_error)?;
        }
    }

    transaction
        .pragma_update(None, "user_version", PROJECT_CAPTURE_SCHEMA_VERSION)
        .map_err(migration_error)?;
    transaction.commit().map_err(migration_error)
}

fn migrate_allowed_categories(
    connection: &Connection,
    tree: &[TaskCategoryNode],
) -> Result<(), String> {
    let mut root_for_category = BTreeMap::new();
    for root in tree.iter().filter(|root| root_allows_projects(root)) {
        collect_root_categories(root, &root.id, &mut root_for_category);
    }
    let mut query = connection
        .prepare(
            "
        SELECT DISTINCT project_id, category_id FROM tasks WHERE project_id IS NOT NULL
    ",
        )
        .map_err(migration_error)?;
    let mut insert = connection
        .prepare(
            "
        INSERT OR IGNORE INTO project_allowed_categories (project_id, category_id) VALUES (?1, ?2)
    ",
        )
        .map_err(migration_error)?;

    let existing = query
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(migration_error)?;
    for pair in existing {
        let (project_id, category_id) = pair.map_err(migration_error)?;
        if let Some(root) = root_for_category.get(category_id.as_str()) {
            insert
                .execute(params![project_id, root])
                .map_err(migration_error)?;
        }
    }
    Ok(())
}

fn collect_root_categories<'a>(
    node: &'a TaskCategoryNode,
    root_id: &'a str,
    index: &mut BTreeMap<&'a str, &'a str>,
) {
    index.insert(&node.id, root_id);
    if let Some(children) = &node.children {
        for child in children {
            collect_root_categories(child, root_id, index);
        }
    }
}

pub(crate) fn root_allows_projects(root: &TaskCategoryNode) -> bool {
    root.id != ROUTINE_CATEGORY_ID
        && root.id != crate::relationships::CATEGORY_ID
        && !root.is_archived_for_new_tasks
}

pub(crate) fn get_category_root<'a>(
    tree: &'a [TaskCategoryNode],
    category_id: &str,
) -> Option<&'a TaskCategoryNode> {
    tree.iter()
        .find(|root| contains_category(root, category_id))
}

fn contains_category(node: &TaskCategoryNode, id: &str) -> bool {
    node.id == id
        || node
            .children
            .as_deref()
            .is_some_and(|children| children.iter().any(|child| contains_category(child, id)))
}

fn migration_error(error: rusqlite::Error) -> String {
    format!("failed to migrate project capture: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;
    use std::fs;

    #[test]
    fn migrates_existing_projects_without_moving_or_retyping_past_tasks() {
        let fixture = test_support::unique_temp_dir("project-capture-migration");
        let database = fixture.join("tasks.sqlite3");
        test_support::seed_minimal_category_file(&fixture.join(CATEGORY_TREE_FILE_NAME));
        test_support::seed_minimal_project_category_file(
            &fixture.join(PROJECT_CATEGORY_LIST_FILE_NAME),
        );
        let connection = Connection::open(&database).unwrap();
        connection.execute_batch(
            "CREATE TABLE projects (id INTEGER PRIMARY KEY, project_category_id TEXT);
             CREATE TABLE tasks (id INTEGER PRIMARY KEY, category_id TEXT, project_id INTEGER, time_length INTEGER);
             INSERT INTO projects VALUES (1, 'film'), (2, 'unknown');
             INSERT INTO tasks VALUES (1, 'logic-math', 1, 45), (2, 'mind-reading', 1, 20),
               (3, '10036', 2, 10), (4, '10053', 2, 3);",
        ).unwrap();

        for _ in 0..2 {
            migrate_project_capture(&connection, &database).unwrap();
        }
        let roots: String = connection.query_row(
            "SELECT group_concat(category_id) FROM
             (SELECT category_id FROM project_allowed_categories WHERE project_id = 1 ORDER BY category_id)",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(roots, "logic,mind");
        let (linked, type_id, origin): (i64, String, bool) = connection
            .query_row(
                "SELECT count(*), project_type_id, recorded_at_capture FROM task_project_context",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!((linked, type_id.as_str(), origin), (2, "film", false));
        assert_eq!(
            connection
                .query_row("SELECT sum(time_length) FROM tasks", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            78
        );
        drop(connection);
        test_support::cleanup_dir(&fixture);
    }

    #[test]
    fn invalid_catalog_rolls_back_new_project_tables_and_schema_version() {
        let fixture = test_support::unique_temp_dir("project-capture-migration-rollback");
        let database = fixture.join("tasks.sqlite3");
        fs::write(fixture.join(PROJECT_CATEGORY_LIST_FILE_NAME), "invalid").unwrap();
        let connection = Connection::open(&database).unwrap();
        assert!(migrate_project_capture(&connection, &database).is_err());
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 0);
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('task_project_context', 'project_allowed_categories')",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(count, 0);
        drop(connection);
        test_support::cleanup_dir(&fixture);
    }
}
