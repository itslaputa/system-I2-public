use super::types::*;
use crate::goals::types::now_rfc3339;
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const PLANNING_FORMAT_VERSION: i64 = 1;

pub fn list_periods(input: PeriodListInput) -> Result<Vec<PlanningPeriodSummary>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    list_periods_from_connection(&connection, &input)
}

pub(crate) fn list_periods_from_connection(
    connection: &Connection,
    input: &PeriodListInput,
) -> Result<Vec<PlanningPeriodSummary>, String> {
    let today = crate::goals::types::today_local();
    let mut statement = connection
        .prepare(
            "SELECT id, title, start_date, end_exclusive, available_minutes, reserved_minutes,
                    locked, archived_at, revision
             FROM planning_periods ORDER BY start_date ASC, id ASC",
        )
        .map_err(|error| format!("failed to prepare period list: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)? != 0,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, i64>(8)?,
            ))
        })
        .map_err(|error| format!("failed to query periods: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read periods: {error}"))?;
    let mut items = Vec::new();
    for row in rows {
        if !input.include_archived && row.7.is_some() {
            continue;
        }
        items.push(build_summary(connection, row, &today)?);
    }
    Ok(items)
}

fn build_summary(
    connection: &Connection,
    row: (
        i64,
        String,
        String,
        String,
        Option<i64>,
        i64,
        bool,
        Option<String>,
        i64,
    ),
    today: &str,
) -> Result<PlanningPeriodSummary, String> {
    let (
        id,
        title,
        start_date,
        end_exclusive,
        available_minutes,
        reserved_minutes,
        locked,
        archived_at,
        revision,
    ) = row;
    let start = parse_date(&start_date, "startDate")?;
    let end = parse_date(&end_exclusive, "endDate")?;
    let today_date = parse_date(today, "today")?;
    let calendar_days = (end - start).num_days();
    let calendar_minutes = calendar_days * 1440;
    let effective_available_minutes = available_minutes.unwrap_or(calendar_minutes);
    let end_date = (end - Duration::days(1)).format("%Y-%m-%d").to_string();
    let status = if archived_at.is_some() {
        "archived"
    } else if today < start_date.as_str() {
        "upcoming"
    } else if today >= end_exclusive.as_str() {
        "ended"
    } else {
        "active"
    };
    let latest_report_version: Option<i64> = connection
        .query_row(
            "SELECT MAX(version) FROM planning_reports WHERE period_id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|error| format!("failed to read report versions: {error}"))?;
    let report_status = match latest_report_version {
        Some(_) => "saved",
        None if today >= end_exclusive.as_str() => "needs_report",
        None => "draft",
    };
    let elapsed_days = if today_date < start {
        0
    } else if today_date >= end {
        calendar_days
    } else {
        (today_date - start).num_days()
    };
    let progress_percent = if calendar_days == 0 {
        0
    } else {
        (elapsed_days * 100 / calendar_days).clamp(0, 100)
    };
    Ok(PlanningPeriodSummary {
        id: id.to_string(),
        title,
        start_date,
        end_date_exclusive: end_exclusive,
        end_date,
        calendar_days,
        calendar_minutes,
        available_minutes,
        effective_available_minutes,
        reserved_minutes,
        locked,
        archived_at,
        revision,
        status: status.to_string(),
        report_status: report_status.to_string(),
        latest_report_version,
        elapsed_days,
        progress_percent,
        today: today.to_string(),
    })
}

pub fn load_period(input: PeriodIdInput) -> Result<PlanningPeriodDetail, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_period_detail_from_connection(&connection, &input.period_id)
}

pub(crate) fn load_period_detail_from_connection(
    connection: &Connection,
    period_id: &str,
) -> Result<PlanningPeriodDetail, String> {
    let parsed = parse_period_id(period_id)?;
    let today = crate::goals::types::today_local();
    let row = connection
        .query_row(
            "SELECT id, title, start_date, end_exclusive, available_minutes, reserved_minutes,
                    locked, archived_at, revision, focus, notes, created_at, updated_at
             FROM planning_periods WHERE id=?1",
            [parsed],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)? != 0,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("failed to load period {parsed}: {error}"))?
        .ok_or_else(|| format!("period id {parsed} does not exist"))?;
    let summary = build_summary(
        connection,
        (
            row.0,
            row.1.clone(),
            row.2.clone(),
            row.3.clone(),
            row.4,
            row.5,
            row.6,
            row.7.clone(),
            row.8,
        ),
        &today,
    )?;
    let items = load_period_items(connection, parsed)?;
    let targets = load_period_targets(connection, parsed)?;
    let comments = super::comments::load_period_comments(connection, parsed, "plan")?;
    let draft = load_report_draft(connection, parsed)?;
    Ok(PlanningPeriodDetail {
        summary,
        focus: row.9,
        notes: row.10,
        created_at: row.11,
        updated_at: row.12,
        items,
        targets,
        comments,
        draft,
    })
}

