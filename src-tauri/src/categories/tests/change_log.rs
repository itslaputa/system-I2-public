#![cfg(test)]

use super::{super::change_log::collect_category_change_log_lines, TaskCategoryNode};

#[test]
fn collects_added_removed_and_renamed_lines_with_normalized_timestamp() {
    let previous_tree = vec![
        TaskCategoryNode {
            id: "10000".to_string(),
            label: "Деньги".to_string(),
            is_archived_for_new_tasks: false,
            children: Some(vec![TaskCategoryNode {
                id: "demo-order".to_string(),
                label: "Заказ".to_string(),
                is_archived_for_new_tasks: false,
                children: None,
            }]),
        },
        TaskCategoryNode {
            id: "10002".to_string(),
            label: "Психика".to_string(),
            is_archived_for_new_tasks: false,
            children: None,
        },
    ];
    let next_tree = vec![TaskCategoryNode {
        id: "10000".to_string(),
        label: "Деньги".to_string(),
        is_archived_for_new_tasks: false,
        children: Some(vec![
            TaskCategoryNode {
                id: "demo-order".to_string(),
                label: "Демо-заказ".to_string(),
                is_archived_for_new_tasks: false,
                children: None,
            },
            TaskCategoryNode {
                id: "demo-estimate".to_string(),
                label: "Демо-смета".to_string(),
                is_archived_for_new_tasks: false,
                children: None,
            },
        ]),
    }];

    let lines = collect_category_change_log_lines(&previous_tree, &next_tree, "   ");

    assert_eq!(
        lines,
        vec![
            "unknown-time | added | Деньги / Демо-смета [demo-estimate]".to_string(),
            "unknown-time | removed | Психика [10002]".to_string(),
            "unknown-time | renamed | Деньги / Заказ -> Деньги / Демо-заказ [demo-order]"
                .to_string(),
        ]
    );
}

#[test]
fn records_archive_and_unarchive_state_changes() {
    let previous = vec![TaskCategoryNode {
        id: "10000".to_string(),
        label: "Деньги".to_string(),
        is_archived_for_new_tasks: false,
        children: None,
    }];
    let archived = vec![TaskCategoryNode {
        id: "10000".to_string(),
        label: "Деньги".to_string(),
        is_archived_for_new_tasks: true,
        children: None,
    }];

    assert_eq!(
        collect_category_change_log_lines(&previous, &archived, "2026-10-08T10:00:00Z"),
        vec!["2026-10-08T10:00:00Z | archived for new tasks | Деньги [10000]"],
    );
    assert_eq!(
        collect_category_change_log_lines(&archived, &previous, "2026-10-08T10:01:00Z"),
        vec!["2026-10-08T10:01:00Z | unarchived for new tasks | Деньги [10000]"],
    );
}
