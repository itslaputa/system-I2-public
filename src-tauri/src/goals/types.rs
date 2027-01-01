use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalStepItem {
    pub id: String,
    pub title: String,
    pub position: i64,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalResultItem {
    pub id: String,
    pub goal_id: String,
    pub fact_date: String,
    pub operation: String,
    pub amount: String,
    pub project_id: Option<String>,
    pub project_label: Option<String>,
    pub note: Option<String>,
    pub author: String,
    pub created_at: String,
    pub voided_at: Option<String>,
    pub void_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalHistoryItem {
    pub revision: i64,
    pub event_kind: String,
    pub author: String,
    pub created_at: String,
    pub change: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalLinkedProject {
    pub project_id: String,
    pub label: String,
    pub is_done: bool,
    pub minutes: i64,
    pub result_contribution: String,
    pub has_result_contribution: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalCard {
    pub id: String,
    pub title: String,
    pub direction_id: Option<String>,
    pub motivation: Option<String>,
    pub notes: Option<String>,
    pub due_date: String,
    pub kind: String,
    pub unit: Option<String>,
    pub scale: u32,
    pub start_value: Option<String>,
    pub target_value: Option<String>,
    pub state: String,
    pub archived_at: Option<String>,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub current_value: Option<String>,
    pub current_minutes: Option<i64>,
    pub progress_percent: i64,
    pub achieved: bool,
    pub status: String,
    pub days_left: i64,
    pub linked_minutes: i64,
    pub linked_record_count: i64,
    pub last_activity_date: Option<String>,
    pub project_ids: Vec<String>,
    pub steps_total: i64,
    pub steps_done: i64,
    pub steps: Vec<GoalStepItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalDetail {
    #[serde(flatten)]
    pub card: GoalCard,
    pub results: Vec<GoalResultItem>,
    pub projects: Vec<GoalLinkedProject>,
    pub comments: Vec<crate::planning::CommentItem>,
    pub history: Vec<GoalHistoryItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalRecordItem {
    pub task_id: String,
    pub task_date: String,
    pub duration_minutes: i64,
    pub category_id: String,
    pub category_label: String,
    pub project_id: Option<String>,
    pub project_label: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalRecordPage {
    pub items: Vec<GoalRecordItem>,
    pub total_minutes: i64,
    pub total_count: i64,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalCreateInput {
    pub title: String,
    #[serde(default)]
    pub direction_id: Option<String>,
    #[serde(default)]
    pub motivation: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    pub due_date: String,
    pub kind: String,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub scale: Option<u32>,
    #[serde(default)]
    pub start_value: Option<String>,
    #[serde(default)]
    pub target_value: Option<String>,
    #[serde(default)]
    pub steps: Option<Vec<StepDraft>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepDraft {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalUpdateInput {
    pub goal_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub direction_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub motivation: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub notes: Option<Option<String>>,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub scale: Option<u32>,
    #[serde(default)]
    pub start_value: Option<String>,
    #[serde(default)]
    pub target_value: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

/// Distinguishes an absent field (None) from an explicit JSON null (Some(None)).
pub fn deserialize_some<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalStateInput {
    pub goal_id: String,
    pub action: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepSaveItem {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub removed: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepsSaveInput {
    pub goal_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    pub steps: Vec<StepSaveItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResultReplacementInput {
    pub operation: String,
    pub value: String,
    #[serde(default)]
    pub fact_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub project_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub note: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResultAddInput {
    #[serde(default)]
    pub request_id: Option<String>,
    pub goal_id: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    pub operation: String,
    pub value: String,
    pub fact_date: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResultVoidInput {
    #[serde(default)]
    pub request_id: Option<String>,
    pub goal_id: String,
    pub result_id: String,
    pub reason: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    #[serde(default)]
    pub replacement: Option<ResultReplacementInput>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetGoalLinksInput {
    #[serde(default)]
    pub request_id: Option<String>,
    pub target_id: String,
    pub goal_ids: Vec<String>,
    #[serde(default)]
    pub previous_goal_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalLinksResult {
    pub goal_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalListResult {
    pub items: Vec<GoalCard>,
    pub today: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalListInput {
    #[serde(default)]
    pub include_archived: bool,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalRecordsInput {
    pub goal_id: String,
    #[serde(default)]
    pub from_date: Option<String>,
    #[serde(default)]
    pub to_date: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalIdInput {
    pub goal_id: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalHistoryInput {
    pub goal_id: String,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectGoalsInput {
    pub project_id: String,
}

pub fn normalize_author(raw: Option<&str>) -> String {
    match raw.map(str::trim) {
        Some("agent") => "agent".into(),
        Some("import") => "import".into(),
        _ => "user".into(),
    }
}

pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
thread_local! {
    static TEST_DATE: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) struct TestDate(Option<&'static str>, std::marker::PhantomData<std::rc::Rc<()>>);

#[cfg(test)]
impl Drop for TestDate {
    fn drop(&mut self) {
        TEST_DATE.set(self.0);
    }
}

#[cfg(test)]
pub(crate) fn test_date(date: &'static str) -> TestDate {
    TestDate(TEST_DATE.replace(Some(date)), std::marker::PhantomData)
}

pub fn today_local() -> String {
    #[cfg(test)]
    if let Some(date) = TEST_DATE.get() {
        return date.to_owned();
    }
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn parse_date(raw: &str, field: &str) -> Result<chrono::NaiveDate, String> {
    let normalized = crate::storage::normalize_iso_date(raw, field)?;
    chrono::NaiveDate::parse_from_str(&normalized, "%Y-%m-%d")
        .map_err(|_| format!("{field} must be a valid calendar date, got '{normalized}'"))
}
