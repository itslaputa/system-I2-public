mod analytics;
pub mod categories;
pub mod goals;
pub mod import;
pub mod mcp;
pub mod people;
pub mod planning;
mod project_categories;
mod projects;
pub mod relationship_migration;
pub mod relationship_mock;
pub mod relationships;
mod runtime;
pub mod storage;
mod tasks;
#[cfg(test)]
mod test_support;
mod visual_shells;

#[tauri::command]
fn load_task_category_tree() -> Result<Vec<categories::TaskCategoryNode>, String> {
    categories::load_task_category_tree()
}

#[tauri::command]
fn save_task_category_tree(
    tree: Vec<categories::TaskCategoryNode>,
    changed_at: String,
) -> Result<(), String> {
    categories::save_task_category_tree(tree, changed_at)
}

#[tauri::command]
fn load_task_category_change_log() -> Result<Vec<String>, String> {
    categories::load_task_category_change_log()
}

#[tauri::command]
fn load_project_category_list() -> Result<Vec<project_categories::ProjectCategoryNode>, String> {
    project_categories::load_project_category_list()
}

#[tauri::command]
fn save_project_category_list(
    categories: Vec<project_categories::ProjectCategoryNode>,
) -> Result<(), String> {
    project_categories::save_project_category_list(categories)
}

#[tauri::command]
fn load_task_project_list() -> Result<Vec<projects::TaskProjectNode>, String> {
    projects::load_task_project_list()
}

#[tauri::command]
fn load_active_task_project_list() -> Result<Vec<projects::TaskProjectNode>, String> {
    projects::load_active_task_project_list()
}

#[tauri::command]
fn add_task_project(
    input: projects::CreateTaskProjectInput,
) -> Result<projects::TaskProjectNode, String> {
    if input.allowed_category_ids.is_none() {
        return Err("Выбери хотя бы одну основную категорию проекта.".into());
    }
    projects::add_task_project(input)
}

#[tauri::command]
fn set_task_project_allowed_categories(
    project_id: String,
    category_ids: Vec<String>,
) -> Result<(), String> {
    projects::set_task_project_allowed_categories(project_id, category_ids)
}

#[tauri::command]
fn set_task_project_category(
    project_id: String,
    project_category_id: Option<String>,
) -> Result<(), String> {
    projects::set_task_project_category(project_id, project_category_id)
}

#[tauri::command]
fn set_task_project_note(project_id: String, note: Option<String>) -> Result<(), String> {
    projects::set_task_project_note(project_id, note)
}

#[tauri::command]
fn delete_task_project(project_id: String) -> Result<(), String> {
    projects::delete_task_project(project_id)
}

#[tauri::command]
fn close_task_project(project_id: String) -> Result<(), String> {
    projects::close_task_project(project_id)
}

#[tauri::command]
fn reopen_task_project(project_id: String) -> Result<(), String> {
    projects::reopen_task_project(project_id)
}

#[tauri::command]
fn create_task_record(input: tasks::CreateTaskInput) -> Result<tasks::TaskRecord, String> {
    tasks::create_task_record(input)
}

#[tauri::command]
fn load_task_records() -> Result<Vec<tasks::TaskRecord>, String> {
    tasks::load_task_records()
}

#[tauri::command]
fn update_task_record(input: tasks::UpdateTaskInput) -> Result<tasks::TaskRecord, String> {
    tasks::update_task_record(input)
}

#[tauri::command]
fn delete_task_record(task_id: String) -> Result<(), String> {
    tasks::delete_task_record(task_id)
}

#[tauri::command]
fn load_active_relationship_people() -> Result<Vec<tasks::RelationshipPersonOption>, String> {
    relationships::load_active_relationship_people()
}
#[tauri::command]
fn load_active_interaction_types() -> Result<Vec<tasks::InteractionTypeOption>, String> {
    relationships::load_active_interaction_types()
}

#[tauri::command]
fn load_relationship_people_list() -> Result<Vec<people::RelationshipPersonItem>, String> {
    people::load_relationship_people_list()
}

#[tauri::command]
fn add_relationship_person(
    input: people::AddRelationshipPersonInput,
) -> Result<people::RelationshipPersonItem, String> {
    people::add_relationship_person(input)
}

#[tauri::command]
fn update_relationship_person(
    input: people::UpdateRelationshipPersonInput,
) -> Result<people::RelationshipPersonItem, String> {
    people::update_relationship_person(input)
}

#[tauri::command]
fn set_relationship_person_archived(
    input: people::SetRelationshipPersonArchivedInput,
) -> Result<people::RelationshipPersonItem, String> {
    people::set_relationship_person_archived(input)
}

