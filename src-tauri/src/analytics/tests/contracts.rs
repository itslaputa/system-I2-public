#![cfg(test)]

use super::{
    AnalyticsCommentedTaskItem, AnalyticsDailyCategorySlice, AnalyticsDailyChartKind,
    AnalyticsDailyPoint, AnalyticsDailyProjectSlice, AnalyticsDashboardData,
    AnalyticsDashboardInput, AnalyticsPersonInteractionSlice,
    AnalyticsProjectCategoryBreakdownItem, AnalyticsProjectSummaryItem,
    AnalyticsRelationshipInteractionSlice, AnalyticsRelationshipPersonEngagement,
    AnalyticsRelationshipSummary, AnalyticsTrendComparison, AnalyticsTrendMode,
    AnalyticsTrendPoint, AnalyticsTrendSeries,
};
use serde_json::json;

#[test]
fn deserializes_dashboard_input_from_camel_case_json() {
    let deserialized = serde_json::from_value::<AnalyticsDashboardInput>(json!({
        "startDate": "2026-03-12",
        "endDate": "2026-03-13"
    }))
    .expect("expected analytics dashboard input to deserialize");

    assert_eq!(deserialized.start_date, "2026-03-12");
    assert_eq!(deserialized.end_date, "2026-03-13");
}

