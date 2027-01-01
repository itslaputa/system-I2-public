//! Relationship summary for the analytics dashboard.
//!
//! The hard invariant: people never multiply time. Total minutes are counted
//! once per ledger row. Individual totals can overlap on group meetings.

use super::{
    repository, AnalyticsPersonInteractionSlice, AnalyticsRelationshipInteractionSlice,
    AnalyticsRelationshipPersonEngagement, AnalyticsRelationshipSummary,
};
use crate::categories::TaskCategoryNode;
use crate::relationships::CATEGORY_ID;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn collect_relationship_category_ids(
    category_tree: &[TaskCategoryNode],
) -> BTreeSet<String> {
    fn collect_subtree(node: &TaskCategoryNode, ids: &mut BTreeSet<String>) {
        ids.insert(node.id.clone());
        for child in node.children.as_deref().unwrap_or(&[]) {
            collect_subtree(child, ids);
        }
    }

    fn walk(nodes: &[TaskCategoryNode], root_id: &str, ids: &mut BTreeSet<String>) {
        for node in nodes {
            if node.id == root_id {
                collect_subtree(node, ids);
            }
            walk(node.children.as_deref().unwrap_or(&[]), root_id, ids);
        }
    }

    let mut ids = BTreeSet::new();
    walk(category_tree, CATEGORY_ID, &mut ids);
    ids.insert(CATEGORY_ID.to_string());
    ids
}