#[tauri::command]
fn delete_relationship_person(input: people::DeleteRelationshipPersonInput) -> Result<(), String> {
    people::delete_relationship_person(input)
}

#[tauri::command]
fn load_relationship_type_list() -> Result<Vec<people::RelationshipTypeItem>, String> {
    people::load_relationship_type_list()
}

#[tauri::command]
fn add_relationship_type(
    input: people::AddRelationshipTypeInput,
) -> Result<people::RelationshipTypeItem, String> {
    people::add_relationship_type(input)
}

#[tauri::command]
fn update_relationship_type(
    input: people::UpdateRelationshipTypeInput,
) -> Result<people::RelationshipTypeItem, String> {
    people::update_relationship_type(input)
}

#[tauri::command]
fn set_relationship_type_archived(
    input: people::SetRelationshipTypeArchivedInput,
) -> Result<people::RelationshipTypeItem, String> {
    people::set_relationship_type_archived(input)
}

#[tauri::command]
fn delete_relationship_type(input: people::DeleteRelationshipTypeInput) -> Result<(), String> {
    people::delete_relationship_type(input)
}

#[tauri::command]
fn load_interaction_type_list() -> Result<Vec<people::RelationshipTypeItem>, String> {
    people::load_interaction_type_list()
}

#[tauri::command]
fn add_interaction_type(
    input: people::AddRelationshipTypeInput,
) -> Result<people::RelationshipTypeItem, String> {
    people::add_interaction_type(input)
}

#[tauri::command]
fn update_interaction_type(
    input: people::UpdateRelationshipTypeInput,
) -> Result<people::RelationshipTypeItem, String> {
    people::update_interaction_type(input)
}

#[tauri::command]
fn load_storage_inspector_snapshot() -> Result<storage::StorageInspectorSnapshot, String> {
    storage::load_storage_inspector_snapshot()
}

#[tauri::command]
fn load_analytics_dashboard(
    input: analytics::AnalyticsDashboardInput,
) -> Result<analytics::AnalyticsDashboardData, String> {
    analytics::load_dashboard(input)
}

#[tauri::command]
fn load_project_time_breakdown(
    input: analytics::TimeBreakdownInput,
) -> Result<analytics::TimeBreakdownReport, String> {
    analytics::load_time_breakdown(input)
}

#[tauri::command]
fn get_runtime_status() -> runtime::RuntimeStatus {
    let mut status = runtime::load_runtime_status();
    if let Err(error) = initialize_runtime_for_startup(&status, storage::init_database) {
        status.is_ready = false;
        status.invalid.push(error);
    }
    status
}

#[tauri::command]
fn attach_existing_runtime_bundle(
    input: runtime::RuntimeBundleFolderInput,
) -> Result<runtime::RuntimeStatus, String> {
    runtime::attach_existing_runtime_bundle(input)
}

#[tauri::command]
fn create_runtime_bundle_in_folder(
    input: runtime::RuntimeBundleFolderInput,
) -> Result<runtime::RuntimeStatus, String> {
    runtime::create_runtime_bundle_in_folder(input)
}

#[tauri::command]
fn create_runtime_bundle_in_app_data_dir() -> Result<runtime::RuntimeStatus, String> {
    runtime::create_runtime_bundle_in_app_data_dir()
}

#[tauri::command]
fn create_runtime_bundle_backup() -> Result<runtime::RuntimeBackupResult, String> {
    runtime::create_runtime_bundle_backup()
}

#[tauri::command]
fn create_runtime_bundle_backup_at_path(
    input: runtime::RuntimeExportFileInput,
) -> Result<runtime::RuntimeBackupResult, String> {
    runtime::create_runtime_bundle_backup_at_path(input)
}

#[tauri::command]
fn export_runtime_excel_to_desktop() -> Result<runtime::RuntimeExcelExportResult, String> {
    runtime::export_runtime_excel_to_desktop()
}

#[tauri::command]
fn export_runtime_excel_to_path(
    input: runtime::RuntimeExportFileInput,
) -> Result<runtime::RuntimeExcelExportResult, String> {
    runtime::export_runtime_excel_to_path(input)
}

#[tauri::command]
fn load_custom_visual_shells() -> Result<visual_shells::CustomVisualShellLoadResult, String> {
    visual_shells::load_custom_visual_shells()
}

#[tauri::command]
fn open_custom_visual_shells_directory() -> Result<(), String> {
    visual_shells::open_custom_visual_shells_directory()
}

