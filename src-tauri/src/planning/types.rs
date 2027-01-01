use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentItem {
    pub id: String,
    pub goal_id: Option<String>,
    pub period_id: Option<String>,
    pub section: String,
    pub author: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub due_date: Option<String>,
    pub done: bool,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightItem {
    pub kind: String,
    pub day_key: String,
    pub weight: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExclusionItem {
    pub kind: String,
    pub reference_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningTarget {
    pub id: String,
    pub period_id: String,
    pub title: String,
    pub mode: String,
    pub target_minutes: i64,
    pub category_id: Option<String>,
    pub is_group: bool,
    pub position: i64,
    pub notes: Option<String>,
    pub unresolved_rule: Option<String>,
    pub members: Vec<String>,
    pub exclusions: Vec<ExclusionItem>,
    pub weights: Vec<WeightItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningPeriodSummary {
    pub id: String,
    pub title: String,
    pub start_date: String,
    pub end_date_exclusive: String,
    pub end_date: String,
    pub calendar_days: i64,
    pub calendar_minutes: i64,
    pub available_minutes: Option<i64>,
    pub effective_available_minutes: i64,
    pub reserved_minutes: i64,
    pub locked: bool,
    pub archived_at: Option<String>,
    pub revision: i64,
    pub status: String,
    pub report_status: String,
    pub latest_report_version: Option<i64>,
    pub elapsed_days: i64,
    pub progress_percent: i64,
    pub today: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningPeriodDetail {
    #[serde(flatten)]
    pub summary: PlanningPeriodSummary,
    pub focus: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub items: Vec<PlanningItem>,
    pub targets: Vec<PlanningTarget>,
    pub comments: Vec<CommentItem>,
    pub draft: Option<ReportDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDraft {
    pub period_id: String,
    pub revision: i64,
    pub successes: Option<String>,
    pub obstacles: Option<String>,
    pub next_steps: Option<String>,
    pub author: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemInput {
    #[serde(default)]
    pub id: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: String,
    pub mode: String,
    pub target_minutes: i64,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub unresolved_rule: Option<String>,
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub exclusions: Vec<ExclusionInput>,
    #[serde(default)]
    pub weights: Vec<WeightInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExclusionInput {
    pub kind: String,
    pub reference_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeightInput {
    pub kind: String,
    pub day_key: String,
    pub weight: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodCreateInput {
    pub title: String,
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub focus: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub available_minutes: Option<i64>,
    #[serde(default)]
    pub reserved_minutes: Option<i64>,
    #[serde(default)]
    pub items: Vec<ItemInput>,
    #[serde(default)]
    pub targets: Vec<TargetInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodUpdateInput {
    pub period_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::super::goals::types::deserialize_some"
    )]
    pub focus: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "super::super::goals::types::deserialize_some"
    )]
    pub notes: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "super::super::goals::types::deserialize_some"
    )]
    pub available_minutes: Option<Option<i64>>,
    #[serde(default)]
    pub reserved_minutes: Option<i64>,
    #[serde(default)]
    pub items: Option<Vec<ItemInput>>,
    #[serde(default)]
    pub targets: Option<Vec<TargetInput>>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodIdInput {
    pub period_id: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodListInput {
    #[serde(default)]
    pub include_archived: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodArchiveInput {
    pub period_id: String,
    pub archived: bool,
    #[serde(default)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressInput {
    pub period_id: String,
    #[serde(default)]
    pub through_date: Option<String>,
    #[serde(default)]
    pub include_today: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressRecordsInput {
    pub period_id: String,
    #[serde(default)]
    pub through_date: Option<String>,
    #[serde(default)]
    pub include_today: bool,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub outside_only: bool,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportInput {
    pub period_id: String,
    #[serde(default)]
    pub version: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportDraftSaveInput {
    pub period_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    #[serde(default)]
    pub successes: Option<String>,
    #[serde(default)]
    pub obstacles: Option<String>,
    #[serde(default)]
    pub next_steps: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportFinalizeInput {
    pub period_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    pub preview_token: String,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportReopenInput {
    pub period_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommentAddInput {
    #[serde(default)]
    pub goal_id: Option<String>,
    #[serde(default)]
    pub period_id: Option<String>,
    pub section: String,
    pub body: String,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommentListInput {
    #[serde(default)]
    pub goal_id: Option<String>,
    #[serde(default)]
    pub period_id: Option<String>,
    #[serde(default)]
    pub section: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportVersionSummary {
    pub version: i64,
    pub created_at: String,
    pub author: String,
    pub period_revision: i64,
    pub format_version: i64,
    pub differs_from_current: bool,
    pub current_total_minutes: Option<i64>,
    pub snapshot_total_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDocument {
    pub period_id: String,
    pub version: Option<i64>,
    pub created_at: Option<String>,
    pub author: Option<String>,
    pub period_revision: i64,
    pub format_version: i64,
    pub preview_token: Option<String>,
    pub is_frozen: bool,
    pub period: serde_json::Value,
    pub snapshot: serde_json::Value,
    pub draft: Option<ReportDraft>,
}
