use crate::{categories::TaskCategoryNode, project_categories::ProjectCategoryNode, storage};
use chrono::NaiveDate;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimeBreakdownInput {
    pub from_date: String,
    pub to_date: String,
    pub group_by: Option<TimeGroupBy>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub project_type_id: Option<String>,
    pub action_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TimeGroupBy {
    Day,
    Category,
    Project,
    ProjectType,
    Action,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeTotals {
    pub total_minutes: i64,
    pub record_count: usize,
    pub groups: Vec<TimeGroup>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeGroup {
    pub key: Option<String>,
    pub label: String,
    pub total_minutes: i64,
    pub record_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeRecord {
    pub task_id: String,
    pub task_date: String,
    pub duration_minutes: i64,
    pub category_id: String,
    pub category_label: String,
    pub project_id: Option<String>,
    pub project_label: Option<String>,
    pub project_type_id: Option<String>,
    pub project_type_label: Option<String>,
    pub action_id: Option<String>,
    pub action_label: Option<String>,
    pub recorded_at_capture: Option<bool>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeBreakdownReport {
    #[serde(flatten)]
    pub totals: TimeTotals,
    pub filter_options: TimeFilterOptions,
    pub records: Vec<TimeRecord>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeFilterOptions {
    pub categories: BTreeMap<String, String>,
    pub projects: BTreeMap<String, String>,
    pub project_types: BTreeMap<String, String>,
    pub actions: BTreeMap<String, String>,
}

impl TimeFilterOptions {
    fn observe(&mut self, row: &TimeRecord, root_id: &str, root_label: &str) {
        self.categories
            .entry(root_id.to_owned())
            .or_insert_with(|| root_label.to_owned());
        remember_option(&mut self.projects, &row.project_id, &row.project_label);
        remember_option(
            &mut self.project_types,
            &row.project_type_id,
            &row.project_type_label,
        );
        remember_option(&mut self.actions, &row.action_id, &row.action_label);
    }
}

fn remember_option(
    options: &mut BTreeMap<String, String>,
    id: &Option<String>,
    label: &Option<String>,
) {
    if let Some(id) = id {
        options
            .entry(id.clone())
            .or_insert_with(|| label.as_ref().unwrap_or(id).clone());
    }
}

#[derive(Clone, Copy)]
struct CategoryInfo<'a> {
    label: &'a str,
    root_id: &'a str,
    root_label: &'a str,
    in_filter: bool,
}

fn index_categories<'a>(
    node: &'a TaskCategoryNode,
    root: &'a TaskCategoryNode,
    category_filter: Option<&str>,
    ancestor_matches: bool,
    index: &mut BTreeMap<&'a str, CategoryInfo<'a>>,
) {
    let in_filter = ancestor_matches || category_filter == Some(node.id.as_str());
    index.insert(
        &node.id,
        CategoryInfo {
            label: &node.label,
            root_id: &root.id,
            root_label: &root.label,
            in_filter,
        },
    );
    for child in node.children.iter().flatten() {
        index_categories(child, root, category_filter, in_filter, index);
    }
}

pub fn load_time_breakdown(input: TimeBreakdownInput) -> Result<TimeBreakdownReport, String> {
    let connection = storage::open_app_database_connection()?;
    let categories = crate::categories::load_task_category_tree()?;
    let project_types = crate::project_categories::load_project_category_list()?;
    build_time_breakdown(&connection, &categories, &project_types, &input)
}

pub(crate) fn build_time_breakdown(
    connection: &Connection,
    categories: &[TaskCategoryNode],
    project_types: &[ProjectCategoryNode],
    input: &TimeBreakdownInput,
) -> Result<TimeBreakdownReport, String> {
    let start = storage::normalize_iso_date(&input.from_date, "fromDate")?;
    let end = storage::normalize_iso_date(&input.to_date, "toDate")?;
    if start > end {
        return Err("Начальная дата не может быть позже конечной.".into());
    }

    let mut category_index = BTreeMap::new();
    let category_filter = input.category_id.as_deref();
    for root in categories {
        index_categories(
            root,
            root,
            category_filter,
            category_filter.is_none(),
            &mut category_index,
        );
    }
    let type_labels: BTreeMap<_, _> = project_types
        .iter()
        .map(|item| (item.id.as_str(), item.label.as_str()))
        .collect();
    let action_labels: BTreeMap<_, _> = project_types
        .iter()
        .flat_map(|item| &item.actions)
        .map(|action| (action.id.as_str(), action.label.as_str()))
        .collect();

    let mut statement = connection
        .prepare(
            "SELECT t.id, t.date, t.time_length, t.category_id, t.project_id, p.name,
                ctx.project_type_id, ctx.action_id, ctx.recorded_at_capture, t.note
         FROM tasks t
         LEFT JOIN projects p ON p.id = t.project_id
         LEFT JOIN task_project_context ctx ON ctx.task_id = t.id
         WHERE t.date BETWEEN ?1 AND ?2
         ORDER BY t.date DESC, t.id DESC",
        )
        .map_err(|error| format!("failed to prepare time breakdown: {error}"))?;
    let rows = statement
        .query_map([&start, &end], |row| {
            let category_id: String = row.get(3)?;
            let project_type_id: Option<String> = row.get(6)?;
            let action_id: Option<String> = row.get(7)?;
            Ok(TimeRecord {
                task_id: row.get::<_, i64>(0)?.to_string(),
                task_date: row.get(1)?,
                duration_minutes: row.get(2)?,
                category_label: category_index
                    .get(category_id.as_str())
                    .map_or_else(|| category_id.clone(), |category| category.label.to_owned()),
                category_id,
                project_id: row.get::<_, Option<i64>>(4)?.map(|id| id.to_string()),
                project_label: row.get(5)?,
                project_type_label: label_for(&type_labels, project_type_id.as_deref()),
                action_label: label_for(&action_labels, action_id.as_deref()),
                project_type_id,
                action_id,
                recorded_at_capture: row.get(8)?,
                note: row.get(9)?,
            })
        })
        .map_err(|error| format!("failed to query time breakdown: {error}"))?;

    let mut totals = TimeTotals::default();
    let mut filter_options = TimeFilterOptions::default();
    let mut records = Vec::new();
    let mut groups = BTreeMap::new();
    if input.group_by == Some(TimeGroupBy::Day) {
        let from = NaiveDate::parse_from_str(&start, "%Y-%m-%d").map_err(|e| e.to_string())?;
        let to = NaiveDate::parse_from_str(&end, "%Y-%m-%d").map_err(|e| e.to_string())?;
        for date in from.iter_days().take_while(|date| *date <= to) {
            let date = date.format("%Y-%m-%d").to_string();
            group(&mut groups, Some(&date), &date);
        }
    }
    for row in rows {
        let row = row.map_err(|error| format!("failed to read time breakdown row: {error}"))?;
        let category = category_index
            .get(row.category_id.as_str())
            .copied()
            .unwrap_or(CategoryInfo {
                label: &row.category_label,
                root_id: &row.category_id,
                root_label: &row.category_label,
                in_filter: category_filter.is_none()
                    || category_filter == Some(row.category_id.as_str()),
            });
        filter_options.observe(&row, category.root_id, category.root_label);
        if !category.in_filter
            || !matches_filter(&input.project_id, &row.project_id)
            || !matches_filter(&input.project_type_id, &row.project_type_id)
            || !matches_filter(&input.action_id, &row.action_id)
        {
            continue;
        }
        totals.total_minutes += row.duration_minutes;
        totals.record_count += 1;
        if let Some(group_by) = input.group_by {
            let (key, label) = match group_by {
                TimeGroupBy::Day => (Some(row.task_date.as_str()), row.task_date.as_str()),
                TimeGroupBy::Category => (Some(category.root_id), category.root_label),
                TimeGroupBy::Project => {
                    dimension(&row.project_id, &row.project_label, "Без проекта")
                }
                TimeGroupBy::ProjectType => {
                    dimension(&row.project_type_id, &row.project_type_label, "Без типа")
                }
                TimeGroupBy::Action => dimension(&row.action_id, &row.action_label, "Без действия"),
            };
            let group = group(&mut groups, key, label);
            group.total_minutes += row.duration_minutes;
            group.record_count += 1;
        }
        records.push(row);
    }
    totals.groups = groups.into_values().collect();
    if input.group_by != Some(TimeGroupBy::Day) {
        totals.groups.sort_by(|left, right| {
            right
                .total_minutes
                .cmp(&left.total_minutes)
                .then_with(|| left.label.cmp(&right.label))
                .then_with(|| left.key.cmp(&right.key))
        });
    }
    Ok(TimeBreakdownReport {
        totals,
        filter_options,
        records,
    })
}

fn label_for(labels: &BTreeMap<&str, &str>, id: Option<&str>) -> Option<String> {
    id.map(|id| labels.get(id).copied().unwrap_or(id).to_owned())
}

fn matches_filter(filter: &Option<String>, value: &Option<String>) -> bool {
    filter.is_none() || filter == value
}

fn dimension<'a>(
    id: &'a Option<String>,
    label: &'a Option<String>,
    empty: &'a str,
) -> (Option<&'a str>, &'a str) {
    (
        id.as_deref(),
        label.as_deref().or(id.as_deref()).unwrap_or(empty),
    )
}

fn group<'a>(
    groups: &'a mut BTreeMap<Option<String>, TimeGroup>,
    key: Option<&str>,
    label: &str,
) -> &'a mut TimeGroup {
    let key = key.map(str::to_owned);
    groups.entry(key.clone()).or_insert_with(|| TimeGroup {
        key,
        label: label.to_owned(),
        total_minutes: 0,
        record_count: 0,
    })
}
