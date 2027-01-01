#![cfg(test)]

use super::{
    CreateTaskInput, InteractionTypeOption, RelationshipMetadataUpdate, RelationshipPersonOption,
    TaskRecord, TaskRelationshipMetadata, UpdateTaskInput,
};
use serde_json::json;

#[test]
fn deserializes_create_task_input_from_camel_case_json() {
    let deserialized = serde_json::from_value::<CreateTaskInput>(json!({
        "categoryId": "10061",
        "projectId": "5",
        "taskDate": "2026-03-13",
        "durationMinutes": 35,
        "isProjectClosingTask": false,
        "note": "Demo entry"
    }))
    .expect("expected create task input to deserialize");

    assert_eq!(deserialized.category_id, "10061");
    assert_eq!(deserialized.project_id.as_deref(), Some("5"));
    assert_eq!(deserialized.task_date, "2026-03-13");
    assert_eq!(deserialized.duration_minutes, 35);
    assert!(!deserialized.is_project_closing_task);
    assert_eq!(deserialized.note.as_deref(), Some("Demo entry"));
    assert!(deserialized.relationship.is_none());
}

#[test]
fn deserializes_update_task_input_from_camel_case_json() {
    let deserialized = serde_json::from_value::<UpdateTaskInput>(json!({
        "taskId": "8",
        "categoryId": "10061",
        "projectId": null,
        "taskDate": "2026-03-13",
        "durationMinutes": 80,
        "isProjectClosingTask": false,
        "note": "Corrected session"
    }))
    .expect("expected update task input to deserialize");

    assert_eq!(deserialized.task_id, "8");
    assert_eq!(deserialized.category_id, "10061");
    assert_eq!(deserialized.project_id, None);
    assert_eq!(deserialized.task_date, "2026-03-13");
    assert_eq!(deserialized.duration_minutes, 80);
    assert!(!deserialized.is_project_closing_task);
    assert_eq!(deserialized.note.as_deref(), Some("Corrected session"));
}

#[test]
fn deserializes_tagged_relationship_update_from_camel_case_json() {
    let input = serde_json::from_value::<UpdateTaskInput>(json!({
        "taskId": "8", "categoryId": "10036", "projectId": null,
        "taskDate": "2026-03-13", "durationMinutes": 80,
        "isProjectClosingTask": false, "note": null,
        "relationship": { "action": "set", "interactionTypeId": "walk", "personIds": ["1", "2"] }
    }))
    .expect("expected relationship update to deserialize");
    match input.relationship {
        RelationshipMetadataUpdate::Set {
            interaction_type_id,
            person_ids,
        } => {
            assert_eq!(interaction_type_id, "walk");
            assert_eq!(person_ids, ["1", "2"]);
        }
        _ => panic!("expected set action"),
    }
}

#[test]
fn deserializes_explicit_keep_and_clear_relationship_actions() {
    for (action, is_keep) in [("keep", true), ("clear", false)] {
        let input = serde_json::from_value::<UpdateTaskInput>(json!({
            "taskId": "8", "categoryId": "logic-math", "projectId": null,
            "taskDate": "2026-03-13", "durationMinutes": 80,
            "isProjectClosingTask": false, "note": null,
            "relationship": { "action": action }
        }))
        .expect("expected relationship action to deserialize");
        assert_eq!(
            matches!(input.relationship, RelationshipMetadataUpdate::Keep),
            is_keep
        );
    }
}

#[test]
fn serializes_task_record_using_snake_case_keys() {
    let serialized = serde_json::to_value(TaskRecord {
        created_at: None,
        id: "4".to_string(),
        category_id: "10061".to_string(),
        time_length: 30,
        date: "2026-03-13".to_string(),
        note: Some("Quick sync".to_string()),
        project_id: Some("5".to_string()),
        project_label: Some("system-i2".to_string()),
        project_context: None,
        is_project_closing_task: false,
        relationship: None,
        relationship_integrity_error: None,
        goal_ids: vec![],
    })
    .expect("expected task record to serialize");

    assert_eq!(
        serialized,
        json!({
            "id": "4",
            "category_id": "10061",
            "time_length": 30,
            "created_at": null,
            "date": "2026-03-13",
            "note": "Quick sync",
            "project_id": "5",
            "project_label": "system-i2",
            "is_project_closing_task": false,
            "relationship": null,
            "relationship_integrity_error": null,
            "goalIds": []
        })
    );
}

#[test]
fn serializes_structured_relationship_metadata_with_all_participants() {
    let serialized = serde_json::to_value(TaskRecord {
        created_at: None,
        id: "9".to_string(),
        category_id: "10036".to_string(),
        time_length: 45,
        date: "2026-03-15".to_string(),
        note: None,
        project_id: None,
        project_label: None,
        project_context: None,
        is_project_closing_task: false,
        relationship_integrity_error: None,
        relationship: Some(TaskRelationshipMetadata {
            interaction_type: InteractionTypeOption {
                id: "walk".to_string(),
                label: "Прогулка".to_string(),
            },
            participants: vec![
                RelationshipPersonOption {
                    id: "1".to_string(),
                    name: "Мама".to_string(),
                    relationship_type_id: "family".to_string(),
                    relationship_type_label: "Семья".to_string(),
                },
                RelationshipPersonOption {
                    id: "2".to_string(),
                    name: "Участник А".to_string(),
                    relationship_type_id: "best-friend".to_string(),
                    relationship_type_label: "Лучший друг".to_string(),
                },
            ],
        }),
        goal_ids: vec![],
    })
    .unwrap();
    assert_eq!(serialized["relationship"]["interaction_type"]["id"], "walk");
    assert_eq!(
        serialized["relationship"]["participants"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        serialized["relationship"]["participants"][1]["relationship_type_label"],
        "Лучший друг"
    );
}
