use super::{create_task_record, update_task_record, CreateTaskInput, UpdateTaskInput};
use crate::{project_categories, projects, storage, test_support};
use std::fs;

#[test]
fn scope_and_actions_are_validated_without_retyping_history() {
    let directory = test_support::unique_temp_dir("project-record-context");
    let database = directory.join("tasks.sqlite3");
    let category_tree = directory.join("task_categories.json");
    let config = directory.join("runtime-bundle.json");
    fs::write(
        &config,
        serde_json::json!({"bundleDir": directory}).to_string(),
    )
    .unwrap();
    test_support::seed_minimal_category_file(&category_tree);
    project_categories::write_default_project_category_list(
        &directory.join("project_categories.json"),
    )
    .unwrap();
    storage::init_database_at_path(&database).unwrap();

    storage::with_test_user_runtime_config_path(&config, || {
        let project = projects::add_task_project(projects::CreateTaskProjectInput {
            label: "Тестовое видео".into(),
            project_category_id: Some("video".into()),
            allowed_category_ids: Some(vec!["logic".into()]),
            goal_ids: None,
        })
        .unwrap();
        assert_eq!(project.allowed_category_ids, ["logic"]);

        let create = |category: &str, action_id: Option<&str>| {
            create_task_record(CreateTaskInput {
                category_id: category.into(),
                project_id: Some(project.id.clone()),
                action_id: action_id.map(str::to_string),
                task_date: "2026-03-10".into(),
                duration_minutes: 45,
                is_project_closing_task: false,
                note: None,
                relationship: None,
                goal_ids: None,
            })
        };
        assert!(create("mind", None).unwrap_err().contains("недоступен"));
        assert!(create("logic", Some("unknown-action")).is_err());
        let saved = create("logic", Some("video-voiceover")).unwrap();
        let context = saved.project_context.as_ref().unwrap();
        assert_eq!(context.project_type_id, "video");
        assert_eq!(context.action_id.as_deref(), Some("video-voiceover"));
        assert!(context.recorded_at_capture);

        let mut types = project_categories::load_project_category_list().unwrap();
        types
            .iter_mut()
            .find(|item| item.id == "video")
            .unwrap()
            .actions
            .retain(|action| action.id != "video-voiceover");
        project_categories::save_project_category_list(types).unwrap();
        assert!(project_categories::load_project_category_list()
            .unwrap()
            .iter()
            .find(|item| item.id == "video")
            .unwrap()
            .actions
            .iter()
            .any(|action| action.id == "video-voiceover" && action.is_archived));
        assert!(create("logic", Some("video-voiceover")).is_err());
        projects::set_task_project_allowed_categories(
            project.id.clone(),
            vec!["logic".into(), "mind".into()],
        )
        .unwrap();
        assert!(create("mind", None).is_ok());
        projects::set_task_project_allowed_categories(project.id.clone(), vec!["mind".into()])
            .unwrap();
        projects::set_task_project_category(project.id.clone(), Some("film".into())).unwrap();

        let edited = update_task_record(UpdateTaskInput {
            task_id: saved.id,
            category_id: "logic".into(),
            project_id: Some(project.id.clone()),
            task_date: "2026-03-10".into(),
            duration_minutes: 45,
            is_project_closing_task: false,
            note: Some("Обновлённая заметка".into()),
            relationship: Default::default(),
            goal_ids: None,
        })
        .unwrap();
        assert_eq!(
            edited.project_context.unwrap().action_id.as_deref(),
            Some("video-voiceover")
        );
        assert_eq!(
            create("mind", None)
                .unwrap()
                .project_context
                .unwrap()
                .project_type_id,
            "film"
        );
        projects::close_task_project(project.id.clone()).unwrap();
        assert!(create("mind", None).unwrap_err().contains("закрыт"));
    });

    test_support::cleanup_dir(&directory);
}