pub(super) fn build_relationship_summary(
    category_tree: &[TaskCategoryNode],
    task_rows: &[repository::AnalyticsTaskRow],
    engagement_rows: &[repository::RelationshipEngagementRow],
    person_interaction_rows: &[repository::PersonInteractionMinutesRow],
    interaction_labels: &BTreeMap<String, String>,
    mut participants: BTreeMap<String, Vec<String>>,
) -> AnalyticsRelationshipSummary {
    let relationship_ids = collect_relationship_category_ids(category_tree);

    let mut records = Vec::new();
    let mut structured_count = 0i64;
    let mut legacy_count = 0i64;
    let mut structured_minutes = 0i64;
    let mut legacy_minutes = 0i64;
    let mut interactions = BTreeMap::<String, (i64, i64)>::new();

    for row in task_rows {
        if !relationship_ids.contains(&row.category_id) {
            continue;
        }

        records.push(super::types::RelationshipRecord {
            task_id: row.id.clone(),
            date: row.date.clone(),
            minutes: row.time_length,
            person_ids: participants.remove(&row.id).unwrap_or_default(),
            interaction_label: row.interaction_type_id.as_ref().map(|id| {
                interaction_labels.get(id).unwrap_or(id).clone()
            }),
        });

        let Some(interaction_type_id) = &row.interaction_type_id else {
            legacy_count += 1;
            legacy_minutes += row.time_length;
            continue;
        };

        structured_count += 1;
        structured_minutes += row.time_length;
        let entry = interactions.entry(interaction_type_id.clone()).or_default();
        entry.0 += row.time_length;
        entry.1 += 1;
    }

    let mut interaction_breakdown = interactions
        .into_iter()
        .map(|(interaction_type_id, (total_minutes, task_count))| {
            AnalyticsRelationshipInteractionSlice {
                label: interaction_labels
                    .get(&interaction_type_id)
                    .cloned()
                    .unwrap_or_else(|| interaction_type_id.clone()),
                interaction_type_id,
                total_minutes,
                task_count,
            }
        })
        .collect::<Vec<_>>();
    interaction_breakdown.sort_by(|left, right| {
        right
            .total_minutes
            .cmp(&left.total_minutes)
            .then_with(|| left.label.cmp(&right.label))
    });

    let mut person_breakdowns: BTreeMap<String, (i64, Vec<AnalyticsPersonInteractionSlice>)> =
        BTreeMap::new();
    for row in person_interaction_rows {
        let entry = person_breakdowns.entry(row.person_id.clone()).or_default();
        entry.0 += row.total_minutes;
        entry.1.push(AnalyticsPersonInteractionSlice {
            interaction_type_id: row.interaction_type_id.clone(),
            label: interaction_labels
                .get(&row.interaction_type_id)
                .cloned()
                .unwrap_or_else(|| row.interaction_type_id.clone()),
            total_minutes: row.total_minutes,
            task_count: row.task_count,
        });
    }

    let mut people_engagement = engagement_rows
        .iter()
        .map(|row| {
            let (total_minutes, mut breakdown) =
                person_breakdowns.remove(&row.person_id).unwrap_or_default();
            breakdown.sort_by(|left, right| {
                right
                    .total_minutes
                    .cmp(&left.total_minutes)
                    .then_with(|| left.label.cmp(&right.label))
            });
            AnalyticsRelationshipPersonEngagement {
                person_id: row.person_id.clone(),
                name: row.name.clone(),
                relationship_type_label: row.relationship_type_label.clone(),
                sessions: row.sessions,
                last_date: row.last_date.clone(),
                total_minutes,
                interaction_breakdown: breakdown,
            }
        })
        .collect::<Vec<_>>();
    people_engagement.sort_by(|left, right| {
        right
            .sessions
            .cmp(&left.sessions)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.person_id.cmp(&right.person_id))
    });

    records.reverse();
    let task_count = records.len() as i64;
    let total_minutes = records.iter().map(|record| record.minutes).sum::<i64>();
    debug_assert_eq!(structured_minutes + legacy_minutes, total_minutes);

    AnalyticsRelationshipSummary {
        records,
        total_minutes,
        task_count,
        structured_count,
        legacy_count,
        interaction_breakdown,
        people_engagement,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::repository::RelationshipEngagementRow;

    #[test]
    fn collects_root_and_legacy_descendant_ids_only() {
        let tree = vec![
            TaskCategoryNode {
                id: "10000".to_string(),
                label: "Деньги".to_string(),
                is_archived_for_new_tasks: false,
                children: Some(vec![TaskCategoryNode {
                    id: "10001".to_string(),
                    label: "Демо-заказ".to_string(),
                    is_archived_for_new_tasks: false,
                    children: None,
                }]),
            },
            TaskCategoryNode {
                id: CATEGORY_ID.to_string(),
                label: "Отношения".to_string(),
                is_archived_for_new_tasks: false,
                children: Some(vec![TaskCategoryNode {
                    id: "10037".to_string(),
                    label: "Демо-звонок".to_string(),
                    is_archived_for_new_tasks: false,
                    children: None,
                }]),
            },
        ];

        let ids = collect_relationship_category_ids(&tree);

        assert_eq!(ids.len(), 2);
        assert!(ids.contains(CATEGORY_ID));
        assert!(ids.contains("10037"));
        assert!(!ids.contains("10001"));
    }

    #[test]
    fn counts_time_once_and_engagement_per_person_without_minutes() {
        let tree = vec![TaskCategoryNode {
            id: CATEGORY_ID.to_string(),
            label: "Отношения".to_string(),
            is_archived_for_new_tasks: false,
            children: Some(vec![TaskCategoryNode {
                id: "10037".to_string(),
                label: "Демо-звонок".to_string(),
                is_archived_for_new_tasks: false,
                children: None,
            }]),
        }];
        let task_rows = vec![
            repository::AnalyticsTaskRow {
                id: "1".to_string(),
                category_id: CATEGORY_ID.to_string(),
                time_length: 120,
                date: "2026-09-10".to_string(),
                note: None,
                project_id: None,
                project_label: None,
                project_note: None,
                project_is_done: false,
                is_project_closing_task: false,
                interaction_type_id: Some("walk".to_string()),
            },
            repository::AnalyticsTaskRow {
                id: "2".to_string(),
                category_id: "10037".to_string(),
                time_length: 30,
                date: "2026-09-11".to_string(),
                note: None,
                project_id: None,
                project_label: None,
                project_note: None,
                project_is_done: false,
                is_project_closing_task: false,
                interaction_type_id: None,
            },
        ];
        let engagement_rows = vec![
            RelationshipEngagementRow {
                person_id: "1".to_string(),
                name: "Участник А".to_string(),
                relationship_type_label: "Лучший друг".to_string(),
                sessions: 1,
                last_date: Some("2026-09-10".to_string()),
            },
            RelationshipEngagementRow {
                person_id: "2".to_string(),
                name: "Участник Б".to_string(),
                relationship_type_label: "Девушка".to_string(),
                sessions: 1,
                last_date: Some("2026-09-10".to_string()),
            },
        ];
        let mut interaction_labels = BTreeMap::new();
        interaction_labels.insert("walk".to_string(), "Прогулка".to_string());
        let person_interaction_rows = vec![
            repository::PersonInteractionMinutesRow {
                person_id: "1".to_string(),
                interaction_type_id: "walk".to_string(),
                total_minutes: 120,
                task_count: 1,
            },
            repository::PersonInteractionMinutesRow {
                person_id: "2".to_string(),
                interaction_type_id: "walk".to_string(),
                total_minutes: 120,
                task_count: 1,
            },
        ];

        let summary = build_relationship_summary(
            &tree,
            &task_rows,
            &engagement_rows,
            &person_interaction_rows,
            &interaction_labels,
            BTreeMap::new(),
        );

        assert_eq!(summary.total_minutes, 150);
        assert_eq!(summary.task_count, 2);
        assert_eq!(summary.structured_count, 1);
        assert_eq!(summary.legacy_count, 1);
        assert_eq!(summary.interaction_breakdown.len(), 1);
        assert_eq!(summary.interaction_breakdown[0].label, "Прогулка");
        assert_eq!(summary.interaction_breakdown[0].total_minutes, 120);
        assert_eq!(summary.interaction_breakdown[0].task_count, 1);
        assert_eq!(summary.people_engagement.len(), 2);
        assert_eq!(summary.people_engagement[0].sessions, 1);
        // Shared time: both participants of the 120-minute task see the full
        // duration in their personal view while the summary still counts 120
        // exactly once.
        assert_eq!(summary.people_engagement[0].total_minutes, 120);
        assert_eq!(summary.people_engagement[0].interaction_breakdown.len(), 1);
        assert_eq!(
            summary.people_engagement[0].interaction_breakdown[0].label,
            "Прогулка"
        );
        assert_eq!(summary.people_engagement[1].total_minutes, 120);
        assert_eq!(summary.people_engagement[1].interaction_breakdown.len(), 1);
    }
}