// ---- Planning: goals ----
#[tauri::command]
fn load_planning_goals(
    input: Option<goals::GoalListInput>,
) -> Result<goals::GoalListResult, String> {
    goals::load_goal_list(input.unwrap_or_default())
}

#[tauri::command]
fn load_planning_goal(input: goals::GoalIdInput) -> Result<goals::GoalDetail, String> {
    goals::load_goal(input)
}

#[tauri::command]
fn load_planning_goal_records(
    input: goals::GoalRecordsInput,
) -> Result<goals::GoalRecordPage, String> {
    goals::load_goal_records(input)
}

#[tauri::command]
fn load_planning_goal_history(
    input: goals::GoalHistoryInput,
) -> Result<Vec<goals::GoalHistoryItem>, String> {
    goals::load_goal_history(input)
}

#[tauri::command]
fn load_planning_project_goals(input: goals::ProjectGoalsInput) -> Result<Vec<String>, String> {
    let connection = storage::open_app_database_connection()?;
    let project_id: i64 = input
        .project_id
        .trim()
        .parse()
        .map_err(|_| "invalid project id".to_string())?;
    goals::load_project_goal_ids(&connection, project_id)
}

#[tauri::command]
fn create_planning_goal(input: goals::GoalCreateInput) -> Result<goals::GoalDetail, String> {
    goals::create_goal(input)
}

#[tauri::command]
fn update_planning_goal(input: goals::GoalUpdateInput) -> Result<goals::GoalDetail, String> {
    goals::update_goal(input)
}

#[tauri::command]
fn set_planning_goal_state(input: goals::GoalStateInput) -> Result<goals::GoalDetail, String> {
    goals::set_goal_state(input)
}

#[tauri::command]
fn save_planning_goal_steps(input: goals::StepsSaveInput) -> Result<goals::GoalDetail, String> {
    goals::save_steps(input)
}

#[tauri::command]
fn preview_planning_goal_result(input: goals::ResultAddInput) -> Result<goals::service::ResultPreview, String> {
    goals::service::preview_result(input)
}

#[tauri::command]
fn add_planning_goal_result(input: goals::ResultAddInput) -> Result<goals::GoalDetail, String> {
    goals::add_result(input)
}

#[tauri::command]
fn void_planning_goal_result(input: goals::ResultVoidInput) -> Result<goals::GoalDetail, String> {
    goals::void_result(input)
}

#[tauri::command]
fn set_planning_project_goals(
    input: goals::SetGoalLinksInput,
) -> Result<goals::GoalLinksResult, String> {
    goals::set_project_goals(input)
}

#[tauri::command]
fn set_planning_task_goals(
    input: goals::SetGoalLinksInput,
) -> Result<goals::GoalLinksResult, String> {
    goals::set_task_goals(input)
}

// ---- Planning: periods, progress, reports, comments ----
#[tauri::command]
fn load_planning_periods(
    input: Option<planning::PeriodListInput>,
) -> Result<Vec<planning::PlanningPeriodSummary>, String> {
    planning::list_periods(input.unwrap_or_default())
}

#[tauri::command]
fn load_planning_period(
    input: planning::PeriodIdInput,
) -> Result<planning::PlanningPeriodDetail, String> {
    planning::load_period(input)
}

#[tauri::command]
fn create_planning_period(
    input: planning::PeriodCreateInput,
) -> Result<planning::PlanningPeriodDetail, String> {
    planning::create_period(input)
}

#[tauri::command]
fn update_planning_period(
    input: planning::PeriodUpdateInput,
) -> Result<planning::PlanningPeriodDetail, String> {
    planning::update_period(input)
}

#[tauri::command]
fn archive_planning_period(
    input: planning::PeriodArchiveInput,
) -> Result<planning::PlanningPeriodDetail, String> {
    planning::archive_period(input)
}

#[tauri::command]
fn load_planning_progress(input: planning::ProgressInput) -> Result<serde_json::Value, String> {
    planning::load_progress(input)
}

#[tauri::command]
fn load_planning_progress_records(
    input: planning::ProgressRecordsInput,
) -> Result<serde_json::Value, String> {
    planning::load_progress_records(input)
}

#[tauri::command]
fn load_planning_report(input: planning::ReportInput) -> Result<planning::ReportDocument, String> {
    planning::load_report(input)
}

#[tauri::command]
fn load_planning_report_versions(
    input: planning::PeriodIdInput,
) -> Result<Vec<planning::ReportVersionSummary>, String> {
    planning::list_report_versions(input)
}

