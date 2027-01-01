use super::service::load_runtime_status_for_bundle_dir;
use super::{RuntimeBundleFolderInput, RuntimeExportFileInput};
use crate::categories;
use crate::categories::TaskCategoryNode;
use crate::project_categories;
use crate::project_categories::ProjectCategoryNode;
use crate::storage;
use crate::storage::runtime_bundle_paths::{
    CATEGORY_CHANGE_LOG_FILE_NAME, CATEGORY_TREE_FILE_NAME, PROJECT_CATEGORY_LIST_FILE_NAME,
    SQLITE_DB_FILE_NAME,
};
use rusqlite::{
    backup::{Backup, StepResult},
    Connection, DatabaseName,
};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn attach_existing_runtime_bundle(
    input: RuntimeBundleFolderInput,
) -> Result<super::RuntimeStatus, String> {
    let bundle_dir = normalize_bundle_dir(&input.bundle_dir)?;
    storage::ensure_dev_path_is_outside_release(&storage::resolve_user_runtime_config_path()?)?;
    let status = load_runtime_status_for_bundle_dir(
        &bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![format!(
            "validating existing runtime bundle at {}",
            bundle_dir.display()
        )],
    );

    if !status.is_ready {
        return Err(format_runtime_status_error(&status));
    }

    storage::init_database_at_path(&bundle_dir.join(SQLITE_DB_FILE_NAME))?;
    storage::save_user_runtime_config(&bundle_dir)?;
    Ok(load_runtime_status_for_bundle_dir(
        &bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![format!(
            "using user runtime bundle at {}",
            bundle_dir.display()
        )],
    ))
}

pub fn create_runtime_bundle_in_folder(
    input: RuntimeBundleFolderInput,
) -> Result<super::RuntimeStatus, String> {
    let bundle_dir = normalize_bundle_dir(&input.bundle_dir)?;
    create_runtime_bundle_at_dir(&bundle_dir)?;
    storage::save_user_runtime_config(&bundle_dir)?;
    Ok(load_runtime_status_for_bundle_dir(
        &bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![format!(
            "using user runtime bundle at {}",
            bundle_dir.display()
        )],
    ))
}

pub fn create_runtime_bundle_in_app_data_dir() -> Result<super::RuntimeStatus, String> {
    let bundle_dir = storage::resolve_default_runtime_bundle_dir()?;
    create_runtime_bundle_at_dir(&bundle_dir)?;
    storage::save_user_runtime_config(&bundle_dir)?;
    Ok(load_runtime_status_for_bundle_dir(
        &bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![format!(
            "using user runtime bundle at {}",
            bundle_dir.display()
        )],
    ))
}

pub fn create_runtime_bundle_backup() -> Result<super::RuntimeBackupResult, String> {
    let desktop_dir = resolve_desktop_dir()?;
    create_runtime_bundle_backup_to_dir(&desktop_dir)
}

pub fn create_runtime_bundle_backup_at_path(
    input: RuntimeExportFileInput,
) -> Result<super::RuntimeBackupResult, String> {
    let target_path = normalize_export_file_path(&input.target_path, "zip")?;
    create_runtime_bundle_backup_to_path(&target_path)
}

pub fn export_runtime_excel_to_desktop() -> Result<super::RuntimeExcelExportResult, String> {
    let desktop_dir = resolve_desktop_dir()?;
    export_runtime_excel_to_dir(&desktop_dir)
}

pub fn export_runtime_excel_to_path(
    input: RuntimeExportFileInput,
) -> Result<super::RuntimeExcelExportResult, String> {
    let target_path = normalize_export_file_path(&input.target_path, "xlsx")?;
    export_runtime_excel_to_file(&target_path)
}

pub(crate) fn create_runtime_bundle_backup_to_dir(
    backup_parent_dir: &Path,
) -> Result<super::RuntimeBackupResult, String> {
    storage::ensure_dev_path_is_outside_release(backup_parent_dir)?;
    let paths = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
    let status = load_runtime_status_for_bundle_dir(
        &paths.bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![],
    );

    if !status.is_ready {
        return Err(format_runtime_status_error(&status));
    }

    fs::create_dir_all(backup_parent_dir).map_err(|error| {
        format!(
            "failed to create backup target directory {}: {error}",
            backup_parent_dir.display()
        )
    })?;

    let timestamp = current_unix_timestamp()?;
    let backup_file_name = format!("System-I2-runtime-backup-{timestamp}.zip");
    let final_backup_path = backup_parent_dir.join(backup_file_name);

    create_runtime_bundle_backup_to_path(&final_backup_path)
}

fn create_runtime_bundle_backup_to_path(
    final_backup_path: &Path,
) -> Result<super::RuntimeBackupResult, String> {
    storage::ensure_dev_path_is_outside_release(final_backup_path)?;
    let paths = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
    let status = load_runtime_status_for_bundle_dir(
        &paths.bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![],
    );

    if !status.is_ready {
        return Err(format_runtime_status_error(&status));
    }

    let target_dir = final_backup_path.parent().ok_or_else(|| {
        format!(
            "failed to resolve backup target directory for {}",
            final_backup_path.display()
        )
    })?;
    fs::create_dir_all(target_dir).map_err(|error| {
        format!(
            "failed to create backup target directory {}: {error}",
            target_dir.display()
        )
    })?;

    let temp_backup_path = build_temp_sibling_path(final_backup_path, "runtime-backup")?;

    storage::ensure_dev_path_is_outside_release(&temp_backup_path)?;
    if let Err(error) =
        write_runtime_bundle_zip(&paths.bundle_dir, &temp_backup_path, final_backup_path)
    {
        let _ = fs::remove_file(&temp_backup_path);
        return Err(error);
    }

    move_temp_file_to_final(&temp_backup_path, final_backup_path, "runtime backup")?;

    Ok(super::RuntimeBackupResult {
        backup_path: final_backup_path.display().to_string(),
    })
}

