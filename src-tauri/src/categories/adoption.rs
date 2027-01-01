//! Transparent adoption of unknown task category ids.
//!
//! Dev tool for bundles whose database was copied from another runtime
//! without its `task_categories.json`: category ids referenced by real task
//! rows but missing from the local tree are appended as root-level nodes
//! labeled by their own id. This keeps historical ids in the real category
//! tree; no display names are invented, and the user can rename or
//! reorganize the adopted nodes later in the category editor. The canonical
//! save path is used, so normalization, the protected relationship subtree
//! check, and the change log all apply.

use super::{io, TaskCategoryNode};
use rusqlite::Connection;
use std::collections::BTreeSet;

pub(crate) fn load_distinct_task_category_ids(
    connection: &Connection,
) -> Result<BTreeSet<String>, String> {
    let mut statement = connection
        .prepare("SELECT DISTINCT category_id FROM tasks")
        .map_err(|error| format!("failed to read task category ids: {error}"))?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| format!("failed to read task category ids: {error}"))?;
    rows.collect::<Result<BTreeSet<_>, _>>()
        .map_err(|error| format!("failed to read task category ids: {error}"))
}

pub(crate) fn append_missing_category_nodes(
    tree: &[TaskCategoryNode],
    referenced_ids: &BTreeSet<String>,
) -> Vec<TaskCategoryNode> {
    fn collect_ids(nodes: &[TaskCategoryNode], ids: &mut BTreeSet<String>) {
        for node in nodes {
            ids.insert(node.id.clone());
            collect_ids(node.children.as_deref().unwrap_or(&[]), ids);
        }
    }

    let mut known_ids = BTreeSet::new();
    collect_ids(tree, &mut known_ids);

    referenced_ids
        .difference(&known_ids)
        .map(|id| TaskCategoryNode {
            id: id.clone(),
            label: id.clone(),
            is_archived_for_new_tasks: false,
            children: None,
        })
        .collect()
}

pub(crate) fn adopt_unknown_categories_to_paths(
    category_tree_path: &str,
    change_log_path: &str,
) -> Result<usize, String> {
    let connection = crate::storage::open_app_database_connection()?;
    adopt_unknown_categories_with_connection_to_paths(
        &connection,
        category_tree_path,
        change_log_path,
    )
}

pub(crate) fn adopt_unknown_categories_with_connection_to_paths(
    connection: &Connection,
    category_tree_path: &str,
    change_log_path: &str,
) -> Result<usize, String> {
    let tree = io::load_task_category_tree_from_path(category_tree_path)?;
    let referenced_ids = load_distinct_task_category_ids(connection)?;
    let adopted = append_missing_category_nodes(&tree, &referenced_ids);
    if adopted.is_empty() {
        return Ok(0);
    }

    let adopted_count = adopted.len();
    let mut next_tree = tree;
    next_tree.extend(adopted);
    io::save_task_category_tree_to_paths(
        category_tree_path,
        change_log_path,
        next_tree,
        &iso8601_utc_now(),
    )?;
    Ok(adopted_count)
}

/// Appends missing category ids as transparent root nodes into the active
/// dev bundle. Debug-only like the relationship seeders: production bundles
/// must not silently mutate their category tree. Returns the adopted count.
#[cfg(debug_assertions)]
pub fn adopt_unknown_categories() -> Result<usize, String> {
    let category_tree_path = crate::storage::runtime_bundle_paths::load_category_tree_path()?;
    let change_log_path = crate::storage::runtime_bundle_paths::load_category_change_log_path()?;
    let category_tree_path = category_tree_path
        .to_str()
        .ok_or_else(|| "category tree path is not valid utf-8".to_string())?
        .to_string();
    let change_log_path = change_log_path
        .to_str()
        .ok_or_else(|| "category change log path is not valid utf-8".to_string())?
        .to_string();
    adopt_unknown_categories_to_paths(&category_tree_path, &change_log_path)
}

