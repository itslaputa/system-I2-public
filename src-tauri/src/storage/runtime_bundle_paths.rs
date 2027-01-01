use super::runtime_user_config::load_optional_user_runtime_config;
use std::path::PathBuf;

pub(crate) const SQLITE_DB_FILE_NAME: &str = "tasks.sqlite3";
pub(crate) const CATEGORY_TREE_FILE_NAME: &str = "task_categories.json";
pub(crate) const CATEGORY_CHANGE_LOG_FILE_NAME: &str = "task_category_change_log.log";
pub(crate) const PROJECT_CATEGORY_LIST_FILE_NAME: &str = "project_categories.json";

#[derive(Debug, Clone)]
pub(crate) struct ResolvedRuntimePaths {
    pub bundle_dir: PathBuf,
    pub sqlite_db_path: PathBuf,
    pub category_tree_path: PathBuf,
    pub category_change_log_path: PathBuf,
    pub project_category_list_path: PathBuf,
}

impl ResolvedRuntimePaths {
    pub(crate) fn from_bundle_dir(bundle_dir: PathBuf) -> Self {
        Self {
            sqlite_db_path: bundle_dir.join(SQLITE_DB_FILE_NAME),
            category_tree_path: bundle_dir.join(CATEGORY_TREE_FILE_NAME),
            category_change_log_path: bundle_dir.join(CATEGORY_CHANGE_LOG_FILE_NAME),
            project_category_list_path: bundle_dir.join(PROJECT_CATEGORY_LIST_FILE_NAME),
            bundle_dir,
        }
    }

    pub(crate) fn ensure_dev_paths_are_outside_release(&self) -> Result<(), String> {
        for path in [
            &self.bundle_dir,
            &self.category_tree_path,
            &self.category_change_log_path,
            &self.project_category_list_path,
        ] {
            super::ensure_dev_path_is_outside_release(path)?;
        }
        super::connection::ensure_dev_database_path(&self.sqlite_db_path)
    }
}

pub(crate) fn load_resolved_runtime_paths() -> Result<ResolvedRuntimePaths, String> {
    let Some(user_config) = load_optional_user_runtime_config()? else {
        return Err("runtime bundle is not configured; complete first-run setup".to_string());
    };

    let paths = ResolvedRuntimePaths::from_bundle_dir(PathBuf::from(user_config.bundle_dir.trim()));
    paths.ensure_dev_paths_are_outside_release()?;
    Ok(paths)
}

pub fn load_sqlite_db_path() -> Result<PathBuf, String> {
    Ok(load_resolved_runtime_paths()?.sqlite_db_path)
}

pub fn load_category_tree_path() -> Result<PathBuf, String> {
    Ok(load_resolved_runtime_paths()?.category_tree_path)
}

pub fn load_category_change_log_path() -> Result<PathBuf, String> {
    Ok(load_resolved_runtime_paths()?.category_change_log_path)
}

pub fn load_project_category_list_path() -> Result<PathBuf, String> {
    Ok(load_resolved_runtime_paths()?.project_category_list_path)
}