pub(crate) fn export_runtime_excel_to_dir(
    export_parent_dir: &Path,
) -> Result<super::RuntimeExcelExportResult, String> {
    storage::ensure_dev_path_is_outside_release(export_parent_dir)?;
    let paths = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
    let status = load_runtime_status_for_bundle_dir(
        &paths.bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![],
    );

    if !status.is_ready {
        return Err(format_runtime_status_error(&status));
    }

    fs::create_dir_all(export_parent_dir).map_err(|error| {
        format!(
            "failed to create Excel export target directory {}: {error}",
            export_parent_dir.display()
        )
    })?;

    let timestamp = current_unix_timestamp()?;
    let export_file_name = format!("System-I2-runtime-export-{timestamp}.xlsx");
    let final_export_path = export_parent_dir.join(export_file_name);

    export_runtime_excel_to_file(&final_export_path)
}

fn export_runtime_excel_to_file(
    final_export_path: &Path,
) -> Result<super::RuntimeExcelExportResult, String> {
    storage::ensure_dev_path_is_outside_release(final_export_path)?;
    let paths = storage::runtime_bundle_paths::load_resolved_runtime_paths()?;
    let status = load_runtime_status_for_bundle_dir(
        &paths.bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![],
    );

    if !status.is_ready {
        return Err(format_runtime_status_error(&status));
    }

    let target_dir = final_export_path.parent().ok_or_else(|| {
        format!(
            "failed to resolve Excel export target directory for {}",
            final_export_path.display()
        )
    })?;
    fs::create_dir_all(target_dir).map_err(|error| {
        format!(
            "failed to create Excel export target directory {}: {error}",
            target_dir.display()
        )
    })?;

    let temp_export_path = build_temp_sibling_path(final_export_path, "runtime-export")?;

    let workbook = build_runtime_excel_workbook()?;
    storage::ensure_dev_path_is_outside_release(&temp_export_path)?;
    if let Err(error) = write_excel_workbook_zip(&workbook, &temp_export_path) {
        let _ = fs::remove_file(&temp_export_path);
        return Err(error);
    }

    move_temp_file_to_final(&temp_export_path, final_export_path, "Excel export")?;

    Ok(super::RuntimeExcelExportResult {
        export_path: final_export_path.display().to_string(),
    })
}

fn normalize_export_file_path(raw_value: &str, extension: &str) -> Result<PathBuf, String> {
    let trimmed = raw_value.trim();
    if trimmed.is_empty() {
        return Err("export target path is empty".to_string());
    }

    let mut path = PathBuf::from(trimmed);
    let expected_extension = extension.trim_start_matches('.');
    let has_expected_extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case(expected_extension))
        .unwrap_or(false);

    if !has_expected_extension {
        path.set_extension(expected_extension);
    }

    Ok(path)
}

fn build_temp_sibling_path(final_path: &Path, label: &str) -> Result<PathBuf, String> {
    static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);
    let parent_dir = final_path.parent().ok_or_else(|| {
        format!(
            "failed to resolve export target directory for {}",
            final_path.display()
        )
    })?;
    let final_file_name = final_path
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("export target file name is empty: {}", final_path.display()))?;

    Ok(parent_dir.join(format!(
        ".{label}.{}.{}.{}.tmp",
        std::process::id(),
        NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed),
        final_file_name
    )))
}

fn move_temp_file_to_final(temp_path: &Path, final_path: &Path, label: &str) -> Result<(), String> {
    match fs::rename(temp_path, final_path) {
        Ok(()) => Ok(()),
        Err(first_error) if final_path.exists() => {
            fs::remove_file(final_path).map_err(|remove_error| {
                let _ = fs::remove_file(temp_path);
                format!(
                    "failed to replace existing {label} at {} after move failed ({first_error}): {remove_error}",
                    final_path.display()
                )
            })?;
            fs::rename(temp_path, final_path).map_err(|second_error| {
                let _ = fs::remove_file(temp_path);
                format!(
                    "failed to move {label} to {} after replacing existing file: {second_error}",
                    final_path.display()
                )
            })
        }
        Err(error) => {
            let _ = fs::remove_file(temp_path);
            Err(format!(
                "failed to move {label} to {}: {error}",
                final_path.display()
            ))
        }
    }
}

fn create_runtime_bundle_at_dir(bundle_dir: &Path) -> Result<(), String> {
    storage::ensure_dev_path_is_outside_release(&storage::resolve_user_runtime_config_path()?)?;
    storage::runtime_bundle_paths::ResolvedRuntimePaths::from_bundle_dir(bundle_dir.to_path_buf())
        .ensure_dev_paths_are_outside_release()?;
    fs::create_dir_all(bundle_dir).map_err(|error| {
        format!(
            "failed to create runtime bundle directory {}: {error}",
            bundle_dir.display()
        )
    })?;

    let sqlite_db_path = bundle_dir.join(SQLITE_DB_FILE_NAME);
    let category_tree_path = bundle_dir.join(CATEGORY_TREE_FILE_NAME);
    let category_change_log_path = bundle_dir.join(CATEGORY_CHANGE_LOG_FILE_NAME);
    let project_category_list_path = bundle_dir.join(PROJECT_CATEGORY_LIST_FILE_NAME);

    reject_existing_bundle_file(&sqlite_db_path)?;
    reject_existing_bundle_file(&category_tree_path)?;
    reject_existing_bundle_file(&category_change_log_path)?;
    reject_existing_bundle_file(&project_category_list_path)?;

    storage::init_database_at_path(&sqlite_db_path)?;
    categories::write_default_task_category_tree(&category_tree_path)?;
    project_categories::write_default_project_category_list(&project_category_list_path)?;
    fs::write(&category_change_log_path, "").map_err(|error| {
        format!(
            "failed to create category change log at {}: {error}",
            category_change_log_path.display()
        )
    })?;

    let status = load_runtime_status_for_bundle_dir(
        bundle_dir,
        super::RuntimeStatusSource::UserConfig,
        vec![format!(
            "created runtime bundle at {}",
            bundle_dir.display()
        )],
    );

    if !status.is_ready {
        return Err(format_runtime_status_error(&status));
    }

    Ok(())
}

