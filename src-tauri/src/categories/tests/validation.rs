#![cfg(test)]

use super::super::io::save_task_category_tree_to_paths;
use super::super::normalize::normalize_category_tree;
use super::TaskCategoryNode;

#[test]
fn rejects_duplicate_category_ids() {
    let category_file_path = crate::test_support::unique_temp_json_path("categories");
    let change_log_path = crate::test_support::unique_temp_log_path("category-change-log");
    let tree = vec![
        TaskCategoryNode {
            id: "logic".to_string(),
            label: "Логика".to_string(),
            is_archived_for_new_tasks: false,
            children: None,
        },
        TaskCategoryNode {
            id: "logic".to_string(),
            label: "Числовые головоломки".to_string(),
            is_archived_for_new_tasks: false,
            children: None,
        },
    ];

    let error = save_task_category_tree_to_paths(
        path_to_str(&category_file_path),
        path_to_str(&change_log_path),
        tree,
        "2026-03-12T12:00:00.000Z",
    )
    .expect_err("expected duplicate ids to be rejected");
    assert_eq!(error, "duplicate category id 'logic'");

    crate::test_support::cleanup_file(&category_file_path);
    crate::test_support::cleanup_file(&change_log_path);
}

#[test]
fn rejects_category_depth_above_five() {
    let category_file_path = crate::test_support::unique_temp_json_path("categories");
    let change_log_path = crate::test_support::unique_temp_log_path("category-change-log");
    let tree = vec![TaskCategoryNode {
        id: "root".to_string(),
        label: "Root".to_string(),
        is_archived_for_new_tasks: false,
        children: Some(vec![TaskCategoryNode {
            id: "level-2".to_string(),
            label: "Level 2".to_string(),
            is_archived_for_new_tasks: false,
            children: Some(vec![TaskCategoryNode {
                id: "level-3".to_string(),
                label: "Level 3".to_string(),
                is_archived_for_new_tasks: false,
                children: Some(vec![TaskCategoryNode {
                    id: "level-4".to_string(),
                    label: "Level 4".to_string(),
                    is_archived_for_new_tasks: false,
                    children: Some(vec![TaskCategoryNode {
                        id: "level-5".to_string(),
                        label: "Level 5".to_string(),
                        is_archived_for_new_tasks: false,
                        children: Some(vec![TaskCategoryNode {
                            id: "level-6".to_string(),
                            label: "Level 6".to_string(),
                            is_archived_for_new_tasks: false,
                            children: None,
                        }]),
                    }]),
                }]),
            }]),
        }]),
    }];

    let error = save_task_category_tree_to_paths(
        path_to_str(&category_file_path),
        path_to_str(&change_log_path),
        tree,
        "2026-03-12T12:00:00.000Z",
    )
    .expect_err("expected depth limit to be enforced");
    assert!(error.contains("category depth exceeds 5"));

    crate::test_support::cleanup_file(&category_file_path);
    crate::test_support::cleanup_file(&change_log_path);
}

#[test]
fn normalizes_trimmed_tree_and_drops_empty_children() {
    let normalized = normalize_category_tree(&[TaskCategoryNode {
        id: " root ".to_string(),
        label: " Деньги ".to_string(),
        is_archived_for_new_tasks: false,
        children: Some(vec![]),
    }])
    .expect("expected tree normalization");

    assert_eq!(normalized.len(), 1);
    assert_eq!(normalized[0].id, "root");
    assert_eq!(normalized[0].label, "Деньги");
    assert!(normalized[0].children.is_none());
}

#[test]
fn rejects_changes_to_the_protected_relationship_subtree() {
    let category_file_path = crate::test_support::unique_temp_json_path("protected-categories");
    let change_log_path = crate::test_support::unique_temp_log_path("protected-category-log");
    let initial = vec![
        TaskCategoryNode {
            id: "logic".to_string(),
            label: "Логика".to_string(),
            is_archived_for_new_tasks: false,
            children: None,
        },
        TaskCategoryNode {
            id: "10036".to_string(),
            label: "Отношения".to_string(),
            is_archived_for_new_tasks: false,
            children: Some(vec![TaskCategoryNode {
                id: "10037".to_string(),
                label: "Старое".to_string(),
                is_archived_for_new_tasks: false,
                children: None,
            }]),
        },
    ];
    std::fs::write(
        &category_file_path,
        format!("{}\n", serde_json::to_string_pretty(&initial).unwrap()),
    )
    .unwrap();

    let mut unrelated_change = initial.clone();
    unrelated_change[0].label = "Мышление".to_string();
    save_task_category_tree_to_paths(
        path_to_str(&category_file_path),
        path_to_str(&change_log_path),
        unrelated_change,
        "2026-03-12T12:01:00.000Z",
    )
    .unwrap();

    let unrelated_root_before_relationships = vec![
        TaskCategoryNode {
            id: "money".to_string(),
            label: "Деньги".to_string(),
            is_archived_for_new_tasks: false,
            children: None,
        },
        initial[0].clone(),
        initial[1].clone(),
    ];
    save_task_category_tree_to_paths(
        path_to_str(&category_file_path),
        path_to_str(&change_log_path),
        unrelated_root_before_relationships,
        "2026-03-12T12:01:30.000Z",
    )
    .unwrap();

    let mut changed_protected = initial;
    changed_protected[1].label = "Переименовано".to_string();
    let error = save_task_category_tree_to_paths(
        path_to_str(&category_file_path),
        path_to_str(&change_log_path),
        changed_protected,
        "2026-03-12T12:02:00.000Z",
    )
    .unwrap_err();
    assert!(error.contains("protected Relationships category subtree"));
    crate::test_support::cleanup_file(&category_file_path);
    crate::test_support::cleanup_file(&change_log_path);
}

fn path_to_str(path: &std::path::Path) -> &str {
    path.to_str().expect("temp file path should be valid utf-8")
}
