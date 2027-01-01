use super::{ProjectCategoryNode, ProjectTypeAction};
use std::collections::HashSet;

pub(crate) fn normalize_project_category_list(
    categories: &[ProjectCategoryNode],
) -> Result<Vec<ProjectCategoryNode>, String> {
    let mut known_ids = HashSet::<String>::new();
    let mut known_labels = HashSet::<String>::new();
    let mut known_action_ids = HashSet::new();
    let mut ordered_categories = categories.to_vec();
    ordered_categories.sort_by_key(|category| category.order);

    ordered_categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let normalized_id = category.id.trim();
            let normalized_label = category.label.trim();

            if normalized_id.is_empty() {
                return Err(format!(
                    "project category id cannot be empty at index {index}"
                ));
            }

            if normalized_label.is_empty() {
                return Err(format!(
                    "project category label cannot be empty at index {index}"
                ));
            }

            if !known_ids.insert(normalized_id.to_string()) {
                return Err(format!("duplicate project category id '{normalized_id}'"));
            }

            let normalized_label_key = normalized_label.to_lowercase();
            if !known_labels.insert(normalized_label_key) {
                return Err(format!(
                    "duplicate project category label '{normalized_label}'"
                ));
            }

            let mut action_labels = HashSet::new();
            let mut actions = Vec::with_capacity(category.actions.len());
            for action in &category.actions {
                let id = action.id.trim();
                let label = action.label.trim();
                if id.is_empty() || label.is_empty() {
                    return Err("project actions require an id and a label".to_string());
                }
                if !known_action_ids.insert(id.to_string()) {
                    return Err(format!("duplicate action id '{id}'"));
                }
                if !action.is_archived && !action_labels.insert(label.to_lowercase()) {
                    return Err(format!(
                        "duplicate active action label '{label}' for '{normalized_label}'"
                    ));
                }
                actions.push(ProjectTypeAction {
                    id: id.to_string(),
                    label: label.to_string(),
                    is_archived: action.is_archived,
                });
            }

            Ok(ProjectCategoryNode {
                id: normalized_id.to_string(),
                label: normalized_label.to_string(),
                order: index,
                is_archived: category.is_archived,
                actions,
            })
        })
        .collect()
}