fn reject_existing_bundle_file(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err(format!(
            "refusing to create runtime bundle because {} already exists",
            path.display()
        ));
    }

    Ok(())
}

#[derive(Debug, Clone)]
struct ExcelWorkbook {
    sheets: Vec<ExcelSheet>,
}

#[derive(Debug, Clone)]
struct ExcelSheet {
    name: String,
    rows: Vec<Vec<ExcelCell>>,
}

#[derive(Debug, Clone)]
enum ExcelCell {
    Text(String),
    Number(i64),
    Bool(bool),
}

#[derive(Debug, Clone)]
struct TaskExportRow {
    id: String,
    date: String,
    time_length: i64,
    category_id: String,
    task_note: Option<String>,
    project_id: Option<String>,
    project_label: Option<String>,
    project_category_id: Option<String>,
    project_note: Option<String>,
    is_project_closing_task: bool,
    interaction_type_id: Option<String>,
    interaction_type_label: Option<String>,
    recorded_project_type_id: Option<String>,
    project_action_id: Option<String>,
    recorded_at_capture: Option<bool>,
}

#[derive(Debug, Clone)]
struct RelationshipPersonExportRow {
    id: String,
    name: String,
    relationship_type_id: String,
    relationship_type_label: String,
    is_archived: bool,
}

#[derive(Debug, Clone)]
struct RelationshipLookupExportRow {
    id: String,
    label: String,
    is_archived: bool,
}

#[derive(Debug, Clone)]
struct TaskParticipantExportRow {
    task_id: String,
    person_id: String,
    person_name: String,
    relationship_type_id: String,
    relationship_type_label: String,
}

#[derive(Debug, Clone)]
struct ProjectExportRow {
    id: String,
    label: String,
    project_category_id: Option<String>,
    sum_time_length: i64,
    start_date: Option<String>,
    end_date: Option<String>,
    is_done: bool,
    note: Option<String>,
    tasks: Vec<String>,
}

#[derive(Debug, Clone)]
struct CategoryExportRow {
    id: String,
    path: String,
    label: String,
    depth: usize,
    parent_id: Option<String>,
}

fn build_runtime_excel_workbook() -> Result<ExcelWorkbook, String> {
    let mut database = storage::open_app_database_connection()?;
    let category_tree = categories::load_task_category_tree()?;
    let project_categories = project_categories::load_project_category_list()?;
    let category_rows = flatten_category_export_rows(&category_tree);
    let category_paths = category_rows
        .iter()
        .map(|row| (row.id.clone(), row.path.clone()))
        .collect::<BTreeMap<_, _>>();
    let category_labels = category_rows
        .iter()
        .map(|row| (row.id.clone(), row.label.clone()))
        .collect::<BTreeMap<_, _>>();
    let project_category_labels = project_categories
        .iter()
        .map(|category| (category.id.clone(), category.label.clone()))
        .collect::<BTreeMap<_, _>>();
    let project_action_labels = project_categories
        .iter()
        .flat_map(|category| &category.actions)
        .map(|action| (action.id.as_str(), action.label.as_str()))
        .collect::<BTreeMap<_, _>>();
    let connection = database
        .transaction()
        .map_err(|error| format!("failed to start Excel read transaction: {error}"))?;
    let task_rows = load_task_export_rows(&connection)?;
    let project_rows = load_project_export_rows(&connection)?;
    let relationship_people = load_relationship_person_export_rows(&connection)?;
    let relationship_types =
        load_relationship_lookup_export_rows(&connection, "relationship_types")?;
    let interaction_types = load_relationship_lookup_export_rows(&connection, "interaction_types")?;
    let participant_links = load_task_participant_export_rows(&connection)?;
    connection
        .commit()
        .map_err(|error| format!("failed to finish Excel read transaction: {error}"))?;

    Ok(ExcelWorkbook {
        sheets: vec![
            build_tasks_sheet(
                &task_rows,
                &category_paths,
                &category_labels,
                &project_category_labels,
                &project_action_labels,
                &participant_links,
            ),
            build_projects_sheet(&project_rows, &project_category_labels),
            build_task_categories_sheet(&category_rows),
            build_project_categories_sheet(&project_categories),
            build_relationship_people_sheet(&relationship_people),
            build_relationship_lookup_sheet("Relationship Types", &relationship_types),
            build_relationship_lookup_sheet("Interaction Types", &interaction_types),
            build_record_participants_sheet(&participant_links),
        ],
    })
}

fn load_task_export_rows(connection: &Connection) -> Result<Vec<TaskExportRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.date, t.time_length, t.category_id, t.note, t.project_id, p.name,
                    p.project_category_id, p.note, t.is_project_closing_task, t.interaction_type_id,
                    it.label, ctx.project_type_id, ctx.action_id, ctx.recorded_at_capture
             FROM tasks t
             LEFT JOIN projects p ON p.id = t.project_id
             LEFT JOIN interaction_types it ON it.id = t.interaction_type_id
             LEFT JOIN task_project_context ctx ON ctx.task_id = t.id
             ORDER BY t.date ASC, t.id ASC",
        )
        .map_err(|error| format!("failed to prepare Excel task export query: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            Ok(TaskExportRow {
                id: row.get::<_, i64>(0)?.to_string(),
                date: row.get(1)?,
                time_length: row.get(2)?,
                category_id: row.get(3)?,
                task_note: row.get(4)?,
                project_id: row.get::<_, Option<i64>>(5)?.map(|value| value.to_string()),
                project_label: row.get(6)?,
                project_category_id: row.get(7)?,
                project_note: row.get(8)?,
                is_project_closing_task: row.get::<_, i64>(9)? != 0,
                interaction_type_id: row.get(10)?,
                interaction_type_label: row.get(11)?,
                recorded_project_type_id: row.get(12)?,
                project_action_id: row.get(13)?,
                recorded_at_capture: row.get(14)?,
            })
        })
        .map_err(|error| format!("failed to query Excel task export rows: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect Excel task export rows: {error}"))
}

