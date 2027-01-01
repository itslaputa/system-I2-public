use super::periods::{hash_json, load_period_detail_from_connection, parse_date, parse_period_id};
use super::types::*;
use crate::categories::TaskCategoryNode;
use chrono::{Duration, NaiveDate};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
struct TaskFact {
    id: i64,
    date: String,
    minutes: i64,
    category_id: String,
    project_id: Option<i64>,
    project_label: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Clone)]
struct TargetSpec {
    id: i64,
    title: String,
    mode: String,
    target_minutes: i64,
    category_id: Option<String>,
    is_group: bool,
    notes: Option<String>,
    unresolved_rule: Option<String>,
    members: Vec<i64>,
    exclusions: Vec<(String, String)>,
    weekday_weights: BTreeMap<u32, i64>,
    date_weights: BTreeMap<String, i64>,
}

impl TargetSpec {
    fn weight_for(&self, date: &NaiveDate) -> i64 {
        let key = date.format("%Y-%m-%d").to_string();
        if let Some(weight) = self.date_weights.get(&key) {
            return *weight;
        }
        if !self.weekday_weights.is_empty() {
            use chrono::Datelike;
            let weekday = date.weekday().number_from_monday();
            return *self.weekday_weights.get(&weekday).unwrap_or(&1);
        }
        1
    }
    fn has_custom_schedule(&self) -> bool {
        !self.weekday_weights.is_empty() || !self.date_weights.is_empty()
    }
}

