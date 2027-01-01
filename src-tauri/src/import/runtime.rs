use crate::storage::{self, runtime_bundle_paths::ResolvedRuntimePaths};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Validated runtime for one local import process, selected by build profile.
pub struct DevImportRuntime {
    bundle_dir: PathBuf,
    sqlite_path: PathBuf,
    category_path: PathBuf,
    project_path: PathBuf,
    log_path: PathBuf,
    runtime_id: String,
}

pub(super) fn validate_read_range(from: &str, to: &str) -> Result<(), String> {
    let start = chrono::NaiveDate::parse_from_str(from, "%Y-%m-%d")
        .map_err(|_| "INVALID_DATE: fromDate must be a valid ISO date")?;
    let end = chrono::NaiveDate::parse_from_str(to, "%Y-%m-%d")
        .map_err(|_| "INVALID_DATE: toDate must be a valid ISO date")?;
    let days = (end - start).num_days();
    if !(0..366).contains(&days) {
        return Err("INVALID_DATE: range must contain 1 to 366 days".into());
    }
    Ok(())
}

impl DevImportRuntime {
    pub fn info(&self) -> Result<serde_json::Value, String> {
        let mut db = self.connect()?;
        let transaction = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
        let categories = std::fs::read(&self.category_path).map_err(|error| error.to_string())?;
        let types = std::fs::read(&self.project_path).map_err(|error| error.to_string())?;
        let revision = super::catalog::catalog_revision(&transaction, &categories, &types)?;
        let zone = iana_time_zone::get_timezone()
            .map_err(|error| format!("RUNTIME_UNAVAILABLE: cannot determine time zone: {error}"))?;
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        transaction.rollback().map_err(|error| error.to_string())?;
        Ok(
            serde_json::json!({"apiVersion":1,"profile": if cfg!(debug_assertions) { "dev" } else { "release" },"runtimeId":self.runtime_id,
            "timeZone":zone,"today":today,"catalogRevision":revision,
            "limits":{"maxBatchRows":100,"maxBatchBytes":1048576,"maxReadDays":366,"maxPageSize":200,"maxDailyMinutes":1440}}),
        )
    }
    pub fn totals(
        &self,
        input: crate::analytics::TimeBreakdownInput,
    ) -> Result<serde_json::Value, String> {
        validate_read_range(&input.from_date, &input.to_date)?;
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
        let tree =
            crate::categories::load_task_category_tree_from_path(path_str(&self.category_path)?)?;
        let types = crate::project_categories::read_project_category_list_from_path(path_str(
            &self.project_path,
        )?)?;
        let result = crate::analytics::build_time_breakdown(&transaction, &tree, &types, &input)?;
        let totals = serde_json::to_value(result.totals).map_err(|error| error.to_string())?;
        transaction
            .rollback()
            .map_err(|error| format!("failed to close totals query: {error}"))?;
        Ok(totals)
    }

    pub fn preview(&self, batch: &super::ImportBatch) -> Result<super::PreparedPlan, String> {
        let mut connection = self.connect()?;
        super::prepare_plan(
            &mut connection,
            batch,
            &self.category_path,
            &self.project_path,
        )
    }

    pub fn commit(
        &self,
        batch: &super::ImportBatch,
        token: &str,
    ) -> Result<super::ImportReceipt, String> {
        let mut connection = self.connect()?;
        super::commit_batch(
            &mut connection,
            batch,
            token,
            &self.category_path,
            &self.project_path,
        )
    }

    pub fn status(&self, batch_id: &str) -> Result<Option<super::ImportReceipt>, String> {
        super::import_status(&self.connect()?, batch_id)
    }

    pub fn open() -> Result<Self, String> {
        let configured = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
        let paths = canonical_paths(&configured)?;
        let connection = storage::open_existing_database(&paths.sqlite_db_path)?;
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| format!("RUNTIME_UNAVAILABLE: cannot read schema: {error}"))?;
        if version != storage::PLANNING_SCHEMA_VERSION {
            return Err(format!(
                "RUNTIME_UNAVAILABLE: expected schema {}, found {version}; open the matching System-I2 application first to migrate the database",
                storage::PLANNING_SCHEMA_VERSION
            ));
        }
        let runtime_id: String = connection
            .query_row(
                "SELECT runtime_id FROM import_runtime WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(|error| format!("RUNTIME_UNAVAILABLE: missing runtime identity: {error}"))?;
        crate::categories::load_task_category_tree_from_path(path_str(&paths.category_tree_path)?)?;
        crate::project_categories::read_project_category_list_from_path(path_str(
            &paths.project_category_list_path,
        )?)?;
        Ok(Self {
            bundle_dir: paths.bundle_dir,
            sqlite_path: paths.sqlite_db_path,
            category_path: paths.category_tree_path,
            project_path: paths.project_category_list_path,
            log_path: paths.category_change_log_path,
            runtime_id,
        })
    }

    pub fn runtime_id(&self) -> &str {
        &self.runtime_id
    }