pub(crate) fn load_period_items(
    connection: &Connection,
    period_id: i64,
) -> Result<Vec<PlanningItem>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, kind, title, due_date, done, position FROM planning_items
             WHERE period_id=?1 ORDER BY position ASC, id ASC",
        )
        .map_err(|error| format!("failed to prepare period items: {error}"))?;
    let items = statement
        .query_map([period_id], |row| {
            Ok(PlanningItem {
                id: row.get::<_, i64>(0)?.to_string(),
                kind: row.get(1)?,
                title: row.get(2)?,
                due_date: row.get(3)?,
                done: row.get::<_, i64>(4)? != 0,
                position: row.get(5)?,
            })
        })
        .map_err(|error| format!("failed to query period items: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read period items: {error}"))?;
    Ok(items)
}

pub(crate) fn load_period_targets(
    connection: &Connection,
    period_id: i64,
) -> Result<Vec<PlanningTarget>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, period_id, title, mode, target_minutes, category_id, is_group, position,
                    notes, unresolved_rule
             FROM planning_targets WHERE period_id=?1 ORDER BY position ASC, id ASC",
        )
        .map_err(|error| format!("failed to prepare period targets: {error}"))?;
    let rows = statement
        .query_map([period_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, i64>(6)? != 0,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
            ))
        })
        .map_err(|error| format!("failed to query period targets: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read period targets: {error}"))?;
    let mut targets = Vec::with_capacity(rows.len());
    for (
        id,
        period,
        title,
        mode,
        target_minutes,
        category_id,
        is_group,
        position,
        notes,
        unresolved_rule,
    ) in rows
    {
        let members = if is_group {
            load_group_members(connection, id)?
        } else {
            Vec::new()
        };
        let exclusions = load_target_exclusions(connection, id)?;
        let weights = load_target_weights(connection, id)?;
        targets.push(PlanningTarget {
            id: id.to_string(),
            period_id: period.to_string(),
            title,
            mode,
            target_minutes,
            category_id,
            is_group,
            position,
            notes,
            unresolved_rule,
            members: members.into_iter().map(|id| id.to_string()).collect(),
            exclusions,
            weights,
        });
    }
    Ok(targets)
}

fn load_group_members(connection: &Connection, group_id: i64) -> Result<Vec<i64>, String> {
    let mut statement = connection
        .prepare("SELECT member_id FROM planning_members WHERE group_id=?1 ORDER BY member_id")
        .map_err(|error| format!("failed to prepare group members: {error}"))?;
    let rows = statement
        .query_map([group_id], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("failed to query group members: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read group members: {error}"))?;
    Ok(rows)
}

fn load_target_exclusions(
    connection: &Connection,
    target_id: i64,
) -> Result<Vec<ExclusionItem>, String> {
    let mut statement = connection
        .prepare(
            "SELECT kind, reference_id FROM planning_exclusions WHERE target_id=?1 ORDER BY kind, reference_id",
        )
        .map_err(|error| format!("failed to prepare target exclusions: {error}"))?;
    let rows = statement
        .query_map([target_id], |row| {
            Ok(ExclusionItem {
                kind: row.get(0)?,
                reference_id: row.get(1)?,
            })
        })
        .map_err(|error| format!("failed to query target exclusions: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read target exclusions: {error}"))?;
    Ok(rows)
}

fn load_target_weights(connection: &Connection, target_id: i64) -> Result<Vec<WeightItem>, String> {
    let mut statement = connection
        .prepare(
            "SELECT kind, day_key, weight FROM planning_weights WHERE target_id=?1 ORDER BY kind, day_key",
        )
        .map_err(|error| format!("failed to prepare target weights: {error}"))?;
    let rows = statement
        .query_map([target_id], |row| {
            Ok(WeightItem {
                kind: row.get(0)?,
                day_key: row.get(1)?,
                weight: row.get(2)?,
            })
        })
        .map_err(|error| format!("failed to query target weights: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read target weights: {error}"))?;
    Ok(rows)
}