fn div_round(numerator: i128, denominator: i128) -> i64 {
    if denominator == 0 {
        return 0;
    }
    let negative = (numerator < 0) != (denominator < 0);
    let num = numerator.abs();
    let den = denominator.abs();
    let rounded = (num + den / 2) / den;
    let value = if negative { -rounded } else { rounded };
    value.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

fn load_targets(connection: &Connection, period_id: i64) -> Result<Vec<TargetSpec>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, title, mode, target_minutes, category_id, is_group, notes, unresolved_rule
             FROM planning_targets WHERE period_id=?1 ORDER BY position ASC, id ASC",
        )
        .map_err(|error| format!("failed to prepare targets: {error}"))?;
    let rows = statement
        .query_map([period_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)? != 0,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        })
        .map_err(|error| format!("failed to query targets: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read targets: {error}"))?;
    let mut specs = Vec::new();
    for (id, title, mode, target_minutes, category_id, is_group, notes, unresolved_rule) in rows {
        let members = if is_group {
            let mut stmt = connection
                .prepare(
                    "SELECT member_id FROM planning_members WHERE group_id=?1 ORDER BY member_id",
                )
                .map_err(|error| error.to_string())?;
            let rows = stmt
                .query_map([id], |row| row.get::<_, i64>(0))
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            rows
        } else {
            Vec::new()
        };
        let exclusions = {
            let mut stmt = connection
                .prepare("SELECT kind, reference_id FROM planning_exclusions WHERE target_id=?1")
                .map_err(|error| error.to_string())?;
            let rows = stmt
                .query_map([id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            rows
        };
        let mut weekday_weights = BTreeMap::new();
        let mut date_weights = BTreeMap::new();
        {
            let mut stmt = connection
                .prepare("SELECT kind, day_key, weight FROM planning_weights WHERE target_id=?1")
                .map_err(|error| error.to_string())?;
            let rows = stmt
                .query_map([id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            for (kind, key, weight) in rows {
                if kind == "weekday" {
                    if let Ok(day) = key.parse::<u32>() {
                        weekday_weights.insert(day, weight);
                    }
                } else if kind == "date" {
                    date_weights.insert(key, weight);
                }
            }
        }
        specs.push(TargetSpec {
            id,
            title,
            mode,
            target_minutes,
            category_id,
            is_group,
            notes,
            unresolved_rule,
            members,
            exclusions,
            weekday_weights,
            date_weights,
        });
    }
    Ok(specs)
}

fn load_period_tasks(
    connection: &Connection,
    start_date: &str,
    end_exclusive: &str,
) -> Result<Vec<TaskFact>, String> {
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.date, t.time_length, t.category_id, t.project_id, p.name, t.note
             FROM tasks t LEFT JOIN projects p ON p.id = t.project_id
             WHERE t.date >= ?1 AND t.date < ?2
             ORDER BY t.date ASC, t.id ASC",
        )
        .map_err(|error| format!("failed to prepare period tasks: {error}"))?;
    let rows = statement
        .query_map([start_date, end_exclusive], |row| {
            Ok(TaskFact {
                id: row.get(0)?,
                date: row.get(1)?,
                minutes: row.get(2)?,
                category_id: row.get(3)?,
                project_id: row.get(4)?,
                project_label: row.get(5)?,
                note: row.get(6)?,
            })
        })
        .map_err(|error| format!("failed to query period tasks: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read period tasks: {error}"))?;
    Ok(rows)
}

struct CategoryIndex {
    subtree: BTreeMap<String, BTreeSet<String>>,
    labels: BTreeMap<String, String>,
    known: BTreeSet<String>,
}

fn build_category_index(tree: &[TaskCategoryNode]) -> CategoryIndex {
    fn collect(
        node: &TaskCategoryNode,
        ids: &mut BTreeSet<String>,
        labels: &mut BTreeMap<String, String>,
    ) {
        ids.insert(node.id.clone());
        labels.insert(node.id.clone(), node.label.clone());
        for child in node.children.iter().flatten() {
            collect(child, ids, labels);
        }
    }
    fn walk(node: &TaskCategoryNode, index: &mut CategoryIndex) {
        let mut ids = BTreeSet::new();
        let mut labels = BTreeMap::new();
        collect(node, &mut ids, &mut labels);
        for (id, label) in labels {
            index.labels.entry(id).or_insert(label);
        }
        for id in &ids {
            index.known.insert(id.clone());
        }
        index.subtree.insert(node.id.clone(), ids);
        for child in node.children.iter().flatten() {
            walk(child, index);
        }
    }
    let mut index = CategoryIndex {
        subtree: BTreeMap::new(),
        labels: BTreeMap::new(),
        known: BTreeSet::new(),
    };
    for root in tree {
        walk(root, &mut index);
    }
    index
}

fn task_matches_base(
    task: &TaskFact,
    category_id: &str,
    exclusions: &[(String, String)],
    index: &CategoryIndex,
) -> bool {
    let Some(subtree) = index.subtree.get(category_id) else {
        return false;
    };
    if !subtree.contains(&task.category_id) {
        return false;
    }
    for (kind, reference) in exclusions {
        if kind == "project" {
            if task.project_id.map(|id| id.to_string()).as_deref() == Some(reference.as_str()) {
                return false;
            }
        } else if kind == "category" {
            if let Some(excluded) = index.subtree.get(reference) {
                if excluded.contains(&task.category_id) {
                    return false;
                }
            }
        }
    }
    true
}

struct ComputedProgress {
    document: Value,
    slice_tasks: Vec<TaskFact>,
    target_tasks: BTreeMap<i64, BTreeSet<i64>>,
    outside_tasks: BTreeSet<i64>,
}

fn compute(
    connection: &Connection,
    period_id: i64,
    input_through: Option<&str>,
    include_today: bool,
    today: &str,
) -> Result<ComputedProgress, String> {
    let period = load_period_detail_from_connection(connection, &period_id.to_string())?;
    let start = parse_date(&period.summary.start_date, "startDate")?;
    let end_exclusive = parse_date(&period.summary.end_date_exclusive, "endExclusive")?;
    let today_date = parse_date(today, "today")?;
    let period_last = end_exclusive - Duration::days(1);

    let mut warnings: Vec<Value> = Vec::new();
    let mut through: Option<NaiveDate> = match input_through {
        Some(raw) => {
            let parsed = parse_date(raw, "throughDate")?;
            if parsed < start {
                return Err("throughDate cannot be earlier than period start".into());
            }
            if parsed > period_last {
                return Err("throughDate cannot be later than the period's last day".into());
            }
            if parsed > today_date {
                return Err("throughDate cannot be in the future".into());
            }
            Some(parsed)
        }
        None => {
            if today_date < start {
                None
            } else {
                Some((today_date - Duration::days(1)).min(period_last))
            }
        }
    };
    let mut includes_incomplete_day = false;
    if include_today && today_date >= start && today_date <= period_last {
        if through.is_none() || today_date > through.unwrap() {
            through = Some(today_date);
            includes_incomplete_day = true;
        }
    }
    let slice_end = through;
    let slice_has_days = slice_end.is_some();
    let slice_last = slice_end.unwrap_or(start - Duration::days(1));

    let tree = crate::categories::load_task_category_tree()?;
    let category_index = build_category_index(&tree);
    let tasks = load_period_tasks(
        connection,
        &period.summary.start_date,
        &period.summary.end_date_exclusive,
    )?;
    let targets = load_targets(connection, period_id)?;

    // Precompute per-base membership.
    let mut base_membership: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
    let mut row_incomplete: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for target in &targets {
        if target.is_group {
            continue;
        }
        let mut set = BTreeSet::new();
        let mut notes = Vec::new();
        match &target.category_id {
            Some(category_id) => {
                if !category_index.known.contains(category_id) {
                    notes.push(format!(
                        "Категория {} отсутствует в текущем дереве категорий.",
                        category_id
                    ));
                }
                for task in &tasks {
                    if task_matches_base(task, category_id, &target.exclusions, &category_index) {
                        set.insert(task.id);
                    }
                }
                for (kind, reference) in &target.exclusions {
                    if kind == "category" && !category_index.known.contains(reference) {
                        notes.push(format!(
                            "Исключённая категория {} отсутствует в дереве.",
                            reference
                        ));
                    }
                    if kind == "project" {
                        let exists: bool = connection
                            .query_row(
                                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
                                [reference.parse::<i64>().unwrap_or(-1)],
                                |row| row.get(0),
                            )
                            .map_err(|error| {
                                format!("failed to validate project exclusion: {error}")
                            })?;
                        if !exists {
                            notes.push(format!("Исключённый проект {} отсутствует.", reference));
                        }
                    }
                }
            }
            None => {
                notes.push("У строки нет категории.".into());
            }
        }
        if !notes.is_empty() {
            row_incomplete.insert(target.id, notes);
        }
        base_membership.insert(target.id, set);
    }
    // Group membership = union of member base sets.
    for target in &targets {
        if !target.is_group {
            continue;
        }
        let mut set = BTreeSet::new();
        let mut notes = Vec::new();
        for member in &target.members {
            match base_membership.get(member) {
                Some(member_set) => {
                    set.extend(member_set.iter().copied());
                }
                None => notes.push(format!("Участник группы {} отсутствует.", member)),
            }
        }
        if !notes.is_empty() {
            row_incomplete.insert(target.id, notes);
        }
        base_membership.insert(target.id, set);
    }

    // Overall facts.
    let total_fact: i64 = tasks.iter().map(|t| t.minutes).sum();
    let today_fact: i64 = tasks
        .iter()
        .filter(|t| t.date == today)
        .map(|t| t.minutes)
        .sum();
    let slice_tasks: Vec<TaskFact> = match slice_end {
        Some(end) => tasks
            .iter()
            .filter(|t| {
                t.date.as_str() >= period.summary.start_date.as_str()
                    && t.date.as_str() <= end.format("%Y-%m-%d").to_string().as_str()
            })
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    let slice_fact_total: i64 = slice_tasks.iter().map(|t| t.minutes).sum();
    let slice_record_count = slice_tasks.len() as i64;

    // Budget sums over base targets only.
    let committed: i64 = targets
        .iter()
        .filter(|t| !t.is_group && matches!(t.mode.as_str(), "minimum" | "reference"))
        .map(|t| t.target_minutes)
        .sum();
    let maximum_ceiling: i64 = targets
        .iter()
        .filter(|t| !t.is_group && t.mode == "maximum")
        .map(|t| t.target_minutes)
        .sum();
    let calendar_minutes = period.summary.calendar_minutes;
    let effective_available = period.summary.effective_available_minutes;
    let reserved = period.summary.reserved_minutes;
    let free = effective_available - reserved - committed;
    let deficit = (-free).max(0);
    let partial_budget = period.summary.available_minutes.is_some()
        && period.summary.available_minutes.unwrap() < calendar_minutes;
    if deficit > 0 {
        warnings.push(json!({
            "code": "BUDGET_DEFICIT",
            "message": format!("Минимумы и ориентиры не помещаются в бюджет: дефицит {} мин.", deficit)
        }));
    }
    if partial_budget {
        warnings.push(json!({
            "code": "PARTIAL_FIRST_DAY",
            "message": "Бюджет уменьшен относительно календарной ёмкости: факт за полные даты и записи первой даты показаны отдельно, их охват может не совпадать с бюджетом."
        }));
    }
    let first_day_str = period.summary.start_date.clone();
    let first_day_tasks: Vec<&TaskFact> =
        tasks.iter().filter(|t| t.date == first_day_str).collect();
    let first_day_fact: i64 = first_day_tasks.iter().map(|t| t.minutes).sum();
    let first_day_records = first_day_tasks.len() as i64;
    if partial_budget && first_day_fact > 0 {
        warnings.push(json!({
            "code": "FIRST_DAY_COVERAGE",
            "firstDayDate": first_day_str,
            "firstDayFactMinutes": first_day_fact,
            "firstDayRecordCount": first_day_records,
            "message": format!("За первую дату {} учтено {} мин — показано отдельно от факта за полные даты.", first_day_str, first_day_fact)
        }));
        if first_day_fact > effective_available {
            warnings.push(json!({
                "code": "FIRST_DAY_EXCEEDS_AVAILABLE",
                "firstDayDate": first_day_str,
                "firstDayFactMinutes": first_day_fact,
                "availableMinutes": effective_available,
                "message": "Факт первой даты превышает доступное время частичного плана."
            }));
        }
    }
    // Historical over-24h days.
    let mut day_totals: BTreeMap<String, i64> = BTreeMap::new();
    for task in &tasks {
        *day_totals.entry(task.date.clone()).or_default() += task.minutes;
    }
    let over_limit_days: Vec<String> = day_totals
        .iter()
        .filter(|(_, minutes)| **minutes > 1440)
        .map(|(date, _)| date.clone())
        .collect();
    if !over_limit_days.is_empty() {
        warnings.push(json!({
            "code": "HISTORICAL_DAY_OVER_LIMIT",
            "dates": over_limit_days,
            "message": "Есть дни с историческим превышением 24 часов; суммы не усекаются."
        }));
    }

    // Shares across base targets with positive target minutes.
    let base_target_sum: i64 = targets
        .iter()
        .filter(|t| !t.is_group && t.target_minutes > 0)
        .map(|t| t.target_minutes)
        .sum();

    // All days of the period.
    let mut all_days: Vec<NaiveDate> = Vec::new();
    {
        let mut day = start;
        while day < end_exclusive {
            all_days.push(day);
            day += Duration::days(1);
        }
    }

    let mut rows = Vec::new();
    let mut target_task_sets: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
    for target in &targets {
        let task_set = base_membership.get(&target.id).cloned().unwrap_or_default();
        target_task_sets.insert(target.id, task_set.clone());
        let mut fact = 0i64;
        let mut today_row_fact = 0i64;
        let mut last_record_date: Option<String> = None;
        for task in &tasks {
            if task_set.contains(&task.id) {
                if task.date.as_str() <= slice_last.format("%Y-%m-%d").to_string().as_str()
                    && slice_has_days
                {
                    fact += task.minutes;
                }
                if task.date == today {
                    today_row_fact += task.minutes;
                }
                if last_record_date
                    .as_deref()
                    .map_or(true, |current| task.date.as_str() > current)
                {
                    last_record_date = Some(task.date.clone());
                }
            }
        }
        // Weights.
        let total_weight: i64 = all_days.iter().map(|day| target.weight_for(day)).sum();
        let elapsed_weight: i64 = if slice_has_days {
            all_days
                .iter()
                .filter(|day| **day <= slice_last)
                .map(|day| target.weight_for(day))
                .sum()
        } else {
            0
        };
        let future_days: Vec<NaiveDate> = all_days
            .iter()
            .filter(|day| **day > slice_last)
            .copied()
            .collect();
        let future_weight: i64 = future_days.iter().map(|day| target.weight_for(day)).sum();
        let future_positive_days: i64 = future_days
            .iter()
            .filter(|day| target.weight_for(day) > 0)
            .count() as i64;

        let expected = if total_weight > 0 {
            div_round(
                target.target_minutes as i128 * elapsed_weight as i128,
                total_weight as i128,
            )
        } else {
            0
        };
        let deviation = if total_weight > 0 && slice_has_days {
            div_round(
                fact as i128 * total_weight as i128
                    - target.target_minutes as i128 * elapsed_weight as i128,
                total_weight as i128,
            )
        } else {
            0
        };
        let remaining = (target.target_minutes - fact).max(0);
        let unused_limit = if target.mode == "maximum" {
            Some((target.target_minutes - fact).max(0))
        } else {
            None
        };
        let exceeded = target.mode == "maximum" && fact > target.target_minutes;

        let (forecast, forecast_reason): (Option<i64>, Option<&str>) = if total_weight <= 0 {
            (None, Some("no_schedule"))
        } else if slice_record_count == 0 {
            (None, Some("no_journal_records"))
        } else if elapsed_weight <= 0 {
            (None, Some("no_elapsed_weight"))
        } else if slice_has_days && slice_last >= period_last {
            // Finished period: fact without forecast.
            (None, Some("period_finished"))
        } else {
            (
                Some(div_round(
                    fact as i128 * total_weight as i128,
                    elapsed_weight as i128,
                )),
                None,
            )
        };
        let average_required = if future_positive_days > 0 && slice_has_days {
            Some(div_round(remaining as i128, future_positive_days as i128))
        } else {
            None
        };
        let next_day_required = if future_weight > 0 && slice_has_days && !future_days.is_empty() {
            let next_weight = target.weight_for(&future_days[0]);
            Some(div_round(
                remaining as i128 * next_weight as i128,
                future_weight as i128,
            ))
        } else {
            None
        };

        let (status, status_text) = if target.mode == "maximum" {
            if exceeded {
                ("exceeded", "превышено".to_string())
            } else if forecast.is_some_and(|value| value > target.target_minutes) {
                ("above_pace", "расход выше темпа".to_string())
            } else if slice_has_days && slice_record_count > 0 {
                ("within_limit", "в пределах лимита".to_string())
            } else {
                ("no_data", "нет данных".to_string())
            }
        } else if slice_has_days && fact >= target.target_minutes && target.target_minutes > 0 {
            ("achieved", "достигнуто".to_string())
        } else if !slice_has_days || slice_record_count == 0 {
            ("no_data", "нет записей за период".to_string())
        } else if target.mode == "reference" {
            if deviation >= 0 {
                ("above_pace", "выше темпа".to_string())
            } else {
                ("below_pace", "ниже темпа".to_string())
            }
        } else if deviation >= 0 {
            ("ahead", "опережение".to_string())
        } else {
            ("behind", "отставание".to_string())
        };

        // Cumulative series.
        let mut series = Vec::with_capacity(all_days.len());
        let mut cumulative_expected_rounded = 0i64;
        let mut cumulative_actual = 0i64;
        let mut cumulative_forecast_prev = fact; // at slice point
        let mut cumulative_weight = 0i64;
        for day in &all_days {
            let day_str = day.format("%Y-%m-%d").to_string();
            let weight = target.weight_for(day);
            cumulative_weight += weight;
            let expected_rounded = if total_weight > 0 {
                div_round(
                    target.target_minutes as i128 * cumulative_weight as i128,
                    total_weight as i128,
                )
            } else {
                0
            };
            let daily_expected = expected_rounded - cumulative_expected_rounded;
            cumulative_expected_rounded = expected_rounded;
            let day_actual: i64 = tasks
                .iter()
                .filter(|task| task.date == day_str && task_set.contains(&task.id))
                .map(|task| task.minutes)
                .sum();
            cumulative_actual += day_actual;
            let forecast_cumulative = if let Some(forecast_end) = forecast {
                if slice_has_days && *day <= slice_last {
                    Some(cumulative_actual)
                } else if slice_has_days && total_weight > elapsed_weight {
                    let remaining_weight = total_weight - elapsed_weight;
                    let gained_weight = cumulative_weight - elapsed_weight;
                    Some(if gained_weight <= 0 {
                        fact
                    } else if gained_weight >= remaining_weight {
                        forecast_end
                    } else {
                        fact + div_round(
                            (forecast_end - fact) as i128 * gained_weight as i128,
                            remaining_weight as i128,
                        )
                    })
                } else {
                    None
                }
            } else {
                None
            };
            let _ = &mut cumulative_forecast_prev;
            series.push(json!({
                "date": day_str,
                "weight": weight,
                "dailyExpectedMinutes": daily_expected,
                "expectedCumulativeMinutes": expected_rounded,
                "dailyActualMinutes": day_actual,
                "actualCumulativeMinutes": cumulative_actual,
                "forecastCumulativeMinutes": forecast_cumulative,
            }));
        }

        // Days without records since last record or since slice start.
        let days_without_records: i64 = if slice_has_days {
            all_days
                .iter()
                .filter(|day| **day <= slice_last)
                .filter(|day| {
                    let day_str = day.format("%Y-%m-%d").to_string();
                    !tasks
                        .iter()
                        .any(|task| task.date == day_str && task_set.contains(&task.id))
                })
                .count() as i64
        } else {
            0
        };

        let incomplete_notes = row_incomplete.get(&target.id).cloned().unwrap_or_default();
        let mut row_warnings = Vec::new();
        if !incomplete_notes.is_empty() {
            row_warnings.push(json!({"code": "INCOMPLETE_FILTER", "messages": incomplete_notes}));
        }
        if let Some(rule) = &target.unresolved_rule {
            row_warnings.push(json!({"code": "UNRESOLVED_RULE", "message": rule}));
        }
        let planned_share = if base_target_sum > 0 && !target.is_group {
            Some(div_round(
                target.target_minutes as i128 * 100,
                base_target_sum as i128,
            ))
        } else {
            None
        };
        let fact_share = {
            let base_fact_sum: i64 = targets
                .iter()
                .filter(|t| !t.is_group)
                .map(|t| {
                    base_membership
                        .get(&t.id)
                        .map(|set| {
                            tasks
                                .iter()
                                .filter(|task| {
                                    set.contains(&task.id)
                                        && slice_has_days
                                        && task.date.as_str()
                                            <= slice_last.format("%Y-%m-%d").to_string().as_str()
                                })
                                .map(|task| task.minutes)
                                .sum::<i64>()
                        })
                        .unwrap_or(0)
                })
                .sum();
            if base_fact_sum > 0 && !target.is_group {
                Some(div_round(fact as i128 * 100, base_fact_sum as i128))
            } else {
                None
            }
        };
        let percent_of_plan = if target.target_minutes > 0 {
            Some(div_round(fact as i128 * 100, target.target_minutes as i128))
        } else {
            None
        };

        let mut row = json!({
            "targetId": target.id.to_string(),
            "title": target.title,
            "mode": target.mode,
            "categoryId": target.category_id,
            "isGroup": target.is_group,
            "members": target.members.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
            "targetMinutes": target.target_minutes,
            "factMinutes": fact,
            "todayFactMinutes": today_row_fact,
            "expectedMinutes": expected,
            "deviationMinutes": deviation,
            "remainingMinutes": remaining,
            "unusedLimitMinutes": unused_limit,
            "forecastMinutes": forecast,
            "forecastAvailable": forecast.is_some(),
            "forecastReason": forecast_reason,
            "averageRequiredPerDay": average_required,
            "nextDayRequiredMinutes": next_day_required,
            "futurePositiveDays": future_positive_days,
            "weightTotal": total_weight,
            "weightElapsed": elapsed_weight,
            "weightFuture": future_weight,
            "status": status,
            "statusText": status_text,
            "percentOfPlan": percent_of_plan,
            "plannedSharePercent": planned_share,
            "factSharePercent": fact_share,
            "lastRecordDate": last_record_date,
            "daysWithoutRecords": days_without_records,
            "customSchedule": target.has_custom_schedule(),
            "notes": target.notes,
            "unresolvedRule": target.unresolved_rule,
            "includedRule": target.category_id.clone().map(|category_id| {
                format!("{} и потомки", category_index.labels.get(&category_id).cloned().unwrap_or_else(|| category_id.clone()))
            }).or_else(|| Some(format!("Объединение {} базовых строк", target.members.len()))),
            "exclusions": target.exclusions.iter().map(|(kind, reference)| json!({"kind": kind, "referenceId": reference})).collect::<Vec<_>>(),
            "incomplete": !incomplete_notes.is_empty(),
            "warnings": row_warnings,
            "series": series,
        });
        if target.is_group {
            row["members"] = json!(target
                .members
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>());
        }
        rows.push(row);
    }

    // Tasks outside all base norms.
    let mut covered: BTreeSet<i64> = BTreeSet::new();
    for target in &targets {
        if !target.is_group {
            if let Some(set) = base_membership.get(&target.id) {
                covered.extend(set.iter().copied());
            }
        }
    }
    let outside_tasks: BTreeSet<i64> = tasks
        .iter()
        .filter(|task| !covered.contains(&task.id))
        .map(|task| task.id)
        .collect();
    let outside_slice_minutes: i64 = tasks
        .iter()
        .filter(|task| {
            outside_tasks.contains(&task.id)
                && slice_has_days
                && task.date.as_str() <= slice_last.format("%Y-%m-%d").to_string().as_str()
        })
        .map(|task| task.minutes)
        .sum();
    let outside_slice_count = tasks
        .iter()
        .filter(|task| {
            outside_tasks.contains(&task.id)
                && slice_has_days
                && task.date.as_str() <= slice_last.format("%Y-%m-%d").to_string().as_str()
        })
        .count();

    // Journal profile.
    let journal_min: Option<String> = connection
        .query_row("SELECT MIN(date) FROM tasks", [], |row| row.get(0))
        .map_err(|error| format!("failed to read journal profile: {error}"))?;
    let journal_max: Option<String> = connection
        .query_row("SELECT MAX(date) FROM tasks", [], |row| row.get(0))
        .map_err(|error| format!("failed to read journal profile: {error}"))?;

    let slice_days_count = if slice_has_days {
        (slice_last - start).num_days() + 1
    } else {
        0
    };
    let remaining_days = (period_last - slice_last).num_days().max(0);

    let first_day_excluded_from_slice_note = if slice_has_days && slice_last == start {
        true
    } else {
        false
    };

    let document = json!({
        "periodId": period_id.to_string(),
        "title": period.summary.title,
        "startDate": period.summary.start_date,
        "endDate": period.summary.end_date,
        "endDateExclusive": period.summary.end_date_exclusive,
        "today": today,
        "throughDate": slice_end.map(|d| d.format("%Y-%m-%d").to_string()),
        "includeToday": include_today,
        "includesIncompleteDay": includes_incomplete_day,
        "sliceDays": slice_days_count,
        "calendarDays": period.summary.calendar_days,
        "elapsedDays": period.summary.elapsed_days,
        "remainingDays": remaining_days,
        "periodStatus": period.summary.status,
        "reportStatus": period.summary.report_status,
        "periodRevision": period.summary.revision,
        "totalFactMinutes": total_fact,
        "todayFactMinutes": today_fact,
        "sliceFactMinutes": slice_fact_total,
        "sliceRecordCount": slice_record_count,
        "outsideNormMinutes": outside_slice_minutes,
        "outsideNormCount": outside_slice_count,
        "budget": {
            "calendarMinutes": calendar_minutes,
            "availableMinutes": period.summary.available_minutes,
            "effectiveAvailableMinutes": effective_available,
            "reservedMinutes": reserved,
            "committedMinutes": committed,
            "freeMinutes": free,
            "deficitMinutes": deficit,
            "maximumCeilingMinutes": maximum_ceiling,
            "partialFirstDay": partial_budget,
            "factLabel": if partial_budget { "Факт за полные даты" } else { "Факт" },
        },
        "dataProfile": {
            "journalMinDate": journal_min,
            "journalMaxDate": journal_max,
            "sliceRecordCount": slice_record_count,
            "sliceFactMinutes": slice_fact_total,
            "firstDayDate": period.summary.start_date,
            "firstDayFactMinutes": first_day_fact,
            "firstDayRecordCount": first_day_records,
            "singleDaySlice": first_day_excluded_from_slice_note,
        },
        "rows": rows,
        "warnings": warnings,
    });
    Ok(ComputedProgress {
        document,
        slice_tasks,
        target_tasks: target_task_sets,
        outside_tasks,
    })
}

pub fn load_progress(input: ProgressInput) -> Result<Value, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_progress_on(&connection, &input)
}

pub(crate) fn load_progress_on(
    connection: &Connection,
    input: &ProgressInput,
) -> Result<Value, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let today = crate::goals::types::today_local();
    let computed = compute(
        connection,
        period_id,
        input.through_date.as_deref(),
        input.include_today,
        &today,
    )?;
    Ok(computed.document)
}

pub fn load_progress_records(input: ProgressRecordsInput) -> Result<Value, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_progress_records_on(&connection, &input)
}

