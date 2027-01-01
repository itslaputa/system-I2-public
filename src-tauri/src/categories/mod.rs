#[cfg(any(debug_assertions, test))]
mod adoption;
mod change_log;
mod io;
mod normalize;
mod relationship_protection;
mod template;
mod types;

#[cfg(debug_assertions)]
pub use adoption::{adopt_unknown_categories, prune_adopted_categories};
pub use io::{load_task_category_change_log, load_task_category_tree, save_task_category_tree};
pub(crate) use io::load_task_category_tree_from_path;
pub(crate) use normalize::normalize_category_tree;
pub(crate) use relationship_protection::{
    is_category_archived_for_new_tasks, is_legacy_relationship_category_id,
    validate_relationship_subtree_is_unchanged,
};
pub(crate) use template::write_default_task_category_tree;
pub use types::TaskCategoryNode;

#[cfg(test)]
mod tests;