fn load_relationship_person_export_rows(
    connection: &Connection,
) -> Result<Vec<RelationshipPersonExportRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT p.id, p.name, COALESCE(p.relationship_type_id, ''), COALESCE(p.relationship_label, rt.label, ''), p.is_archived
             FROM relationship_people p
             LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id
             ORDER BY p.id ASC",
        )
        .map_err(|error| format!("failed to prepare Excel relationship people query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(RelationshipPersonExportRow {
                id: row.get::<_, i64>(0)?.to_string(),
                name: row.get(1)?,
                relationship_type_id: row.get(2)?,
                relationship_type_label: row.get(3)?,
                is_archived: row.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(|error| format!("failed to query Excel relationship people: {error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect Excel relationship people: {error}"))
}

fn load_relationship_lookup_export_rows(
    connection: &Connection,
    table_name: &str,
) -> Result<Vec<RelationshipLookupExportRow>, String> {
    let sql = format!("SELECT id, label, is_archived FROM {table_name} ORDER BY id ASC");
    let mut statement = connection
        .prepare(&sql)
        .map_err(|error| format!("failed to prepare Excel {table_name} query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(RelationshipLookupExportRow {
                id: row.get(0)?,
                label: row.get(1)?,
                is_archived: row.get::<_, i64>(2)? != 0,
            })
        })
        .map_err(|error| format!("failed to query Excel {table_name}: {error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect Excel {table_name}: {error}"))
}

fn load_task_participant_export_rows(
    connection: &Connection,
) -> Result<Vec<TaskParticipantExportRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT trp.task_id, trp.person_id, p.name, COALESCE(p.relationship_type_id, ''), COALESCE(p.relationship_label, rt.label, '')
             FROM task_relationship_participants trp
             JOIN relationship_people p ON p.id = trp.person_id
             LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id
             ORDER BY trp.task_id ASC, trp.person_id ASC",
        )
        .map_err(|error| format!("failed to prepare Excel participant query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(TaskParticipantExportRow {
                task_id: row.get::<_, i64>(0)?.to_string(),
                person_id: row.get::<_, i64>(1)?.to_string(),
                person_name: row.get(2)?,
                relationship_type_id: row.get(3)?,
                relationship_type_label: row.get(4)?,
            })
        })
        .map_err(|error| format!("failed to query Excel participants: {error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect Excel participants: {error}"))
}

fn load_project_export_rows(connection: &Connection) -> Result<Vec<ProjectExportRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, project_category_id, sum_time_length, start_date, end_date, is_done, note, tasks
             FROM project_with_tasks
             ORDER BY is_done ASC, id ASC",
        )
        .map_err(|error| format!("failed to prepare Excel project export query: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            let tasks_csv = row.get::<_, String>(8)?;
            let tasks = if tasks_csv.trim().is_empty() {
                vec![]
            } else {
                tasks_csv
                    .split(',')
                    .map(str::trim)
                    .filter(|task_id| !task_id.is_empty())
                    .map(ToString::to_string)
                    .collect()
            };

            Ok(ProjectExportRow {
                id: row.get::<_, i64>(0)?.to_string(),
                label: row.get(1)?,
                project_category_id: row.get(2)?,
                sum_time_length: row.get(3)?,
                start_date: row.get(4)?,
                end_date: row.get(5)?,
                is_done: row.get::<_, i64>(6)? != 0,
                note: row.get(7)?,
                tasks,
            })
        })
        .map_err(|error| format!("failed to query Excel project export rows: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect Excel project export rows: {error}"))
}