pub(crate) fn load_progress_records_on(
    connection: &Connection,
    input: &ProgressRecordsInput,
) -> Result<Value, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let today = crate::goals::types::today_local();
    let computed = compute(
        &connection,
        period_id,
        input.through_date.as_deref(),
        input.include_today,
        &today,
    )?;
    let limit = input.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err("limit must be between 1 and 200".into());
    }
    let tree = crate::categories::load_task_category_tree()?;
    let mut labels = BTreeMap::new();
    fn collect_labels(nodes: &[TaskCategoryNode], labels: &mut BTreeMap<String, String>) {
        for node in nodes {
            labels.insert(node.id.clone(), node.label.clone());
            if let Some(children) = &node.children {
                collect_labels(children, labels);
            }
        }
    }
    collect_labels(&tree, &mut labels);

    let target_filter: Option<BTreeSet<i64>> = match &input.target_id {
        Some(raw) => {
            let parsed = raw
                .trim()
                .parse::<i64>()
                .map_err(|_| "invalid targetId".to_string())?;
            let set = computed
                .target_tasks
                .get(&parsed)
                .cloned()
                .ok_or_else(|| format!("target id {parsed} does not exist in this period"))?;
            Some(set)
        }
        None => None,
    };
    let through = computed.document["throughDate"]
        .as_str()
        .map(str::to_string);
    let mut items: Vec<Value> = Vec::new();
    for task in &computed.slice_tasks {
        let in_target = match (&target_filter, input.outside_only) {
            (Some(set), _) => set.contains(&task.id),
            (None, true) => computed.outside_tasks.contains(&task.id),
            (None, false) => true,
        };
        if !in_target {
            continue;
        }
        let goal_ids = crate::goals::load_task_goal_ids(connection, task.id)?;
        items.push(json!({
            "taskId": task.id.to_string(),
            "taskDate": task.date,
            "durationMinutes": task.minutes,
            "categoryId": task.category_id,
            "categoryLabel": labels.get(&task.category_id).cloned().unwrap_or_else(|| task.category_id.clone()),
            "projectId": task.project_id.map(|id| id.to_string()),
            "projectLabel": task.project_label,
            "note": task.note,
            "goalIds": goal_ids,
            "outsideNorms": computed.outside_tasks.contains(&task.id),
        }));
    }
    let binding = json!({
        "periodId": period_id.to_string(),
        "throughDate": through,
        "targetId": input.target_id,
        "outsideOnly": input.outside_only,
        "taskIds": items.iter().map(|item| item["taskId"].clone()).collect::<Vec<_>>(),
    });
    let revision = hash_json(&binding)?;
    let offset = parse_cursor(input.cursor.as_deref(), &revision)?;
    if offset > items.len() {
        return Err("INVALID_INPUT: invalid cursor".into());
    }
    let end = (offset + limit).min(items.len());
    let page = items[offset..end].to_vec();
    let next_cursor = (end < items.len()).then(|| format!("{revision}:{end}"));
    Ok(json!({
        "items": page,
        "nextCursor": next_cursor,
        "totalMinutes": items.iter().map(|item| item["durationMinutes"].as_i64().unwrap_or(0)).sum::<i64>(),
        "totalCount": items.len(),
        "throughDate": through,
    }))
}

fn parse_cursor(cursor: Option<&str>, revision: &str) -> Result<usize, String> {
    let Some(cursor) = cursor else {
        return Ok(0);
    };
    let (hash, offset) = cursor
        .split_once(':')
        .ok_or("INVALID_INPUT: invalid cursor")?;
    if hash != revision {
        return Err("INVALID_INPUT: cursor no longer matches query".into());
    }
    offset
        .parse::<usize>()
        .map_err(|_| "INVALID_INPUT: invalid cursor".to_string())
}

/// Exposes the computed document to the report module.
pub(crate) fn compute_progress_document(
    connection: &Connection,
    period_id: i64,
    through_date: Option<&str>,
    include_today: bool,
    today: &str,
) -> Result<Value, String> {
    Ok(compute(connection, period_id, through_date, include_today, today)?.document)
}
