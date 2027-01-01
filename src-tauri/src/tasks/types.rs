use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct InteractionTypeOption {
    pub id: String,
    pub label: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct RelationshipPersonOption {
    pub id: String,
    pub name: String,
    pub relationship_type_id: String,
    pub relationship_type_label: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct TaskRelationshipMetadata {
    pub interaction_type: InteractionTypeOption,
    pub participants: Vec<RelationshipPersonOption>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipMetadataInput {
    pub interaction_type_id: String,
    pub person_ids: Vec<String>,
}
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum RelationshipMetadataUpdate {
    #[default]
    Keep,
    Set {
        #[serde(rename = "interactionTypeId")]
        interaction_type_id: String,
        #[serde(rename = "personIds")]
        person_ids: Vec<String>,
    },
    Clear,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskProjectContext {
    pub project_type_id: String,
    pub action_id: Option<String>,
    pub recorded_at_capture: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskRecord {
    pub id: String,
    pub category_id: String,
    pub time_length: i64,
    pub created_at: Option<String>,
    pub date: String,
    pub note: Option<String>,
    pub project_id: Option<String>,
    pub project_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_context: Option<TaskProjectContext>,
    pub is_project_closing_task: bool,
    pub relationship: Option<TaskRelationshipMetadata>,
    pub relationship_integrity_error: Option<String>,
    #[serde(rename = "goalIds")]
    pub goal_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskInput {
    pub category_id: String,
    pub project_id: Option<String>,
    #[serde(default)]
    pub action_id: Option<String>,
    pub task_date: String,
    pub duration_minutes: i64,
    pub is_project_closing_task: bool,
    pub note: Option<String>,
    #[serde(default)]
    pub relationship: Option<RelationshipMetadataInput>,
    #[serde(default, deserialize_with = "deserialize_goal_ids")]
    pub goal_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskInput {
    pub task_id: String,
    pub category_id: String,
    pub project_id: Option<String>,
    pub task_date: String,
    pub duration_minutes: i64,
    pub is_project_closing_task: bool,
    pub note: Option<String>,
    #[serde(default)]
    pub relationship: RelationshipMetadataUpdate,
    #[serde(default, deserialize_with = "deserialize_goal_ids")]
    pub goal_ids: Option<Vec<String>>,
}

/// Missing field -> None (keep existing links / no links on create).
/// Explicit `null` is rejected; an array is normalized by the service.
pub fn deserialize_goal_ids<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Vec<String>>::deserialize(deserializer)?;
    match value {
        Some(ids) => Ok(Some(ids)),
        None => Err(serde::de::Error::custom(
            "goalIds cannot be null; omit the field to keep links or pass [] to clear",
        )),
    }
}
