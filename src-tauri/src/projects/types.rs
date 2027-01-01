use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskProjectNode {
    pub id: String,
    pub label: String,
    pub project_category_id: Option<String>,
    pub sum_time_length: i64,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub is_done: bool,
    pub note: Option<String>,
    pub tasks: Vec<String>,
    pub allowed_category_ids: Vec<String>,
    #[serde(rename = "goalIds")]
    pub goal_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskProjectInput {
    pub label: String,
    pub project_category_id: Option<String>,
    #[serde(default)]
    pub allowed_category_ids: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_goal_ids")]
    pub goal_ids: Option<Vec<String>>,
}

fn deserialize_goal_ids<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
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