fn build_tasks_sheet(
    rows: &[TaskExportRow],
    category_paths: &BTreeMap<String, String>,
    category_labels: &BTreeMap<String, String>,
    project_category_labels: &BTreeMap<String, String>,
    project_action_labels: &BTreeMap<&str, &str>,
    participant_links: &[TaskParticipantExportRow],
) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&[
        "task_id",
        "date",
        "duration_minutes",
        "interaction_type_id",
        "interaction_type_label",
        "participant_ids",
        "participant_names",
        "task_category_id",
        "task_category_path",
        "task_category_leaf_label",
        "project_id",
        "project_label",
        "project_type_id",
        "project_type_label",
        "closes_project",
        "task_note",
        "project_note",
        "recorded_project_type_id",
        "recorded_project_type_label",
        "project_action_id",
        "project_action_label",
        "project_context_source",
    ])];

    let mut participants_by_task = BTreeMap::<String, Vec<&TaskParticipantExportRow>>::new();
    for participant in participant_links {
        participants_by_task
            .entry(participant.task_id.clone())
            .or_default()
            .push(participant);
    }

    for row in rows {
        let project_category_label = row
            .project_category_id
            .as_ref()
            .and_then(|category_id| project_category_labels.get(category_id))
            .cloned();
        let participants = participants_by_task.get(&row.id);
        let participant_ids = participants
            .iter()
            .flat_map(|items| items.iter())
            .map(|participant| participant.person_id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let participant_names = participants
            .iter()
            .flat_map(|items| items.iter())
            .map(|participant| participant.person_name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let recorded_type_label = row.recorded_project_type_id.as_deref().map(|id| {
            project_category_labels
                .get(id)
                .map(String::as_str)
                .unwrap_or(id)
        });
        let project_action_label = row
            .project_action_id
            .as_deref()
            .map(|id| project_action_labels.get(id).copied().unwrap_or(id));
        let context_source =
            row.recorded_at_capture
                .map(|captured| if captured { "capture" } else { "migration" });

        sheet_rows.push(vec![
            ExcelCell::Text(row.id.clone()),
            ExcelCell::Text(row.date.clone()),
            ExcelCell::Number(row.time_length),
            optional_text_cell(row.interaction_type_id.as_deref()),
            optional_text_cell(row.interaction_type_label.as_deref()),
            optional_text_cell(Some(&participant_ids)),
            optional_text_cell(Some(&participant_names)),
            ExcelCell::Text(row.category_id.clone()),
            ExcelCell::Text(
                category_paths
                    .get(&row.category_id)
                    .cloned()
                    .unwrap_or_else(|| format!("Unknown category ({})", row.category_id)),
            ),
            ExcelCell::Text(
                category_labels
                    .get(&row.category_id)
                    .cloned()
                    .unwrap_or_else(|| "Unknown category".to_string()),
            ),
            optional_text_cell(row.project_id.as_deref()),
            optional_text_cell(row.project_label.as_deref()),
            optional_text_cell(row.project_category_id.as_deref()),
            optional_text_cell(project_category_label.as_deref()),
            ExcelCell::Bool(row.is_project_closing_task),
            optional_text_cell(row.task_note.as_deref()),
            optional_text_cell(row.project_note.as_deref()),
            optional_text_cell(row.recorded_project_type_id.as_deref()),
            optional_text_cell(recorded_type_label),
            optional_text_cell(row.project_action_id.as_deref()),
            optional_text_cell(project_action_label),
            optional_text_cell(context_source),
        ]);
    }

    ExcelSheet {
        name: "Tasks".to_string(),
        rows: sheet_rows,
    }
}

fn build_relationship_people_sheet(rows: &[RelationshipPersonExportRow]) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&[
        "person_id",
        "name",
        "relationship_type_id",
        "relationship_type_label",
        "status",
    ])];
    for row in rows {
        sheet_rows.push(vec![
            ExcelCell::Text(row.id.clone()),
            ExcelCell::Text(row.name.clone()),
            ExcelCell::Text(row.relationship_type_id.clone()),
            ExcelCell::Text(row.relationship_type_label.clone()),
            ExcelCell::Text(
                if row.is_archived {
                    "archived"
                } else {
                    "active"
                }
                .to_string(),
            ),
        ]);
    }
    ExcelSheet {
        name: "Relationship People".to_string(),
        rows: sheet_rows,
    }
}

fn build_relationship_lookup_sheet(name: &str, rows: &[RelationshipLookupExportRow]) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&["id", "label", "status"])];
    for row in rows {
        sheet_rows.push(vec![
            ExcelCell::Text(row.id.clone()),
            ExcelCell::Text(row.label.clone()),
            ExcelCell::Text(
                if row.is_archived {
                    "archived"
                } else {
                    "active"
                }
                .to_string(),
            ),
        ]);
    }
    ExcelSheet {
        name: name.to_string(),
        rows: sheet_rows,
    }
}

fn build_record_participants_sheet(rows: &[TaskParticipantExportRow]) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&[
        "task_id",
        "person_id",
        "person_name",
        "relationship_type_id",
        "relationship_type_label",
    ])];
    for row in rows {
        sheet_rows.push(vec![
            ExcelCell::Text(row.task_id.clone()),
            ExcelCell::Text(row.person_id.clone()),
            ExcelCell::Text(row.person_name.clone()),
            ExcelCell::Text(row.relationship_type_id.clone()),
            ExcelCell::Text(row.relationship_type_label.clone()),
        ]);
    }
    ExcelSheet {
        name: "Record Participants".to_string(),
        rows: sheet_rows,
    }
}

fn build_projects_sheet(
    rows: &[ProjectExportRow],
    project_category_labels: &BTreeMap<String, String>,
) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&[
        "project_id",
        "project_label",
        "project_type_id",
        "project_type_label",
        "total_minutes",
        "start_date",
        "end_date",
        "status",
        "project_note",
        "task_ids",
    ])];

    for row in rows {
        let project_category_label = row
            .project_category_id
            .as_ref()
            .and_then(|category_id| project_category_labels.get(category_id))
            .cloned();

        sheet_rows.push(vec![
            ExcelCell::Text(row.id.clone()),
            ExcelCell::Text(row.label.clone()),
            optional_text_cell(row.project_category_id.as_deref()),
            optional_text_cell(project_category_label.as_deref()),
            ExcelCell::Number(row.sum_time_length),
            optional_text_cell(row.start_date.as_deref()),
            optional_text_cell(row.end_date.as_deref()),
            ExcelCell::Text(if row.is_done { "done" } else { "active" }.to_string()),
            optional_text_cell(row.note.as_deref()),
            ExcelCell::Text(row.tasks.join(", ")),
        ]);
    }

    ExcelSheet {
        name: "Projects".to_string(),
        rows: sheet_rows,
    }
}

fn build_task_categories_sheet(rows: &[CategoryExportRow]) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&[
        "category_id",
        "category_path",
        "leaf_label",
        "depth",
        "parent_category_id",
    ])];

    for row in rows {
        sheet_rows.push(vec![
            ExcelCell::Text(row.id.clone()),
            ExcelCell::Text(row.path.clone()),
            ExcelCell::Text(row.label.clone()),
            ExcelCell::Number(row.depth as i64),
            optional_text_cell(row.parent_id.as_deref()),
        ]);
    }

    ExcelSheet {
        name: "Task Categories".to_string(),
        rows: sheet_rows,
    }
}