pub fn create_period(input: PeriodCreateInput) -> Result<PlanningPeriodDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start period creation: {error}"))?;
    let detail = create_period_in_transaction(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit period creation: {error}"))?;
    Ok(detail)
}

pub fn create_period_in_transaction(
    transaction: &Transaction<'_>,
    input: &PeriodCreateInput,
    author: &str,
) -> Result<PlanningPeriodDetail, String> {
    let title = crate::storage::normalize_non_empty_text(&input.title, "title")?;
    let (start_date, end_exclusive) = normalize_period_dates(&input.start_date, &input.end_date)?;
    let focus = crate::storage::normalize_optional_text(input.focus.clone());
    let notes = crate::storage::normalize_optional_text(input.notes.clone());
    let reserved_minutes = input.reserved_minutes.unwrap_or(0);
    if reserved_minutes < 0 {
        return Err("reservedMinutes cannot be negative".into());
    }
    let available_minutes = validate_budget(
        &start_date,
        &end_exclusive,
        input.available_minutes,
        reserved_minutes,
    )?;
    let now = now_rfc3339();
    transaction
        .execute(
            "INSERT INTO planning_periods (title, start_date, end_exclusive, focus, notes,
                available_minutes, reserved_minutes, locked, revision, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 1, ?8, ?8)",
            params![
                title,
                start_date,
                end_exclusive,
                focus,
                notes,
                available_minutes,
                reserved_minutes,
                now
            ],
        )
        .map_err(|error| format!("failed to insert period: {error}"))?;
    let period_id = transaction.last_insert_rowid();
    replace_period_items(
        transaction,
        period_id,
        &start_date,
        &end_exclusive,
        &input.items,
    )?;
    replace_period_targets(
        transaction,
        period_id,
        &start_date,
        &end_exclusive,
        &input.targets,
    )?;
    write_period_revision(transaction, period_id, 1, author)?;
    load_period_detail_from_connection(transaction, &period_id.to_string())
}

pub fn update_period(input: PeriodUpdateInput) -> Result<PlanningPeriodDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start period update: {error}"))?;
    let author = crate::goals::types::normalize_author(input.author.as_deref());
    let detail = update_period_in_transaction(&transaction, &input, &author)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit period update: {error}"))?;
    Ok(detail)
}

