use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskCategoryNode {
    pub id: String,
    pub label: String,
    #[serde(
        rename = "isArchivedForNewTasks",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub is_archived_for_new_tasks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TaskCategoryNode>>,
}