fn build_project_categories_sheet(rows: &[ProjectCategoryNode]) -> ExcelSheet {
    let mut sheet_rows = vec![text_row(&["project_type_id", "label", "order"])];

    for row in rows {
        sheet_rows.push(vec![
            ExcelCell::Text(row.id.clone()),
            ExcelCell::Text(row.label.clone()),
            ExcelCell::Number(row.order as i64),
        ]);
    }

    ExcelSheet {
        name: "Project Types".to_string(),
        rows: sheet_rows,
    }
}

fn flatten_category_export_rows(category_tree: &[TaskCategoryNode]) -> Vec<CategoryExportRow> {
    let mut rows = Vec::new();

    for node in category_tree {
        collect_category_export_rows(node, vec![], None, &mut rows);
    }

    rows
}

fn collect_category_export_rows(
    node: &TaskCategoryNode,
    parent_labels: Vec<String>,
    parent_id: Option<String>,
    rows: &mut Vec<CategoryExportRow>,
) {
    let mut labels = parent_labels;
    labels.push(node.label.clone());
    let path = labels.join(" / ");

    rows.push(CategoryExportRow {
        id: node.id.clone(),
        path,
        label: node.label.clone(),
        depth: labels.len(),
        parent_id,
    });

    if let Some(children) = node.children.as_deref() {
        for child in children {
            collect_category_export_rows(child, labels.clone(), Some(node.id.clone()), rows);
        }
    }
}

fn write_excel_workbook_zip(
    workbook: &ExcelWorkbook,
    temp_export_path: &Path,
) -> Result<(), String> {
    let export_file = fs::File::create(temp_export_path).map_err(|error| {
        format!(
            "failed to create Excel export at {}: {error}",
            temp_export_path.display()
        )
    })?;
    let mut zip_writer = SimpleZipWriter::new(export_file);

    zip_writer.start_file(
        "[Content_Types].xml",
        content_types_xml(workbook).as_bytes(),
    )?;
    zip_writer.start_file("_rels/.rels", root_relationships_xml().as_bytes())?;
    zip_writer.start_file("docProps/app.xml", app_properties_xml(workbook).as_bytes())?;
    zip_writer.start_file("docProps/core.xml", core_properties_xml().as_bytes())?;
    zip_writer.start_file("xl/workbook.xml", workbook_xml(workbook).as_bytes())?;
    zip_writer.start_file(
        "xl/_rels/workbook.xml.rels",
        workbook_relationships_xml(workbook).as_bytes(),
    )?;
    zip_writer.start_file("xl/styles.xml", styles_xml().as_bytes())?;

    for (index, sheet) in workbook.sheets.iter().enumerate() {
        zip_writer.start_file(
            &format!("xl/worksheets/sheet{}.xml", index + 1),
            worksheet_xml(sheet).as_bytes(),
        )?;
    }

    zip_writer
        .finish()
        .map_err(|error| format!("failed to finalize Excel export zip: {error}"))
}

fn content_types_xml(workbook: &ExcelWorkbook) -> String {
    let mut overrides = String::new();

    for sheet_index in 1..=workbook.sheets.len() {
        overrides.push_str(&format!(
            r#"<Override PartName="/xl/worksheets/sheet{sheet_index}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        ));
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>{overrides}<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/></Types>"#
    )
}

fn root_relationships_xml() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#.to_string()
}

fn workbook_xml(workbook: &ExcelWorkbook) -> String {
    let mut sheets = String::new();

    for (index, sheet) in workbook.sheets.iter().enumerate() {
        let sheet_id = index + 1;
        sheets.push_str(&format!(
            r#"<sheet name="{}" sheetId="{sheet_id}" r:id="rId{sheet_id}"/>"#,
            xml_escape(&sheet.name)
        ));
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{sheets}</sheets></workbook>"#
    )
}

fn workbook_relationships_xml(workbook: &ExcelWorkbook) -> String {
    let mut relationships = String::new();

    for sheet_index in 1..=workbook.sheets.len() {
        relationships.push_str(&format!(
            r#"<Relationship Id="rId{sheet_index}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{sheet_index}.xml"/>"#
        ));
    }

    let styles_id = workbook.sheets.len() + 1;
    relationships.push_str(&format!(
        r#"<Relationship Id="rId{styles_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#
    ));

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#
    )
}