#[test]
fn serializes_dashboard_payload_using_camel_case_keys() {
    let serialized = serde_json::to_value(AnalyticsDashboardData {
        start_date: "2026-03-12".to_string(),
        end_date: "2026-03-13".to_string(),
        total_minutes: 685,
        category_summaries: vec![],
        project_summaries: vec![AnalyticsProjectSummaryItem {
            project_id: "5".to_string(),
            label: "System-I2".to_string(),
            total_minutes: 45,
            task_count: 1,
            start_date: Some("2026-03-12".to_string()),
            end_date: Some("2026-03-12".to_string()),
            is_done: false,
            finished_in_period: false,
            note: Some("Paused after intro".to_string()),
            category_breakdown: vec![AnalyticsProjectCategoryBreakdownItem {
                category_id: "logic".to_string(),
                label: "Логика".to_string(),
                total_minutes: 45,
                task_count: 1,
            }],
        }],
        root_share_items: vec![],
        daily_series: vec![AnalyticsDailyPoint {
            date: "2026-03-12".to_string(),
            total_minutes: 45,
            task_count: 2,
            category_breakdown: vec![AnalyticsDailyCategorySlice {
                category_id: "logic".to_string(),
                label: "Логика".to_string(),
                total_minutes: 45,
            }],
            project_breakdown: vec![AnalyticsDailyProjectSlice {
                project_id: Some("5".to_string()),
                label: "System-I2".to_string(),
                total_minutes: 45,
                task_count: 1,
            }],
        }],
        commented_tasks: vec![AnalyticsCommentedTaskItem {
            task_id: "9".to_string(),
            date: "2026-03-12".to_string(),
            category_id: "logic".to_string(),
            category_label: "Логика".to_string(),
            project_label: None,
            time_length: 45,
            note: "No project context".to_string(),
        }],
        daily_chart_kind: AnalyticsDailyChartKind::Bar,
        trend_comparison: AnalyticsTrendComparison {
            mode: AnalyticsTrendMode::Week,
            total: AnalyticsTrendSeries {
                series_id: "total".to_string(),
                label: "Суммарное время".to_string(),
                points: vec![AnalyticsTrendPoint {
                    label: "10 мар-16 мар".to_string(),
                    start_date: "2026-03-10".to_string(),
                    end_date: "2026-03-16".to_string(),
                    total_minutes: 685,
                    is_current: true,
                }],
            },
            categories: vec![],
        },
        relationship: AnalyticsRelationshipSummary {
            records: vec![crate::analytics::types::RelationshipRecord {
                task_id: "1".into(),
                date: "2026-03-12".into(),
                minutes: 120,
                person_ids: vec!["2".into(), "3".into()],
                interaction_label: Some("Прогулка".into()),
            }],
            total_minutes: 120,
            task_count: 1,
            structured_count: 1,
            legacy_count: 0,
            interaction_breakdown: vec![AnalyticsRelationshipInteractionSlice {
                interaction_type_id: "walk".to_string(),
                label: "Прогулка".to_string(),
                total_minutes: 120,
                task_count: 1,
            }],
            people_engagement: vec![
                AnalyticsRelationshipPersonEngagement {
                    person_id: "2".to_string(),
                    name: "Участник А".to_string(),
                    relationship_type_label: "Лучший друг".to_string(),
                    sessions: 1,
                    last_date: Some("2026-03-12".to_string()),
                    total_minutes: 120,
                    interaction_breakdown: vec![AnalyticsPersonInteractionSlice {
                        interaction_type_id: "walk".to_string(),
                        label: "Прогулка".to_string(),
                        total_minutes: 120,
                        task_count: 1,
                    }],
                },
                AnalyticsRelationshipPersonEngagement {
                    person_id: "3".to_string(),
                    name: "Участник Б".to_string(),
                    relationship_type_label: "Девушка".to_string(),
                    sessions: 1,
                    last_date: Some("2026-03-12".to_string()),
                    total_minutes: 120,
                    interaction_breakdown: vec![AnalyticsPersonInteractionSlice {
                        interaction_type_id: "walk".to_string(),
                        label: "Прогулка".to_string(),
                        total_minutes: 120,
                        task_count: 1,
                    }],
                },
            ],
        },
    })
    .expect("expected analytics dashboard to serialize");

    assert_eq!(
        serialized,
        json!({
            "startDate": "2026-03-12",
            "endDate": "2026-03-13",
            "totalMinutes": 685,
            "categorySummaries": [],
            "projectSummaries": [{
                "projectId": "5",
                "label": "System-I2",
                "totalMinutes": 45,
                "taskCount": 1,
                "startDate": "2026-03-12",
                "endDate": "2026-03-12",
                "isDone": false,
                "finishedInPeriod": false,
                "note": "Paused after intro",
                "categoryBreakdown": [{
                    "categoryId": "logic",
                    "label": "Логика",
                    "totalMinutes": 45,
                    "taskCount": 1
                }]
            }],
            "rootShareItems": [],
            "dailySeries": [{
                "date": "2026-03-12",
                "totalMinutes": 45,
                "taskCount": 2,
                "categoryBreakdown": [{
                    "categoryId": "logic",
                    "label": "Логика",
                    "totalMinutes": 45
                }],
                "projectBreakdown": [{
                    "projectId": "5",
                    "label": "System-I2",
                    "totalMinutes": 45,
                    "taskCount": 1
                }]
            }],
            "commentedTasks": [{
                "taskId": "9",
                "date": "2026-03-12",
                "categoryId": "logic",
                "categoryLabel": "Логика",
                "projectLabel": null,
                "timeLength": 45,
                "note": "No project context"
            }],
            "dailyChartKind": "bar",
            "trendComparison": {
                "mode": "week",
                "total": {
                    "seriesId": "total",
                    "label": "Суммарное время",
                    "points": [{
                        "label": "10 мар-16 мар",
                        "startDate": "2026-03-10",
                        "endDate": "2026-03-16",
                        "totalMinutes": 685,
                        "isCurrent": true
                    }]
                },
                "categories": []
            },
            "relationship": {
                "records": [{"taskId":"1", "date":"2026-03-12", "minutes":120,
                             "personIds":["2","3"], "interactionLabel":"Прогулка"}],
                "totalMinutes": 120,
                "taskCount": 1,
                "structuredCount": 1,
                "legacyCount": 0,
                "interactionBreakdown": [{
                    "interactionTypeId": "walk",
                    "label": "Прогулка",
                    "totalMinutes": 120,
                    "taskCount": 1
                }],
                "peopleEngagement": [{
                    "personId": "2",
                    "name": "Участник А",
                    "relationshipTypeLabel": "Лучший друг",
                    "sessions": 1,
                    "lastDate": "2026-03-12",
                    "totalMinutes": 120,
                    "interactionBreakdown": [{
                        "interactionTypeId": "walk",
                        "label": "Прогулка",
                        "totalMinutes": 120,
                        "taskCount": 1
                    }]
                }, {
                    "personId": "3",
                    "name": "Участник Б",
                    "relationshipTypeLabel": "Девушка",
                    "sessions": 1,
                    "lastDate": "2026-03-12",
                    "totalMinutes": 120,
                    "interactionBreakdown": [{
                        "interactionTypeId": "walk",
                        "label": "Прогулка",
                        "totalMinutes": 120,
                        "taskCount": 1
                    }]
                }]
            }
        })
    );
}