pub(crate) fn update_period_in_transaction(
    transaction: &Transaction<'_>,
    input: &PeriodUpdateInput,
    author: &str,
) -> Result<PlanningPeriodDetail, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let current = load_period_detail_from_connection(transaction, &period_id.to_string())?;
    if let Some(expected) = input.expected_revision {
        if expected != current.summary.revision {
            return Err(format!(
                "STALE_REVISION: expected revision {expected}, current revision is {}",
                current.summary.revision
            ));
        }
    }
    if current.summary.locked {
        return Err(
            "REPORT_LOCKED: period report is finalized; reopen it for clarification first".into(),
        );
    }
    if current.summary.archived_at.is_some() {
        return Err("archived period cannot be edited; restore it first".into());
    }
    let title = match &input.title {
        Some(value) => crate::storage::normalize_non_empty_text(value, "title")?,
        None => current.summary.title.clone(),
    };
    let (start_date, end_exclusive) = match (&input.start_date, &input.end_date) {
        (None, None) => (
            current.summary.start_date.clone(),
            current.summary.end_date_exclusive.clone(),
        ),
        (Some(start), Some(end)) => normalize_period_dates(start, end)?,
        (Some(start), None) => {
            let end_date = current.summary.end_date.clone();
            normalize_period_dates(start, &end_date)?
        }
        (None, Some(end)) => normalize_period_dates(&current.summary.start_date, end)?,
    };
    let focus = match &input.focus {
        Some(value) => crate::storage::normalize_optional_text(value.clone()),
        None => current.focus.clone(),
    };
    let notes = match &input.notes {
        Some(value) => crate::storage::normalize_optional_text(value.clone()),
        None => current.notes.clone(),
    };
    let reserved_minutes = input
        .reserved_minutes
        .unwrap_or(current.summary.reserved_minutes);
    let available_minutes = match &input.available_minutes {
        Some(value) => *value,
        None => current.summary.available_minutes,
    };
    let available_minutes = validate_budget(
        &start_date,
        &end_exclusive,
        available_minutes,
        reserved_minutes,
    )?;

    let next_revision = current.summary.revision + 1;
    let now = now_rfc3339();
    // Explicit due dates outside the new range must be reviewed by the caller.
    if input.items.is_none() {
        let existing_items = load_period_items(transaction, period_id)?;
        let outside: Vec<String> = existing_items
            .iter()
            .filter(|item| {
                item.due_date.as_deref().is_some_and(|due| {
                    due < start_date.as_str() || due >= end_exclusive.as_str()
                })
            })
            .map(|item| item.title.clone())
            .collect();
        if !outside.is_empty() {
            return Err(format!(
                "review item dates before period change: {}",
                outside.join(", ")
            ));
        }
    }
    // Temporarily clear explicit item due dates that would fall outside the new range;
    // input.items replaces them below, otherwise the check above guarantees none are outside.
    transaction
        .execute(
            "UPDATE planning_items SET due_date = NULL WHERE period_id = ?1 AND due_date IS NOT NULL
               AND (due_date < ?2 OR due_date >= ?3)",
            params![period_id, start_date, end_exclusive],
        )
        .map_err(|error| format!("failed to clear out-of-range item dates: {error}"))?;
    transaction
        .execute(
            "UPDATE planning_periods SET title=?2, start_date=?3, end_exclusive=?4, focus=?5,
                notes=?6, available_minutes=?7, reserved_minutes=?8, revision=?9, updated_at=?10
             WHERE id=?1",
            params![
                period_id,
                title,
                start_date,
                end_exclusive,
                focus,
                notes,
                available_minutes,
                reserved_minutes,
                next_revision,
                now
            ],
        )
        .map_err(|error| format!("failed to update period: {error}"))?;

    if let Some(items) = &input.items {
        replace_period_items(transaction, period_id, &start_date, &end_exclusive, items)?;
    }
    if let Some(targets) = &input.targets {
        replace_period_targets(transaction, period_id, &start_date, &end_exclusive, targets)?;
    }
    write_period_revision(transaction, period_id, next_revision, author)?;
    load_period_detail_from_connection(transaction, &period_id.to_string())
}

pub fn archive_period(input: PeriodArchiveInput) -> Result<PlanningPeriodDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start period archive: {error}"))?;
    let result = archive_period_in_transaction(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit period archive: {error}"))?;
    Ok(result)
}

pub(crate) fn archive_period_in_transaction(
    transaction: &Connection,
    input: &PeriodArchiveInput,
    author: &str,
) -> Result<PlanningPeriodDetail, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let current = load_period_detail_from_connection(&transaction, &period_id.to_string())?;
    if let Some(expected) = input.expected_revision {
        if expected != current.summary.revision {
            return Err(format!(
                "STALE_REVISION: expected revision {expected}, current revision is {}",
                current.summary.revision
            ));
        }
    }
    let next_revision = current.summary.revision + 1;
    let now = now_rfc3339();
    if input.archived {
        transaction
            .execute(
                "UPDATE planning_periods SET archived_at=?2, revision=?3, updated_at=?2 WHERE id=?1",
                params![period_id, now, next_revision],
            )
            .map_err(|error| format!("failed to archive period: {error}"))?;
    } else {
        transaction
            .execute(
                "UPDATE planning_periods SET archived_at=NULL, revision=?3, updated_at=?2 WHERE id=?1",
                params![period_id, now, next_revision],
            )
            .map_err(|error| format!("failed to restore period: {error}"))?;
    }
    write_period_revision(transaction, period_id, next_revision, author)?;
    load_period_detail_from_connection(transaction, &period_id.to_string())
}

fn normalize_period_dates(
    start_raw: &str,
    end_inclusive_raw: &str,
) -> Result<(String, String), String> {
    let start = parse_date(start_raw, "startDate")?;
    let end_inclusive = parse_date(end_inclusive_raw, "endDate")?;
    if end_inclusive < start {
        return Err("endDate cannot be earlier than startDate".into());
    }
    let end_exclusive = end_inclusive
        .checked_add_signed(Duration::days(1))
        .ok_or("endDate is out of range")?;
    Ok((
        start.format("%Y-%m-%d").to_string(),
        end_exclusive.format("%Y-%m-%d").to_string(),
    ))
}