fn worksheet_xml(sheet: &ExcelSheet) -> String {
    let mut rows = String::new();

    for (row_index, row) in sheet.rows.iter().enumerate() {
        let excel_row_index = row_index + 1;
        rows.push_str(&format!(r#"<row r="{excel_row_index}">"#));

        for (column_index, cell) in row.iter().enumerate() {
            let reference = format!("{}{}", column_name(column_index), excel_row_index);
            rows.push_str(&cell_xml(&reference, cell));
        }

        rows.push_str("</row>");
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData>{rows}</sheetData></worksheet>"#
    )
}

fn cell_xml(reference: &str, cell: &ExcelCell) -> String {
    match cell {
        ExcelCell::Text(value) => format!(
            r#"<c r="{reference}" t="inlineStr"><is><t>{}</t></is></c>"#,
            xml_escape(value)
        ),
        ExcelCell::Number(value) => {
            format!(r#"<c r="{reference}"><v>{value}</v></c>"#)
        }
        ExcelCell::Bool(value) => {
            let bool_value = if *value { 1 } else { 0 };
            format!(r#"<c r="{reference}" t="b"><v>{bool_value}</v></c>"#)
        }
    }
}

fn styles_xml() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs></styleSheet>"#.to_string()
}

fn app_properties_xml(workbook: &ExcelWorkbook) -> String {
    let heading_pairs = format!(
        r#"<vt:variant><vt:lpstr>Worksheets</vt:lpstr></vt:variant><vt:variant><vt:i4>{}</vt:i4></vt:variant>"#,
        workbook.sheets.len()
    );
    let titles = workbook
        .sheets
        .iter()
        .map(|sheet| format!(r#"<vt:lpstr>{}</vt:lpstr>"#, xml_escape(&sheet.name)))
        .collect::<String>();

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><Application>System-I2</Application><DocSecurity>0</DocSecurity><ScaleCrop>false</ScaleCrop><HeadingPairs><vt:vector size="2" baseType="variant">{heading_pairs}</vt:vector></HeadingPairs><TitlesOfParts><vt:vector size="{}" baseType="lpstr">{titles}</vt:vector></TitlesOfParts></Properties>"#,
        workbook.sheets.len()
    )
}

fn core_properties_xml() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:creator>System-I2</dc:creator><cp:lastModifiedBy>System-I2</cp:lastModifiedBy></cp:coreProperties>"#.to_string()
}

fn text_row(values: &[&str]) -> Vec<ExcelCell> {
    values
        .iter()
        .map(|value| ExcelCell::Text((*value).to_string()))
        .collect()
}

fn optional_text_cell(value: Option<&str>) -> ExcelCell {
    ExcelCell::Text(value.unwrap_or("").to_string())
}

fn column_name(mut column_index: usize) -> String {
    let mut name = String::new();

    loop {
        let remainder = column_index % 26;
        name.insert(0, char::from(b'A' + remainder as u8));

        if column_index < 26 {
            break;
        }

        column_index = (column_index / 26) - 1;
    }

    name
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub(super) fn write_runtime_bundle_zip(
    bundle_dir: &Path,
    temp_backup_path: &Path,
    final_backup_path: &Path,
) -> Result<(), String> {
    let source = storage::open_existing_database(&bundle_dir.join(SQLITE_DB_FILE_NAME))?;
    let mut snapshot = Connection::open_in_memory()
        .map_err(|error| format!("failed to open SQLite backup workspace: {error}"))?;
    let snapshot_result = Backup::new(&source, &mut snapshot)
        .and_then(|backup| backup.step(-1))
        .map_err(|error| format!("failed to snapshot SQLite for backup: {error}"))?;
    if snapshot_result != StepResult::Done {
        return Err("SQLite database is busy. Try creating the backup again.".into());
    }
    let snapshot_contents = snapshot
        .serialize(DatabaseName::Main)
        .map_err(|error| format!("failed to read SQLite backup snapshot: {error}"))?;

    let backup_file = fs::File::create(temp_backup_path).map_err(|error| {
        format!(
            "failed to create runtime backup at {}: {error}",
            temp_backup_path.display()
        )
    })?;
    let mut zip_writer = SimpleZipWriter::new(backup_file);
    let root_name = bundle_dir
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("System-I2-runtime");

    zip_writer.start_file(
        &format!("{root_name}/{SQLITE_DB_FILE_NAME}"),
        &snapshot_contents,
    )?;
    add_dir_to_zip(
        &mut zip_writer,
        bundle_dir,
        bundle_dir,
        root_name,
        temp_backup_path,
        final_backup_path,
    )?;

    zip_writer
        .finish()
        .map_err(|error| format!("failed to finalize runtime backup zip: {error}"))?;

    Ok(())
}

fn add_dir_to_zip(
    zip_writer: &mut SimpleZipWriter<fs::File>,
    bundle_dir: &Path,
    current_dir: &Path,
    root_name: &str,
    temp_backup_path: &Path,
    final_backup_path: &Path,
) -> Result<(), String> {
    let entries = fs::read_dir(current_dir).map_err(|error| {
        format!(
            "failed to read runtime bundle directory {}: {error}",
            current_dir.display()
        )
    })?;

    for entry_result in entries {
        let entry = entry_result.map_err(|error| {
            format!(
                "failed to read runtime bundle directory entry in {}: {error}",
                current_dir.display()
            )
        })?;
        let path = entry.path();

        if path == temp_backup_path || path == final_backup_path {
            continue;
        }
        if current_dir == bundle_dir
            && matches!(
                entry.file_name().to_str(),
                Some(
                    SQLITE_DB_FILE_NAME
                        | "tasks.sqlite3-wal"
                        | "tasks.sqlite3-shm"
                        | "tasks.sqlite3-journal"
                )
            )
        {
            continue;
        }

        let metadata = entry.metadata().map_err(|error| {
            format!(
                "failed to read runtime bundle entry metadata at {}: {error}",
                path.display()
            )
        })?;

        if metadata.is_dir() {
            add_dir_to_zip(
                zip_writer,
                bundle_dir,
                &path,
                root_name,
                temp_backup_path,
                final_backup_path,
            )?;
            continue;
        }

        if metadata.is_file() {
            add_file_to_zip(zip_writer, bundle_dir, &path, root_name)?;
        }
    }

    Ok(())
}

fn add_file_to_zip(
    zip_writer: &mut SimpleZipWriter<fs::File>,
    bundle_dir: &Path,
    path: &Path,
    root_name: &str,
) -> Result<(), String> {
    let relative_path = path.strip_prefix(bundle_dir).map_err(|error| {
        format!(
            "failed to build relative backup path for {}: {error}",
            path.display()
        )
    })?;
    let zip_path = Path::new(root_name)
        .join(relative_path)
        .to_string_lossy()
        .replace('\\', "/");
    let mut file = fs::File::open(path).map_err(|error| {
        format!(
            "failed to open runtime backup file {}: {error}",
            path.display()
        )
    })?;
    let mut contents = Vec::new();

    file.read_to_end(&mut contents).map_err(|error| {
        format!(
            "failed to read runtime backup file {}: {error}",
            path.display()
        )
    })?;

    zip_writer.start_file(&zip_path, &contents)
}

struct SimpleZipWriter<W: Write + Seek> {
    writer: W,
    entries: Vec<SimpleZipEntry>,
}

struct SimpleZipEntry {
    name: String,
    crc32: u32,
    size: u32,
    local_header_offset: u32,
}

impl<W: Write + Seek> SimpleZipWriter<W> {
    fn new(writer: W) -> Self {
        Self {
            writer,
            entries: vec![],
        }
    }

    fn start_file(&mut self, name: &str, contents: &[u8]) -> Result<(), String> {
        let name_bytes = name.as_bytes();
        let name_length = u16::try_from(name_bytes.len())
            .map_err(|_| format!("runtime backup zip entry name is too long: {name}"))?;
        let size = u32::try_from(contents.len())
            .map_err(|_| format!("runtime backup file is too large for zip32 entry: {name}"))?;
        let local_header_offset = self.current_offset()?;
        let crc32 = calculate_crc32(contents);

        write_u32(&mut self.writer, 0x0403_4b50)?;
        write_u16(&mut self.writer, 20)?;
        write_u16(&mut self.writer, 0)?;
        write_u16(&mut self.writer, 0)?;
        write_u16(&mut self.writer, 0)?;
        write_u16(&mut self.writer, zip_date_1980_01_01())?;
        write_u32(&mut self.writer, crc32)?;
        write_u32(&mut self.writer, size)?;
        write_u32(&mut self.writer, size)?;
        write_u16(&mut self.writer, name_length)?;
        write_u16(&mut self.writer, 0)?;
        self.writer
            .write_all(name_bytes)
            .map_err(|error| format!("failed to write runtime backup zip file name: {error}"))?;
        self.writer
            .write_all(contents)
            .map_err(|error| format!("failed to write runtime backup zip file data: {error}"))?;

        self.entries.push(SimpleZipEntry {
            name: name.to_string(),
            crc32,
            size,
            local_header_offset,
        });

        Ok(())
    }

    fn finish(mut self) -> Result<(), String> {
        let central_directory_offset = self.current_offset()?;
        let entry_count = u16::try_from(self.entries.len())
            .map_err(|_| "runtime backup zip has too many entries".to_string())?;

        for entry in &self.entries {
            let name_bytes = entry.name.as_bytes();
            let name_length = u16::try_from(name_bytes.len()).map_err(|_| {
                format!("runtime backup zip entry name is too long: {}", entry.name)
            })?;

            write_u32(&mut self.writer, 0x0201_4b50)?;
            write_u16(&mut self.writer, 20)?;
            write_u16(&mut self.writer, 20)?;
            write_u16(&mut self.writer, 0)?;
            write_u16(&mut self.writer, 0)?;
            write_u16(&mut self.writer, 0)?;
            write_u16(&mut self.writer, zip_date_1980_01_01())?;
            write_u32(&mut self.writer, entry.crc32)?;
            write_u32(&mut self.writer, entry.size)?;
            write_u32(&mut self.writer, entry.size)?;
            write_u16(&mut self.writer, name_length)?;
            write_u16(&mut self.writer, 0)?;
            write_u16(&mut self.writer, 0)?;
            write_u16(&mut self.writer, 0)?;
            write_u16(&mut self.writer, 0)?;
            write_u32(&mut self.writer, 0)?;
            write_u32(&mut self.writer, entry.local_header_offset)?;
            self.writer.write_all(name_bytes).map_err(|error| {
                format!("failed to write runtime backup central directory file name: {error}")
            })?;
        }

        let central_directory_size = self
            .current_offset()?
            .checked_sub(central_directory_offset)
            .ok_or_else(|| {
                "failed to calculate runtime backup central directory size".to_string()
            })?;

        write_u32(&mut self.writer, 0x0605_4b50)?;
        write_u16(&mut self.writer, 0)?;
        write_u16(&mut self.writer, 0)?;
        write_u16(&mut self.writer, entry_count)?;
        write_u16(&mut self.writer, entry_count)?;
        write_u32(&mut self.writer, central_directory_size)?;
        write_u32(&mut self.writer, central_directory_offset)?;
        write_u16(&mut self.writer, 0)?;
        self.writer
            .flush()
            .map_err(|error| format!("failed to flush runtime backup zip: {error}"))
    }

    fn current_offset(&mut self) -> Result<u32, String> {
        let offset = self
            .writer
            .stream_position()
            .map_err(|error| format!("failed to read runtime backup zip offset: {error}"))?;

        u32::try_from(offset)
            .map_err(|_| "runtime backup zip is too large for zip32 format".to_string())
    }
}

fn write_u16<W: Write>(writer: &mut W, value: u16) -> Result<(), String> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(|error| format!("failed to write runtime backup zip u16: {error}"))
}

fn write_u32<W: Write>(writer: &mut W, value: u32) -> Result<(), String> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(|error| format!("failed to write runtime backup zip u32: {error}"))
}

fn zip_date_1980_01_01() -> u16 {
    (1 << 5) | 1
}

fn calculate_crc32(contents: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;

    for byte in contents {
        crc ^= u32::from(*byte);

        for _ in 0..8 {
            if crc & 1 == 1 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }

    !crc
}

fn current_unix_timestamp() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("failed to build runtime backup timestamp: {error}"))
}

fn resolve_desktop_dir() -> Result<PathBuf, String> {
    dirs::desktop_dir()
        .ok_or_else(|| "failed to resolve system Desktop directory for runtime backup".to_string())
}

fn normalize_bundle_dir(raw_value: &str) -> Result<PathBuf, String> {
    let trimmed = raw_value.trim();
    if trimmed.is_empty() {
        return Err("runtime bundle directory path is empty".to_string());
    }

    Ok(PathBuf::from(trimmed))
}

fn format_runtime_status_error(status: &super::RuntimeStatus) -> String {
    let mut parts = Vec::<String>::new();

    if !status.missing.is_empty() {
        parts.push(format!("missing: {}", status.missing.join(", ")));
    }

    if !status.invalid.is_empty() {
        parts.push(format!("invalid: {}", status.invalid.join(" | ")));
    }

    if parts.is_empty() {
        "runtime bundle is not ready".to_string()
    } else {
        parts.join("; ")
    }
}
