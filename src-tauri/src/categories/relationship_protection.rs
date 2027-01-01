use super::TaskCategoryNode;

pub(crate) const RELATIONSHIP_ROOT_CATEGORY_ID: &str = "10036";

pub(crate) fn is_legacy_relationship_category_id(
    tree: &[TaskCategoryNode],
    category_id: &str,
) -> bool {
    find_relationship_root(tree)
        .and_then(|(_, root)| root.children.as_ref())
        .is_some_and(|children| contains_category_id(children, category_id))
}

/// An archived parent also archives every descendant for new task capture.
/// The protected Relationships branch is never mutable through the category
/// editor, so this rule applies only to ordinary category assignment.
pub(crate) fn is_category_archived_for_new_tasks(
    tree: &[TaskCategoryNode],
    category_id: &str,
) -> bool {
    tree.iter()
        .any(|node| category_or_ancestor_is_archived(node, category_id, false))
}

fn category_or_ancestor_is_archived(
    node: &TaskCategoryNode,
    category_id: &str,
    ancestor_is_archived: bool,
) -> bool {
    let is_archived = ancestor_is_archived || node.is_archived_for_new_tasks;

    if node.id == category_id {
        return is_archived;
    }

    node.children.as_deref().is_some_and(|children| {
        children
            .iter()
            .any(|child| category_or_ancestor_is_archived(child, category_id, is_archived))
    })
}

pub(crate) fn validate_relationship_subtree_is_unchanged(
    previous_tree: &[TaskCategoryNode],
    next_tree: &[TaskCategoryNode],
) -> Result<(), String> {
    let previous_root = find_relationship_root(previous_tree);
    let next_root = find_relationship_root(next_tree);

    match (previous_root, next_root) {
        (Some((previous_index, previous_node)), Some((next_index, next_node)))
            if previous_node == next_node
                && root_relative_position_is_unchanged(
                    previous_tree,
                    next_tree,
                    previous_index,
                    next_index,
                ) =>
        {
            Ok(())
        }
        (Some(_), _) => Err(
            "the protected Relationships category subtree cannot be renamed, moved, deleted, or changed"
                .to_string(),
        ),
        (None, Some(_)) => Err(
            "the protected Relationships category root cannot be created through category editing"
                .to_string(),
        ),
        (None, None) => Ok(()),
    }
}

// A new unrelated root may be inserted before Relationships without moving the
// protected branch. Compare its order only against roots that already existed
// in the prior tree; moving Relationships across one of those roots is rejected.
fn root_relative_position_is_unchanged(
    previous_tree: &[TaskCategoryNode],
    next_tree: &[TaskCategoryNode],
    previous_root_index: usize,
    next_root_index: usize,
) -> bool {
    previous_tree
        .iter()
        .enumerate()
        .filter(|(_, node)| node.id != RELATIONSHIP_ROOT_CATEGORY_ID)
        .all(|(previous_index, previous_node)| {
            let Some(next_index) = next_tree
                .iter()
                .position(|node| node.id == previous_node.id)
            else {
                // Removing an unrelated root does not move the protected branch.
                return true;
            };
            (previous_index < previous_root_index) == (next_index < next_root_index)
        })
}

fn find_relationship_root(tree: &[TaskCategoryNode]) -> Option<(usize, &TaskCategoryNode)> {
    tree.iter()
        .enumerate()
        .find(|(_, node)| node.id == RELATIONSHIP_ROOT_CATEGORY_ID)
}

fn contains_category_id(nodes: &[TaskCategoryNode], category_id: &str) -> bool {
    nodes.iter().any(|node| {
        node.id == category_id
            || node
                .children
                .as_ref()
                .is_some_and(|children| contains_category_id(children, category_id))
    })
}