fn validate_budget(
    start_date: &str,
    end_exclusive: &str,
    available_minutes: Option<i64>,
    reserved_minutes: i64,
) -> Result<Option<i64>, String> {
    let start = parse_date(start_date, "startDate")?;
    let end = parse_date(end_exclusive, "endExclusive")?;
    let calendar_minutes = (end - start).num_days() * 1440;
    if reserved_minutes < 0 {
        return Err("reservedMinutes cannot be negative".into());
    }
    match available_minutes {
        None => {
            if reserved_minutes > calendar_minutes {
                return Err("reservedMinutes cannot exceed the calendar capacity".into());
            }
            Ok(None)
        }
        Some(available) => {
            if available < 0 {
                return Err("availableMinutes cannot be negative".into());
            }
            if available > calendar_minutes {
                return Err("availableMinutes cannot exceed the calendar capacity".into());
            }
            if reserved_minutes > available {
                return Err("reservedMinutes cannot exceed availableMinutes".into());
            }
            Ok(Some(available))
        }
    }
}

fn replace_period_items(
    transaction: &Transaction<'_>,
    period_id: i64,
    start_date: &str,
    end_exclusive: &str,
    items: &[ItemInput],
) -> Result<(), String> {
    transaction
        .execute("DELETE FROM planning_items WHERE period_id=?1", [period_id])
        .map_err(|error| format!("failed to clear period items: {error}"))?;
    for (index, item) in items.iter().enumerate() {
        let kind = match item.kind.as_str() {
            "priority" | "task" => item.kind.as_str(),
            other => return Err(format!("unknown planning item kind '{other}'")),
        };
        let title = crate::storage::normalize_non_empty_text(&item.title, "item title")?;
        let due_date = match &item.due_date {
            Some(value) if !value.trim().is_empty() => {
                let normalized = crate::storage::normalize_iso_date(value, "dueDate")?;
                if normalized.as_str() < start_date || normalized.as_str() >= end_exclusive {
                    return Err(format!(
                        "item '{title}' dueDate {normalized} is outside the planning period"
                    ));
                }
                Some(normalized)
            }
            _ => None,
        };
        transaction
            .execute(
                "INSERT INTO planning_items (period_id, kind, title, due_date, done, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    period_id,
                    kind,
                    title,
                    due_date,
                    if item.done { 1 } else { 0 },
                    index as i64
                ],
            )
            .map_err(|error| format!("failed to insert planning item: {error}"))?;
    }
    Ok(())
}