#[tauri::command]
fn save_planning_report_draft(
    input: planning::ReportDraftSaveInput,
) -> Result<planning::ReportDraft, String> {
    planning::save_report_draft(input)
}

#[tauri::command]
fn finalize_planning_report(
    input: planning::ReportFinalizeInput,
) -> Result<planning::ReportDocument, String> {
    planning::finalize_report(input)
}

#[tauri::command]
fn reopen_planning_report(
    input: planning::ReportReopenInput,
) -> Result<planning::PlanningPeriodDetail, String> {
    planning::reopen_report(input)
}

#[tauri::command]
fn load_planning_comments(
    input: planning::CommentListInput,
) -> Result<Vec<planning::CommentItem>, String> {
    planning::load_comments(input)
}

#[tauri::command]
fn add_planning_comment(input: planning::CommentAddInput) -> Result<planning::CommentItem, String> {
    planning::add_comment(input)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            mcp::mcp_connection_info,
            get_runtime_status,
            runtime::recovery::list_backups,
            runtime::recovery::save_backup,
            runtime::recovery::restore_backup,
            attach_existing_runtime_bundle,
            create_runtime_bundle_in_folder,
            create_runtime_bundle_in_app_data_dir,
            create_runtime_bundle_backup,
            create_runtime_bundle_backup_at_path,
            export_runtime_excel_to_desktop,
            export_runtime_excel_to_path,
            load_custom_visual_shells,
            open_custom_visual_shells_directory,
            load_task_category_tree,
            save_task_category_tree,
            load_task_category_change_log,
            load_project_category_list,
            save_project_category_list,
            load_task_project_list,
            load_active_task_project_list,
            add_task_project,
            set_task_project_allowed_categories,
            set_task_project_category,
            set_task_project_note,
            delete_task_project,
            close_task_project,
            reopen_task_project,
            create_task_record,
            load_task_records,
            update_task_record,
            delete_task_record,
            load_active_relationship_people,
            load_active_interaction_types,
            load_relationship_people_list,
            add_relationship_person,
            update_relationship_person,
            set_relationship_person_archived,
            delete_relationship_person,
            load_relationship_type_list,
            add_relationship_type,
            update_relationship_type,
            set_relationship_type_archived,
            delete_relationship_type,
            load_interaction_type_list,
            add_interaction_type,
            update_interaction_type,
            load_storage_inspector_snapshot,
            load_analytics_dashboard,
            load_project_time_breakdown,
            load_planning_goals,
            load_planning_goal,
            load_planning_goal_records,
            load_planning_goal_history,
            load_planning_project_goals,
            create_planning_goal,
            update_planning_goal,
            set_planning_goal_state,
            save_planning_goal_steps,
            preview_planning_goal_result,
            add_planning_goal_result,
            void_planning_goal_result,
            set_planning_project_goals,
            set_planning_task_goals,
            load_planning_periods,
            load_planning_period,
            create_planning_period,
            update_planning_period,
            archive_planning_period,
            load_planning_progress,
            load_planning_progress_records,
            load_planning_report,
            load_planning_report_versions,
            save_planning_report_draft,
            finalize_planning_report,
            reopen_planning_report,
            load_planning_comments,
            add_planning_comment
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn initialize_runtime_for_startup(
    runtime_status: &runtime::RuntimeStatus,
    initialize_database: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if runtime_status.is_ready {
        initialize_database()
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    fn ready_runtime_status() -> runtime::RuntimeStatus {
        runtime::RuntimeStatus {
            is_ready: true,
            bundle_dir: Some("/tmp/system-i2-test".to_string()),
            source: runtime::RuntimeStatusSource::UserConfig,
            missing: vec![],
            invalid: vec![],
            details: vec![],
        }
    }

    #[test]
    fn schema_failure_prevents_ready_runtime_from_starting() {
        let error = initialize_runtime_for_startup(&ready_runtime_status(), || {
            Err("schema migration failed".to_string())
        })
        .expect_err("ready runtime must not continue after schema initialization failure");

        assert_eq!(error, "schema migration failed");
    }

    #[test]
    fn missing_runtime_does_not_attempt_database_initialization() {
        let status = runtime::RuntimeStatus {
            is_ready: false,
            bundle_dir: None,
            source: runtime::RuntimeStatusSource::None,
            missing: vec!["tasks.sqlite3".to_string()],
            invalid: vec![],
            details: vec![],
        };
        let result = initialize_runtime_for_startup(&status, || {
            Err("database initialization should not run".to_string())
        });

        assert!(result.is_ok());
    }
}