    /// Rechecking prevents an already running process silently switching to another configured bundle.
    pub fn connect(&self) -> Result<Connection, String> {
        let configured = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
        let paths = canonical_paths(&configured)?;
        if paths.bundle_dir != self.bundle_dir
            || paths.sqlite_db_path != self.sqlite_path
            || paths.category_tree_path != self.category_path
            || paths.project_category_list_path != self.project_path
            || paths.category_change_log_path != self.log_path
        {
            return Err("RUNTIME_UNAVAILABLE: runtime changed; restart the import process".into());
        }
        let connection = storage::open_existing_database(&self.sqlite_path)?;
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| format!("RUNTIME_UNAVAILABLE: cannot read schema: {error}"))?;
        if version != storage::PLANNING_SCHEMA_VERSION {
            return Err(format!(
                "RUNTIME_UNAVAILABLE: expected schema {}, found {version}; open the matching System-I2 application first to migrate the database",
                storage::PLANNING_SCHEMA_VERSION
            ));
        }
        let identity: String = connection
            .query_row(
                "SELECT runtime_id FROM import_runtime WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(|error| {
                format!("RUNTIME_UNAVAILABLE: cannot read runtime identity: {error}")
            })?;
        if identity != self.runtime_id {
            return Err("RUNTIME_UNAVAILABLE: runtime identity changed".into());
        }
        Ok(connection)
    }

    pub fn category_path(&self) -> &Path {
        &self.category_path
    }
    pub fn project_path(&self) -> &Path {
        &self.project_path
    }
}

fn canonical_paths(paths: &ResolvedRuntimePaths) -> Result<ResolvedRuntimePaths, String> {
    paths.ensure_dev_paths_are_outside_release()?;
    let canonical = |path: &Path| {
        path.canonicalize().map_err(|error| {
            format!(
                "RUNTIME_UNAVAILABLE: cannot resolve {}: {error}",
                path.display()
            )
        })
    };
    let result = ResolvedRuntimePaths {
        bundle_dir: canonical(&paths.bundle_dir)?,
        sqlite_db_path: canonical(&paths.sqlite_db_path)?,
        category_tree_path: canonical(&paths.category_tree_path)?,
        category_change_log_path: canonical(&paths.category_change_log_path)?,
        project_category_list_path: canonical(&paths.project_category_list_path)?,
    };
    result.ensure_dev_paths_are_outside_release()?;
    Ok(result)
}

fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| "RUNTIME_UNAVAILABLE: catalog path is not UTF-8".into())
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn opens_existing_dev_schema_and_detects_changed_config_and_identity() {
        let bundle = crate::test_support::unique_temp_dir("import-runtime");
        let second = crate::test_support::unique_temp_dir("import-runtime-second");
        let config = crate::test_support::unique_temp_json_path("import-runtime-config");
        for path in [&bundle, &second] {
            crate::storage::init_database_at_path(&path.join("tasks.sqlite3")).unwrap();
            crate::test_support::seed_minimal_category_file(&path.join("task_categories.json"));
            crate::test_support::seed_minimal_project_category_file(
                &path.join("project_categories.json"),
            );
            fs::write(path.join("task_category_change_log.log"), "").unwrap();
        }
        let set_config = |path: &Path| {
            fs::write(
                &config,
                serde_json::json!({
                    "schemaVersion": 1, "bundleDir": path.to_str().unwrap()
                })
                .to_string(),
            )
            .unwrap()
        };
        set_config(&bundle);
        crate::storage::with_test_user_runtime_config_path(&config, || {
            let runtime = DevImportRuntime::open().unwrap();
            assert_eq!(runtime.runtime_id().len(), 32);
            assert!(runtime.connect().is_ok());
            set_config(&second);
            assert!(runtime.connect().err().unwrap().contains("runtime changed"));
            set_config(&bundle);
            let connection = runtime.connect().unwrap();
            connection
                .execute(
                    "UPDATE import_runtime SET runtime_id='11111111111111111111111111111111'",
                    [],
                )
                .unwrap();
            drop(connection);
            assert!(runtime
                .connect()
                .err()
                .unwrap()
                .contains("identity changed"));
        });
        crate::test_support::cleanup_dir(&bundle);
        crate::test_support::cleanup_dir(&second);
        crate::test_support::cleanup_file(&config);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_protected_symlink_and_absent_database_without_creating_files() {
        use std::os::unix::fs::symlink;
        let root = crate::test_support::unique_temp_dir("import-protected");
        let protected = root.join("release");
        fs::create_dir_all(&protected).unwrap();
        let link = root.join("linked");
        symlink(&protected, &link).unwrap();
        let config = root.join("runtime.json");
        fs::write(
            &config,
            serde_json::json!({
                "schemaVersion":1, "bundleDir": link.to_str().unwrap()
            })
            .to_string(),
        )
        .unwrap();
        crate::storage::with_test_protected_root(&protected, || {
            crate::storage::with_test_user_runtime_config_path(&config, || {
                assert!(DevImportRuntime::open()
                    .err()
                    .unwrap()
                    .contains("protected"));
            });
        });
        assert!(!protected.join("tasks.sqlite3").exists());
        crate::test_support::cleanup_dir(&root);
    }
}