fn replace_period_targets(
    transaction: &Transaction<'_>,
    period_id: i64,
    start_date: &str,
    end_exclusive: &str,
    targets: &[TargetInput],
) -> Result<(), String> {
    let existing_ids: BTreeSet<i64> = {
        let mut statement = transaction
            .prepare("SELECT id FROM planning_targets WHERE period_id=?1")
            .map_err(|error| format!("failed to load targets: {error}"))?;
        let rows = statement
            .query_map([period_id], |row| row.get::<_, i64>(0))
            .map_err(|error| format!("failed to query targets: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("failed to read targets: {error}"))?;
        rows.into_iter().collect()
    };
    // Delete targets (cascades members/exclusions/weights) and recreate them.
    transaction
        .execute(
            "DELETE FROM planning_targets WHERE period_id=?1",
            [period_id],
        )
        .map_err(|error| format!("failed to clear planning targets: {error}"))?;
    let mut category_ids = BTreeSet::new();
    let mut base_ids = Vec::new();
    let mut group_inputs = Vec::new();
    for (index, target) in targets.iter().enumerate() {
        let mode = match target.mode.as_str() {
            "minimum" | "maximum" | "reference" => target.mode.as_str(),
            other => return Err(format!("unknown target mode '{other}'")),
        };
        let title = crate::storage::normalize_non_empty_text(&target.title, "target title")?;
        if target.target_minutes < 0 || (target.target_minutes == 0 && mode != "maximum") {
            return Err("targetMinutes must be positive (0 is allowed only for maximum)".into());
        }
        let is_group = target.category_id.is_none();
        if is_group && target.members.is_empty() {
            return Err(format!(
                "group '{title}' must contain at least one base target"
            ));
        }
        if !is_group {
            let category_id = target
                .category_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "categoryId cannot be empty".to_string())?;
            if !category_ids.insert(category_id.to_string()) {
                return Err(format!(
                    "category branch '{category_id}' is specified more than once in this plan"
                ));
            }
            if !target.members.is_empty() {
                return Err("base target cannot have members".into());
            }
        } else {
            group_inputs.push((index, target));
        }
        let notes = crate::storage::normalize_optional_text(target.notes.clone());
        let unresolved_rule =
            crate::storage::normalize_optional_text(target.unresolved_rule.clone());
        transaction
            .execute(
                "INSERT INTO planning_targets (period_id, title, mode, target_minutes, category_id,
                    position, notes, unresolved_rule)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    period_id,
                    title,
                    mode,
                    target.target_minutes,
                    target.category_id,
                    index as i64,
                    notes,
                    unresolved_rule
                ],
            )
            .map_err(|error| format!("failed to insert planning target: {error}"))?;
        let target_id = transaction.last_insert_rowid();
        if !is_group {
            base_ids.push(target_id);
            insert_exclusions(transaction, target_id, &target.exclusions)?;
            insert_weights(
                transaction,
                target_id,
                start_date,
                end_exclusive,
                &target.weights,
            )?;
        } else {
            let _ = &mut base_ids;
            // Members are validated after all base targets exist.
            let member_refs: Vec<String> = target.members.clone();
            // Store temporarily in a closure map by position; handled below.
            let _ = member_refs;
        }
    }
    // Second pass: group members are referenced by their position index in the
    // input `targets` list (0-based). This keeps the DTO stable before IDs exist.
    let mut id_by_position: BTreeMap<i64, i64> = BTreeMap::new();
    {
        let mut statement = transaction
            .prepare("SELECT id, position FROM planning_targets WHERE period_id=?1")
            .map_err(|error| format!("failed to load target positions: {error}"))?;
        let rows = statement
            .query_map([period_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|error| format!("failed to query target positions: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("failed to read target positions: {error}"))?;
        for (id, position) in rows {
            id_by_position.insert(position, id);
        }
    }
    for (index, target) in &group_inputs {
        let group_id = *id_by_position
            .get(&(*index as i64))
            .ok_or("failed to resolve group target")?;
        let mut member_ids = Vec::new();
        for member_ref in &target.members {
            let member_position: i64 = member_ref
                .trim()
                .parse()
                .map_err(|_| format!("invalid member index '{member_ref}'"))?;
            if member_position < 0 || member_position as usize >= targets.len() {
                return Err(format!(
                    "group member index {member_position} is outside the target list"
                ));
            }
            if member_position as usize == *index {
                return Err("group cannot contain itself".into());
            }
            let member_target = &targets[member_position as usize];
            if member_target.category_id.is_none() {
                return Err("groups cannot contain other groups".into());
            }
            let member_id = *id_by_position
                .get(&member_position)
                .ok_or_else(|| format!("member target {member_ref} does not exist"))?;
            if member_ids.contains(&member_id) {
                return Err("group members must be unique".into());
            }
            member_ids.push(member_id);
            transaction
                .execute(
                    "INSERT INTO planning_members (period_id, group_id, member_id) VALUES (?1, ?2, ?3)",
                    params![period_id, group_id, member_id],
                )
                .map_err(|error| format!("failed to insert group member: {error}"))?;
        }
        insert_exclusions(transaction, group_id, &target.exclusions)?;
        insert_weights(
            transaction,
            group_id,
            start_date,
            end_exclusive,
            &target.weights,
        )?;
    }
    let _ = (existing_ids, base_ids);
    Ok(())
}

fn insert_exclusions(
    transaction: &Connection,
    target_id: i64,
    exclusions: &[ExclusionInput],
) -> Result<(), String> {
    for exclusion in exclusions {
        let kind = match exclusion.kind.as_str() {
            "category" | "project" => exclusion.kind.as_str(),
            other => return Err(format!("unknown exclusion kind '{other}'")),
        };
        let reference_id = crate::storage::normalize_non_empty_text(
            &exclusion.reference_id,
            "exclusion referenceId",
        )?;
        transaction
            .execute(
                "INSERT OR IGNORE INTO planning_exclusions (target_id, kind, reference_id) VALUES (?1, ?2, ?3)",
                params![target_id, kind, reference_id],
            )
            .map_err(|error| format!("failed to insert target exclusion: {error}"))?;
    }
    Ok(())
}

fn insert_weights(
    transaction: &Connection,
    target_id: i64,
    start_date: &str,
    end_exclusive: &str,
    weights: &[WeightInput],
) -> Result<(), String> {
    if weights.is_empty() {
        return Ok(());
    }
    let weekday_weights: Vec<&WeightInput> =
        weights.iter().filter(|w| w.kind == "weekday").collect();
    let date_weights: Vec<&WeightInput> = weights.iter().filter(|w| w.kind == "date").collect();
    if weekday_weights.len() != weights.len() - date_weights.len() {
        return Err("unknown weight kind".into());
    }
    if !weekday_weights.is_empty() && weekday_weights.len() != 7 {
        return Err(
            "when weekday weights are defined, all seven ISO weekdays 1..7 are required".into(),
        );
    }
    let mut seen_weekdays = BTreeSet::new();
    for weight in &weekday_weights {
        if !matches!(
            weight.day_key.as_str(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7"
        ) {
            return Err(format!("invalid ISO weekday '{}'", weight.day_key));
        }
        if !(0..=1440).contains(&weight.weight) {
            return Err("weekday weight must be between 0 and 1440".into());
        }
        if !seen_weekdays.insert(weight.day_key.clone()) {
            return Err("weekday weight is repeated".into());
        }
        transaction
            .execute(
                "INSERT INTO planning_weights (target_id, kind, day_key, weight) VALUES (?1, 'weekday', ?2, ?3)",
                params![target_id, weight.day_key, weight.weight],
            )
            .map_err(|error| format!("failed to insert weekday weight: {error}"))?;
    }
    let mut seen_dates = BTreeSet::new();
    for weight in &date_weights {
        let normalized = crate::storage::normalize_iso_date(&weight.day_key, "weight date")?;
        if normalized.as_str() < start_date || normalized.as_str() >= end_exclusive {
            return Err(format!(
                "weight date {normalized} is outside the planning period"
            ));
        }
        if !(0..=1440).contains(&weight.weight) {
            return Err("date weight must be between 0 and 1440".into());
        }
        if !seen_dates.insert(normalized.clone()) {
            return Err("date weight is repeated".into());
        }
        transaction
            .execute(
                "INSERT INTO planning_weights (target_id, kind, day_key, weight) VALUES (?1, 'date', ?2, ?3)",
                params![target_id, normalized, weight.weight],
            )
            .map_err(|error| format!("failed to insert date weight: {error}"))?;
    }
    Ok(())
}

pub(crate) fn write_period_revision(
    connection: &Connection,
    period_id: i64,
    revision: i64,
    author: &str,
) -> Result<(), String> {
    let detail = load_period_detail_from_connection(connection, &period_id.to_string())?;
    let definition = json!({
        "title": detail.summary.title,
        "startDate": detail.summary.start_date,
        "endDateExclusive": detail.summary.end_date_exclusive,
        "focus": detail.focus,
        "notes": detail.notes,
        "availableMinutes": detail.summary.available_minutes,
        "reservedMinutes": detail.summary.reserved_minutes,
        "items": detail.items,
        "targets": detail.targets,
    });
    connection
        .execute(
            "INSERT INTO planning_revisions (period_id, revision, author, created_at, definition_json)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                period_id,
                revision,
                author,
                now_rfc3339(),
                definition.to_string()
            ],
        )
        .map_err(|error| format!("failed to write planning revision: {error}"))?;
    Ok(())
}

pub(crate) fn load_report_draft(
    connection: &Connection,
    period_id: i64,
) -> Result<Option<ReportDraft>, String> {
    connection
        .query_row(
            "SELECT period_id, revision, successes, obstacles, next_steps, author, updated_at
             FROM planning_report_drafts WHERE period_id=?1",
            [period_id],
            |row| {
                Ok(ReportDraft {
                    period_id: row.get::<_, i64>(0)?.to_string(),
                    revision: row.get(1)?,
                    successes: row.get(2)?,
                    obstacles: row.get(3)?,
                    next_steps: row.get(4)?,
                    author: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(|error| format!("failed to load report draft: {error}"))
}

pub(crate) fn parse_period_id(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("periodId cannot be empty".into());
    }
    trimmed
        .parse::<i64>()
        .map_err(|_| format!("invalid period id '{trimmed}'"))
}

pub(crate) fn parse_date(raw: &str, field: &str) -> Result<NaiveDate, String> {
    crate::goals::types::parse_date(raw, field)
}

/// Deterministic hash used for preview tokens and report snapshots.
pub(crate) fn hash_json(value: &serde_json::Value) -> Result<String, String> {
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    let mut digest = Sha256::new();
    digest.update(bytes);
    Ok(format!("{:x}", digest.finalize()))
}