/// Removes exactly the adopted transparent nodes: root-level nodes whose
/// label equals their id and that have no children. Named and nested nodes —
/// including the protected relationship subtree — are never touched. Task
/// rows keep their category ids. Do not prune categories whose history must
/// remain visible in Analytics.
pub(crate) fn prune_id_labeled_root_nodes_to_paths(
    category_tree_path: &str,
    change_log_path: &str,
) -> Result<usize, String> {
    let tree = io::load_task_category_tree_from_path(category_tree_path)?;
    let (kept, removed): (Vec<TaskCategoryNode>, Vec<TaskCategoryNode>) =
        tree.into_iter().partition(|node| {
            !(node.label == node.id && node.children.as_deref().unwrap_or(&[]).is_empty())
        });

    if removed.is_empty() {
        return Ok(0);
    }

    let removed_count = removed.len();
    io::save_task_category_tree_to_paths(
        category_tree_path,
        change_log_path,
        kept,
        &iso8601_utc_now(),
    )?;
    Ok(removed_count)
}

/// Prunes adopted transparent nodes from the active dev bundle. Debug-only.
#[cfg(debug_assertions)]
pub fn prune_adopted_categories() -> Result<usize, String> {
    let category_tree_path = crate::storage::runtime_bundle_paths::load_category_tree_path()?;
    let change_log_path = crate::storage::runtime_bundle_paths::load_category_change_log_path()?;
    let category_tree_path = category_tree_path
        .to_str()
        .ok_or_else(|| "category tree path is not valid utf-8".to_string())?
        .to_string();
    let change_log_path = change_log_path
        .to_str()
        .ok_or_else(|| "category change log path is not valid utf-8".to_string())?
        .to_string();
    prune_id_labeled_root_nodes_to_paths(&category_tree_path, &change_log_path)
}

/// UTC ISO-8601 timestamp with millisecond precision, matching the
/// `changed_at` format the frontend sends with category tree saves.
fn iso8601_utc_now() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    iso8601_from_unix_millis(millis)
}

fn iso8601_from_unix_millis(millis: u128) -> String {
    let days = (millis / 86_400_000) as i64;
    let (year, month, day) = civil_from_days(days);
    let rem = millis % 86_400_000;
    let hour = rem / 3_600_000;
    let minute = (rem % 3_600_000) / 60_000;
    let second = (rem % 60_000) / 1_000;
    let millisecond = rem % 1_000;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millisecond:03}Z")
}

/// Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, label: &str) -> TaskCategoryNode {
        TaskCategoryNode {
            id: id.to_string(),
            label: label.to_string(),
            is_archived_for_new_tasks: false,
            children: None,
        }
    }

    #[test]
    fn appends_only_missing_ids_as_transparent_root_nodes() {
        let tree = vec![node("10000", "Деньги"), node("10036", "Отношения")];
        let mut referenced = BTreeSet::new();
        referenced.insert("10000".to_string());
        referenced.insert("10064".to_string());
        referenced.insert("10090".to_string());

        let adopted = append_missing_category_nodes(&tree, &referenced);

        assert_eq!(adopted.len(), 2);
        assert_eq!(adopted[0].id, "10064");
        assert_eq!(adopted[0].label, "10064");
        assert!(adopted[0].children.is_none());
        assert_eq!(adopted[1].id, "10090");
        assert_eq!(adopted[1].label, "10090");
    }

    #[test]
    fn returns_empty_plan_when_tree_covers_all_references() {
        let tree = vec![node("10000", "Деньги")];
        let mut referenced = BTreeSet::new();
        referenced.insert("10000".to_string());

        assert!(append_missing_category_nodes(&tree, &referenced).is_empty());
    }

    #[test]
    fn iso8601_conversion_matches_known_timestamps() {
        assert_eq!(iso8601_from_unix_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso8601_from_unix_millis(86_400_000 * 51 + 3_662_001),
            "1970-02-21T01:01:02.001Z"
        );
        // 2026-09-18T20:00:00.000Z
        assert_eq!(
            iso8601_from_unix_millis(1_789_761_600_000),
            "2026-09-18T20:00:00.000Z"
        );
    }

    #[test]
    fn adoption_end_to_end_adds_nodes_logs_and_is_idempotent() {
        let category_file_path = crate::test_support::unique_temp_json_path("adoption");
        let change_log_path = crate::test_support::unique_temp_log_path("adoption-log");
        let database_path = crate::test_support::unique_temp_database_path("adoption");
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

        io::save_task_category_tree_to_paths(
            category_file_path
                .to_str()
                .expect("expected valid category path"),
            change_log_path.to_str().expect("expected valid log path"),
            vec![node("10000", "Деньги")],
            "2026-01-01T00:00:00.000Z",
        )
        .expect("expected initial category save");

        {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            for (id, days) in [("10064", 10), ("10000", 11), ("10090", 12)] {
                connection
                    .execute(
                        "INSERT INTO tasks (category_id, time_length, date) VALUES (?1, 5, ?2)",
                        [id, &format!("2026-09-{days:02}")],
                    )
                    .expect("expected task insert");
            }
        }

        let run = || {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            adopt_unknown_categories_with_connection_to_paths(
                &connection,
                category_file_path
                    .to_str()
                    .expect("expected valid category path"),
                change_log_path.to_str().expect("expected valid log path"),
            )
        };

        assert_eq!(run().expect("expected first adoption"), 2);
        assert_eq!(run().expect("expected idempotent adoption"), 0);

        let tree = io::load_task_category_tree_from_path(
            category_file_path
                .to_str()
                .expect("expected valid category path"),
        )
        .expect("expected tree load after adoption");
        assert_eq!(tree.len(), 3);
        assert_eq!(tree[1].id, "10064");
        assert_eq!(tree[1].label, "10064");
        assert_eq!(tree[2].id, "10090");
        assert_eq!(tree[2].label, "10090");

        let log_lines: Vec<String> =
            std::fs::read_to_string(change_log_path.to_str().expect("expected valid log path"))
                .expect("expected change log read")
                .lines()
                .map(str::to_string)
                .collect();
        assert_eq!(
            log_lines
                .iter()
                .filter(|line| line.contains("added") && line.contains("10064"))
                .count(),
            1,
            "one added line per adopted category"
        );
        assert_eq!(
            log_lines
                .iter()
                .filter(|line| line.contains("added") && line.contains("10090"))
                .count(),
            1,
            "one added line per adopted category"
        );
        assert!(
            !log_lines
                .iter()
                .any(|line| line.contains("removed") || line.contains("renamed")),
            "adoption must not log unrelated tree changes"
        );

        let pruned = prune_id_labeled_root_nodes_to_paths(
            category_file_path
                .to_str()
                .expect("expected valid category path"),
            change_log_path.to_str().expect("expected valid log path"),
        )
        .expect("expected prune after adoption");
        assert_eq!(pruned, 2, "both id-labeled adopted nodes must be pruned");

        let pruned_again = prune_id_labeled_root_nodes_to_paths(
            category_file_path
                .to_str()
                .expect("expected valid category path"),
            change_log_path.to_str().expect("expected valid log path"),
        )
        .expect("expected idempotent prune");
        assert_eq!(pruned_again, 0, "prune must be idempotent");

        let tree_after_prune = io::load_task_category_tree_from_path(
            category_file_path
                .to_str()
                .expect("expected valid category path"),
        )
        .expect("expected tree load after prune");
        assert_eq!(tree_after_prune.len(), 1);
        assert_eq!(tree_after_prune[0].id, "10000");

        let log_after_prune: Vec<String> =
            std::fs::read_to_string(change_log_path.to_str().expect("expected valid log path"))
                .expect("expected change log read")
                .lines()
                .map(str::to_string)
                .collect();
        assert_eq!(
            log_after_prune
                .iter()
                .filter(|line| line.contains("removed") && line.contains("10064"))
                .count(),
            1,
            "one removed line per pruned node"
        );
        assert_eq!(
            log_after_prune
                .iter()
                .filter(|line| line.contains("removed") && line.contains("10090"))
                .count(),
            1,
            "one removed line per pruned node"
        );

        {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            let rows_left: i64 = connection
                .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
                .unwrap();
            assert_eq!(rows_left, 3, "pruning nodes must never touch task rows");
        }

        crate::test_support::cleanup_database_artifacts(&database_path);
        crate::test_support::cleanup_file(&category_file_path);
        crate::test_support::cleanup_file(&change_log_path);
    }

    #[test]
    fn prune_keeps_renamed_and_nested_nodes_across_adopt_prune_cycles() {
        let category_file_path = crate::test_support::unique_temp_json_path("adoption-cycle");
        let change_log_path = crate::test_support::unique_temp_log_path("adoption-cycle-log");
        let database_path = crate::test_support::unique_temp_database_path("adoption-cycle");
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");

        let tree_path = category_file_path.to_str().expect("expected valid path");
        let log_path = change_log_path.to_str().expect("expected valid path");

        // A nested id-labeled child lives under a named root from the start;
        // only root-level id-labeled childless nodes are ever prune targets.
        io::save_task_category_tree_to_paths(
            tree_path,
            log_path,
            vec![
                node("10000", "Деньги"),
                TaskCategoryNode {
                    id: "10050".to_string(),
                    label: "Рутина".to_string(),
                    is_archived_for_new_tasks: false,
                    children: Some(vec![node("10077", "10077")]),
                },
            ],
            "2026-01-01T00:00:00.000Z",
        )
        .expect("expected initial category save");

        {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            for id in ["10064", "10090", "10077"] {
                connection
                    .execute(
                        "INSERT INTO tasks (category_id, time_length, date) VALUES (?1, 5, '2026-09-01')",
                        [id],
                    )
                    .expect("expected task insert");
            }
        }

        let run_adoption = || {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            adopt_unknown_categories_with_connection_to_paths(&connection, tree_path, log_path)
        };
        let run_prune = || prune_id_labeled_root_nodes_to_paths(tree_path, log_path);

        assert_eq!(run_adoption().expect("expected first adoption"), 2);

        // The user renames one adopted node through the canonical save path.
        let tree_before_rename =
            io::load_task_category_tree_from_path(tree_path).expect("expected tree load");
        let renamed_tree = tree_before_rename
            .into_iter()
            .map(|node| {
                if node.id == "10064" {
                    TaskCategoryNode {
                        label: "Импортировано".to_string(),
                        ..node
                    }
                } else {
                    node
                }
            })
            .collect::<Vec<_>>();
        io::save_task_category_tree_to_paths(
            tree_path,
            log_path,
            renamed_tree,
            "2026-01-02T00:00:00.000Z",
        )
        .expect("expected rename save");

        // Prune removes only the still id-labeled adopted node; the renamed
        // node and the nested id-labeled child survive.
        assert_eq!(
            run_prune().expect("expected first prune"),
            1,
            "only the id-labeled adopted node may be pruned"
        );
        assert_eq!(
            run_prune().expect("expected idempotent prune"),
            0,
            "a second prune must find nothing left"
        );

        let tree_after_prune =
            io::load_task_category_tree_from_path(tree_path).expect("expected tree load");
        assert_eq!(
            tree_after_prune.len(),
            3,
            "renamed node and named roots stay"
        );
        assert_eq!(tree_after_prune[0].id, "10000");
        let renamed = tree_after_prune
            .iter()
            .find(|node| node.id == "10064")
            .expect("renamed node must never be pruned");
        assert_eq!(renamed.label, "Импортировано");
        let routine = tree_after_prune
            .iter()
            .find(|node| node.id == "10050")
            .expect("named root must stay");
        assert!(
            routine.children.as_deref().is_some_and(|children| children
                .iter()
                .any(|child| child.id == "10077" && child.label == "10077")),
            "a nested id-labeled child is not a prune target"
        );

        // Adoption after prune cycles: the pruned id is re-adopted while the
        // renamed node's id is already known and never duplicated.
        assert_eq!(
            run_adoption().expect("expected re-adoption after prune"),
            1,
            "only the pruned id is missing again"
        );
        let tree_after_readoption =
            io::load_task_category_tree_from_path(tree_path).expect("expected tree load");
        assert_eq!(
            tree_after_readoption
                .iter()
                .filter(|node| node.id == "10064")
                .count(),
            1,
            "renamed node must not be re-adopted as a duplicate"
        );
        assert_eq!(
            tree_after_readoption
                .iter()
                .find(|node| node.id == "10090")
                .map(|node| node.label.clone()),
            Some("10090".to_string()),
            "pruned id comes back as a transparent id-labeled node"
        );

        assert_eq!(run_prune().expect("expected second prune"), 1);
        assert_eq!(run_prune().expect("expected second idempotent prune"), 0);

        {
            let connection = crate::storage::open_app_database_connection_for_tests(&database_path)
                .expect("expected temp sqlite connection");
            let rows_left: i64 = connection
                .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
                .unwrap();
            assert_eq!(rows_left, 3, "cycles must never touch task rows");
        }

        crate::test_support::cleanup_database_artifacts(&database_path);
        crate::test_support::cleanup_file(&category_file_path);
        crate::test_support::cleanup_file(&change_log_path);
    }
}
