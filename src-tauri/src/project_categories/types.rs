use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectCategoryNode {
    pub id: String,
    pub label: String,
    pub order: usize,
    #[serde(
        rename = "isArchived",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub is_archived: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ProjectTypeAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectTypeAction {
    pub id: String,
    pub label: String,
    #[serde(
        rename = "isArchived",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub is_archived: bool,
}
