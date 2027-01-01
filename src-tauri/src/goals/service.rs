use super::decimal::{add_decimal, format_decimal, parse_decimal};
use super::types::*;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const GOAL_COLUMNS: &str =
    "id, title, direction_id, motivation, notes, due_date, kind, unit, scale,
    start_value, target_value, state, archived_at, revision, created_at, updated_at";

pub fn load_goal_list(input: GoalListInput) -> Result<GoalListResult, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_goal_list_from_connection(&connection, &input)
}

pub(crate) fn load_goal_list_from_connection(
    connection: &Connection,
    input: &GoalListInput,
) -> Result<GoalListResult, String> {
    let today = today_local();
    let mut statement = connection
        .prepare(&format!(
            "SELECT {GOAL_COLUMNS} FROM goals ORDER BY due_date ASC, id ASC"
        ))
        .map_err(|error| format!("failed to prepare goal list: {error}"))?;
    let rows = statement
        .query_map([], map_goal_row)
        .map_err(|error| format!("failed to query goals: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goals: {error}"))?;
    let mut items = Vec::new();
    for row in rows {
        if !input.include_archived && row.archived_at.is_some() {
            continue;
        }
        let card = build_goal_card(connection, row, &today)?;
        if let Some(status) = input.status.as_deref() {
            let matches = match status {
                "active" => matches!(card.status.as_str(), "active" | "overdue"),
                "achieved" => card.status == "achieved",
                "closed" => card.status == "closed",
                "archived" => card.status == "archived",
                _ => true,
            };
            if !matches {
                continue;
            }
        }
        items.push(card);
    }
    // Overdue first, then nearest deadline first.
    items.sort_by(|left, right| {
        let left_overdue = left.status == "overdue";
        let right_overdue = right.status == "overdue";
        right_overdue
            .cmp(&left_overdue)
            .then_with(|| left.due_date.cmp(&right.due_date))
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(GoalListResult { items, today })
}

pub fn load_goal(input: GoalIdInput) -> Result<GoalDetail, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_goal_detail_from_connection(&connection, &input.goal_id)
}

pub(crate) fn load_goal_detail_from_connection(
    connection: &Connection,
    goal_id: &str,
) -> Result<GoalDetail, String> {
    let parsed_id = parse_goal_id(goal_id)?;
    let row = load_goal_row(connection, parsed_id)?
        .ok_or_else(|| format!("goal id {parsed_id} does not exist"))?;
    let today = today_local();
    let card = build_goal_card(connection, row, &today)?;
    let results = load_goal_results(connection, parsed_id)?;
    let projects = load_goal_projects(connection, parsed_id, card.scale)?;
    let comments = crate::planning::load_goal_comments(connection, parsed_id)?;
    let history = load_goal_history_rows(connection, parsed_id, None)?;
    Ok(GoalDetail {
        card,
        results,
        projects,
        comments,
        history,
    })
}

pub fn load_goal_records(input: GoalRecordsInput) -> Result<GoalRecordPage, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_goal_records_from_connection(&connection, &input)
}

pub(crate) fn load_goal_records_from_connection(
    connection: &Connection,
    input: &GoalRecordsInput,
) -> Result<GoalRecordPage, String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    ensure_goal_exists(connection, parsed_id)?;
    let from = match input.from_date.as_deref() {
        Some(value) => Some(crate::storage::normalize_iso_date(value, "fromDate")?),
        None => None,
    };
    let to = match input.to_date.as_deref() {
        Some(value) => Some(crate::storage::normalize_iso_date(value, "toDate")?),
        None => None,
    };
    if let (Some(from), Some(to)) = (&from, &to) {
        if from > to {
            return Err("fromDate cannot be later than toDate".into());
        }
    }
    let limit = input.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err("limit must be between 1 and 200".into());
    }
    let category_tree = crate::categories::load_task_category_tree()?;
    let mut labels = BTreeMap::new();
    index_category_labels(&category_tree, &mut labels);

    let mut statement = connection
        .prepare(
            "SELECT t.id, t.date, t.time_length, t.category_id, t.project_id, p.name, t.note
             FROM task_goals tg
             JOIN tasks t ON t.id = tg.task_id
             LEFT JOIN projects p ON p.id = t.project_id
             WHERE tg.goal_id = ?1
               AND (?2 IS NULL OR t.date >= ?2)
               AND (?3 IS NULL OR t.date <= ?3)
             ORDER BY t.date DESC, t.id DESC",
        )
        .map_err(|error| format!("failed to prepare goal records: {error}"))?;
    let rows = statement
        .query_map(params![parsed_id, from, to], |row| {
            let category_id: String = row.get(3)?;
            Ok(GoalRecordItem {
                task_id: row.get::<_, i64>(0)?.to_string(),
                task_date: row.get(1)?,
                duration_minutes: row.get(2)?,
                category_label: labels
                    .get(&category_id)
                    .cloned()
                    .unwrap_or_else(|| category_id.clone()),
                category_id,
                project_id: row.get::<_, Option<i64>>(4)?.map(|id| id.to_string()),
                project_label: row.get(5)?,
                note: row.get(6)?,
            })
        })
        .map_err(|error| format!("failed to query goal records: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal records: {error}"))?;

    let total_minutes = rows.iter().map(|item| item.duration_minutes).sum();
    let total_count = rows.len() as i64;
    let binding = json!({
        "goalId": parsed_id.to_string(),
        "fromDate": from, "toDate": to,
        "taskIds": rows.iter().map(|item| &item.task_id).collect::<Vec<_>>()
    });
    let revision = sha256_json(&binding)?;
    let offset = parse_cursor(input.cursor.as_deref(), &revision)?;
    if offset > rows.len() {
        return Err("INVALID_INPUT: invalid cursor".into());
    }
    let end = (offset + limit).min(rows.len());
    let items = rows[offset..end].to_vec();
    let next_cursor = (end < rows.len()).then(|| format!("{revision}:{end}"));
    Ok(GoalRecordPage {
        items,
        total_minutes,
        total_count,
        next_cursor,
    })
}

pub fn load_goal_history(input: GoalHistoryInput) -> Result<Vec<GoalHistoryItem>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_goal_history_from_connection(&connection, &input)
}

pub(crate) fn load_goal_history_from_connection(
    connection: &Connection,
    input: &GoalHistoryInput,
) -> Result<Vec<GoalHistoryItem>, String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    ensure_goal_exists(connection, parsed_id)?;
    let limit = input.limit.unwrap_or(100);
    if !(1..=200).contains(&limit) {
        return Err("limit must be between 1 and 200".into());
    }
    let all = load_goal_history_rows(connection, parsed_id, None)?;
    let binding = json!({"goalId": parsed_id.to_string(), "revisions": all.iter().map(|item| item.revision).collect::<Vec<_>>()});
    let revision = sha256_json(&binding)?;
    let offset = parse_cursor(input.cursor.as_deref(), &revision)?;
    if offset > all.len() {
        return Err("INVALID_INPUT: invalid cursor".into());
    }
    let end = (offset + limit).min(all.len());
    Ok(all[offset..end].to_vec())
}

pub fn create_goal(input: GoalCreateInput) -> Result<GoalDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start goal creation: {error}"))?;
    let detail = create_goal_in_transaction(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit goal creation: {error}"))?;
    Ok(detail)
}

pub fn create_goal_in_transaction(
    transaction: &Transaction<'_>,
    input: &GoalCreateInput,
    author: &str,
) -> Result<GoalDetail, String> {
    let title = crate::storage::normalize_non_empty_text(&input.title, "title")?;
    let due_date = normalize_goal_due_date(&input.due_date)?;
    let direction_id = crate::storage::normalize_optional_text(input.direction_id.clone());
    let motivation = crate::storage::normalize_optional_text(input.motivation.clone());
    let notes = crate::storage::normalize_optional_text(input.notes.clone());
    let kind = validate_kind(&input.kind)?;
    let (unit, scale, start_value, target_value) = validate_measurement(
        &kind,
        input.unit.clone(),
        input.scale,
        input.start_value.as_deref(),
        input.target_value.as_deref(),
    )?;
    let now = now_rfc3339();
    transaction
        .execute(
            "INSERT INTO goals (title, direction_id, motivation, notes, due_date, kind, unit, scale,
                start_value, target_value, state, revision, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'open', 1, ?11, ?11)",
            params![
                title,
                direction_id,
                motivation,
                notes,
                due_date,
                kind,
                unit,
                scale as i64,
                start_value,
                target_value,
                now
            ],
        )
        .map_err(|error| format!("failed to insert goal: {error}"))?;
    let goal_id = transaction.last_insert_rowid();
    insert_history(
        transaction,
        goal_id,
        1,
        "created",
        author,
        &json!({
            "title": title, "dueDate": due_date, "kind": kind,
            "unit": unit, "scale": scale, "startValue": start_value.map(|v| format_decimal(v, scale)),
            "targetValue": target_value.map(|v| format_decimal(v, scale))
        }),
    )?;
    if let Some(steps) = &input.steps {
        if kind != "steps" && !steps.is_empty() {
            return Err("steps are allowed only for a steps goal".into());
        }
        if kind == "steps" {
            for (index, step) in steps.iter().enumerate() {
                let step_title =
                    crate::storage::normalize_non_empty_text(&step.title, "step title")?;
                transaction
                    .execute(
                        "INSERT INTO goal_steps (goal_id, title, position, done) VALUES (?1, ?2, ?3, ?4)",
                        params![goal_id, step_title, index as i64, if step.done { 1 } else { 0 }],
                    )
                    .map_err(|error| format!("failed to insert goal step: {error}"))?;
            }
        }
    }
    load_goal_detail_from_connection(transaction, &goal_id.to_string())
}

pub fn update_goal(input: GoalUpdateInput) -> Result<GoalDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start goal update: {error}"))?;
    let detail = update_goal_in_transaction(
        &transaction,
        &input,
        normalize_author(input.author.as_deref()).as_str(),
    )?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit goal update: {error}"))?;
    Ok(detail)
}

pub(crate) fn update_goal_in_transaction(
    transaction: &Transaction<'_>,
    input: &GoalUpdateInput,
    author: &str,
) -> Result<GoalDetail, String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    let row = load_goal_row(transaction, parsed_id)?
        .ok_or_else(|| format!("goal id {parsed_id} does not exist"))?;
    check_expected_revision(input.expected_revision, row.revision)?;
    if row.archived_at.is_some() {
        return Err("archived goal cannot be edited; reopen it first".into());
    }

    let title = match &input.title {
        Some(value) => crate::storage::normalize_non_empty_text(value, "title")?,
        None => row.title.clone(),
    };
    let due_date = match &input.due_date {
        Some(value) => normalize_goal_due_date(value)?,
        None => row.due_date.clone(),
    };
    let direction_id = match &input.direction_id {
        Some(value) => crate::storage::normalize_optional_text(value.clone()),
        None => row.direction_id.clone(),
    };
    let motivation = match &input.motivation {
        Some(value) => crate::storage::normalize_optional_text(value.clone()),
        None => row.motivation.clone(),
    };
    let notes = match &input.notes {
        Some(value) => crate::storage::normalize_optional_text(value.clone()),
        None => row.notes.clone(),
    };

    let measurement_changed = input.kind.is_some()
        || input.unit.is_some()
        || input.scale.is_some()
        || input.start_value.is_some()
        || input.target_value.is_some();
    let mut kind = row.kind.clone();
    let mut unit = row.unit.clone();
    let mut scale = row.scale;
    let mut start_value = row.start_value;
    let mut target_value = row.target_value;
    if measurement_changed {
        let next_kind = input.kind.clone().unwrap_or_else(|| row.kind.clone());
        let (next_unit, next_scale, next_start, next_target) = validate_measurement(
            &next_kind,
            input.unit.clone().or_else(|| row.unit.clone()),
            input.scale.or(Some(row.scale)),
            input.start_value.as_deref().or_else(|| {
                row.start_value
                    .map(|value| format_decimal(value, row.scale))
                    .as_deref()
                    .map(|_| "")
                    .filter(|_| false)
            }),
            input.target_value.as_deref().or_else(|| {
                row.target_value
                    .map(|value| format_decimal(value, row.scale))
                    .as_deref()
                    .map(|_| "")
                    .filter(|_| false)
            }),
        )
        .or_else(|_| {
            // If only part of the measurement was supplied, fill missing parts from stored values.
            let start_raw = input.start_value.clone().or_else(|| {
                row.start_value
                    .map(|value| format_decimal(value, row.scale))
            });
            let target_raw = input.target_value.clone().or_else(|| {
                row.target_value
                    .map(|value| format_decimal(value, row.scale))
            });
            validate_measurement(
                &next_kind,
                input.unit.clone().or_else(|| row.unit.clone()),
                input.scale.or(Some(row.scale)),
                start_raw.as_deref(),
                target_raw.as_deref(),
            )
        })?;
        let changed = next_kind != row.kind
            || next_unit != row.unit
            || next_scale != row.scale
            || next_start != row.start_value
            || next_target != row.target_value;
        if changed && goal_has_facts(transaction, parsed_id, &row.kind)? {
            return Err(
                "goal measurement cannot be changed after facts exist; create a separate goal instead"
                    .into(),
            );
        }
        kind = next_kind;
        unit = next_unit;
        scale = next_scale;
        start_value = next_start;
        target_value = next_target;
    }

    let mut changes = serde_json::Map::new();
    if title != row.title {
        changes.insert("title".into(), json!({"old": row.title, "new": title}));
    }
    if due_date != row.due_date {
        changes.insert(
            "dueDate".into(),
            json!({"old": row.due_date, "new": due_date}),
        );
    }
    if direction_id != row.direction_id {
        changes.insert(
            "directionId".into(),
            json!({"old": row.direction_id, "new": direction_id}),
        );
    }
    if motivation != row.motivation {
        changes.insert(
            "motivation".into(),
            json!({"old": row.motivation, "new": motivation}),
        );
    }
    if notes != row.notes {
        changes.insert("notes".into(), json!({"old": row.notes, "new": notes}));
    }
    if kind != row.kind {
        changes.insert("kind".into(), json!({"old": row.kind, "new": kind}));
    }
    if unit != row.unit {
        changes.insert("unit".into(), json!({"old": row.unit, "new": unit}));
    }
    if scale != row.scale {
        changes.insert("scale".into(), json!({"old": row.scale, "new": scale}));
    }
    if start_value != row.start_value {
        changes.insert(
            "startValue".into(),
            json!({"old": row.start_value, "new": start_value}),
        );
    }
    if target_value != row.target_value {
        changes.insert(
            "targetValue".into(),
            json!({"old": row.target_value, "new": target_value}),
        );
    }
    if changes.is_empty() {
        return load_goal_detail_from_connection(transaction, &parsed_id.to_string());
    }
    let next_revision = row.revision + 1;
    let now = now_rfc3339();
    transaction
        .execute(
            "UPDATE goals SET title=?2, direction_id=?3, motivation=?4, notes=?5, due_date=?6,
                kind=?7, unit=?8, scale=?9, start_value=?10, target_value=?11,
                revision=?12, updated_at=?13 WHERE id=?1",
            params![
                parsed_id,
                title,
                direction_id,
                motivation,
                notes,
                due_date,
                kind,
                unit,
                scale as i64,
                start_value,
                target_value,
                next_revision,
                now
            ],
        )
        .map_err(|error| format!("failed to update goal: {error}"))?;
    insert_history(
        transaction,
        parsed_id,
        next_revision,
        "updated",
        author,
        &Value::Object(changes),
    )?;
    load_goal_detail_from_connection(transaction, &parsed_id.to_string())
}

pub fn set_goal_state(input: GoalStateInput) -> Result<GoalDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start goal state change: {error}"))?;
    let detail = set_goal_state_in_transaction(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit goal state change: {error}"))?;
    Ok(detail)
}

pub(crate) fn set_goal_state_in_transaction(
    transaction: &Transaction<'_>,
    input: &GoalStateInput,
    author: &str,
) -> Result<GoalDetail, String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    let row = load_goal_row(transaction, parsed_id)?
        .ok_or_else(|| format!("goal id {parsed_id} does not exist"))?;
    check_expected_revision(input.expected_revision, row.revision)?;
    let today = today_local();
    let card_before = build_goal_card(transaction, row.clone(), &today)?;
    let now = now_rfc3339();
    let (event_kind, update_sql): (&str, &str) = match input.action.as_str() {
        "close" => {
            if row.state == "closed" {
                return load_goal_detail_from_connection(transaction, &parsed_id.to_string());
            }
            (
                "closed_manually",
                "UPDATE goals SET state='closed', revision=revision+1, updated_at=?2 WHERE id=?1",
            )
        }
        "reopen" => {
            if row.state == "open" && row.archived_at.is_none() {
                return load_goal_detail_from_connection(transaction, &parsed_id.to_string());
            }
            (
                "reopened",
                "UPDATE goals SET state='open', archived_at=NULL, revision=revision+1, updated_at=?2 WHERE id=?1",
            )
        }
        "archive" => {
            if row.archived_at.is_some() {
                return load_goal_detail_from_connection(transaction, &parsed_id.to_string());
            }
            (
                "archived",
                "UPDATE goals SET archived_at=?2, revision=revision+1, updated_at=?2 WHERE id=?1",
            )
        }
        "restore" => {
            if row.archived_at.is_none() {
                return load_goal_detail_from_connection(transaction, &parsed_id.to_string());
            }
            (
                "restored",
                "UPDATE goals SET archived_at=NULL, revision=revision+1, updated_at=?2 WHERE id=?1",
            )
        }
        other => return Err(format!("unknown goal action '{other}'")),
    };
    transaction
        .execute(update_sql, params![parsed_id, now])
        .map_err(|error| format!("failed to change goal state: {error}"))?;
    let next_revision = row.revision + 1;
    insert_history(
        transaction,
        parsed_id,
        next_revision,
        event_kind,
        author,
        &json!({
            "previousStatus": card_before.status,
            "previousState": row.state,
            "previousArchivedAt": row.archived_at
        }),
    )?;
    load_goal_detail_from_connection(transaction, &parsed_id.to_string())
}

pub fn save_steps(input: StepsSaveInput) -> Result<GoalDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start steps save: {error}"))?;
    let detail = save_steps_in_transaction(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit steps save: {error}"))?;
    Ok(detail)
}

pub(crate) fn save_steps_in_transaction(
    transaction: &Transaction<'_>,
    input: &StepsSaveInput,
    author: &str,
) -> Result<GoalDetail, String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    let row = load_goal_row(transaction, parsed_id)?
        .ok_or_else(|| format!("goal id {parsed_id} does not exist"))?;
    if row.kind != "steps" {
        return Err("steps can be saved only for a steps goal".into());
    }
    check_expected_revision(input.expected_revision, row.revision)?;
    if row.archived_at.is_some() {
        return Err("archived goal cannot be edited; reopen it first".into());
    }
    let today = today_local();
    let card_before = build_goal_card(transaction, row.clone(), &today)?;
    let existing = load_goal_steps(transaction, parsed_id, false)?;
    let existing_ids: BTreeSet<i64> = existing.iter().filter_map(|s| s.id.parse().ok()).collect();
    let now = now_rfc3339();
    let mut seen_ids = BTreeSet::new();
    let mut visible_positions = 0i64;
    let mut changes = Vec::new();
    for step in &input.steps {
        if step.removed {
            if let Some(id) = &step.id {
                let parsed: i64 = id.parse().map_err(|_| "invalid step id".to_string())?;
                if existing_ids.contains(&parsed) && seen_ids.insert(parsed) {
                    transaction
                        .execute(
                            "UPDATE goal_steps SET removed_at=?2 WHERE id=?1 AND goal_id=?3 AND removed_at IS NULL",
                            params![parsed, now, parsed_id],
                        )
                        .map_err(|error| format!("failed to remove step: {error}"))?;
                    changes.push(json!({"removed": parsed}));
                }
            }
            continue;
        }
        let title = crate::storage::normalize_non_empty_text(&step.title, "step title")?;
        if let Some(id) = &step.id {
            let parsed: i64 = id.parse().map_err(|_| "invalid step id".to_string())?;
            if existing_ids.contains(&parsed) && seen_ids.insert(parsed) {
                transaction
                    .execute(
                        "UPDATE goal_steps SET title=?2, done=?3, position=?4, removed_at=NULL WHERE id=?1 AND goal_id=?5",
                        params![parsed, title, if step.done { 1 } else { 0 }, visible_positions, parsed_id],
                    )
                    .map_err(|error| format!("failed to update step: {error}"))?;
                changes.push(json!({"id": parsed, "title": title, "done": step.done, "position": visible_positions}));
            } else {
                return Err(format!(
                    "step id {parsed} does not belong to goal {parsed_id}"
                ));
            }
        } else {
            transaction
                .execute(
                    "INSERT INTO goal_steps (goal_id, title, position, done) VALUES (?1, ?2, ?3, ?4)",
                    params![parsed_id, title, visible_positions, if step.done { 1 } else { 0 }],
                )
                .map_err(|error| format!("failed to insert step: {error}"))?;
            changes.push(json!({"added": title, "done": step.done, "position": visible_positions}));
        }
        visible_positions += 1;
    }
    // Steps that were previously visible but omitted from the list are soft-removed.
    for step in &existing {
        let parsed: i64 = step.id.parse().map_err(|_| "invalid step id".to_string())?;
        if !seen_ids.contains(&parsed) {
            transaction
                .execute(
                    "UPDATE goal_steps SET removed_at=?2 WHERE id=?1 AND removed_at IS NULL",
                    params![parsed, now],
                )
                .map_err(|error| format!("failed to remove omitted step: {error}"))?;
            changes.push(json!({"removed": parsed}));
        }
    }
    if changes.is_empty() {
        return load_goal_detail_from_connection(transaction, &parsed_id.to_string());
    }
    let next_revision = row.revision + 1;
    transaction
        .execute(
            "UPDATE goals SET revision=?2, updated_at=?3 WHERE id=?1",
            params![parsed_id, next_revision, now],
        )
        .map_err(|error| format!("failed to bump goal revision: {error}"))?;
    insert_history(
        transaction,
        parsed_id,
        next_revision,
        "steps_updated",
        author,
        &json!({"steps": changes, "previousStatus": card_before.status}),
    )?;
    load_goal_detail_from_connection(transaction, &parsed_id.to_string())
}

pub fn add_result(input: ResultAddInput) -> Result<GoalDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start result save: {error}"))?;
    let author = normalize_author(input.author.as_deref());
    let detail = add_result_in_transaction(&transaction, &input, &author)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit result save: {error}"))?;
    Ok(detail)
}

pub fn add_result_in_transaction(
    transaction: &Transaction<'_>,
    input: &ResultAddInput,
    author: &str,
) -> Result<GoalDetail, String> {
    if let Some(request_id) = &input.request_id {
        let mut normalized = serde_json::to_value(input).map_err(|error| error.to_string())?;
        if let Some(object) = normalized.as_object_mut() {
            object.remove("requestId");
        }
        let fingerprint = sha256_json(&normalized)?;
        if let Some(cached) = check_receipt(transaction, request_id, "result_add", &fingerprint)? {
            let goal_id = cached
                .get("goalId")
                .and_then(Value::as_str)
                .ok_or("stored receipt is missing goalId")?;
            return load_goal_detail_from_connection(transaction, goal_id);
        }
        let detail = add_result_inner(transaction, input, author)?;
        save_receipt(
            transaction,
            request_id,
            "result_add",
            &fingerprint,
            &json!({"goalId": detail.card.id, "revision": detail.card.revision, "resultId": detail.results.iter().filter(|r| r.voided_at.is_none()).last().map(|r| &r.id)}),
        )?;
        return Ok(detail);
    }
    add_result_inner(transaction, input, author)
}

fn result_amount(operation: &str, value: &str, scale: u32) -> Result<i64, String> {
    let amount = parse_decimal(value, scale)?;
    match operation {
        "set" if amount < 0 => Err("set value cannot be negative".into()),
        "add" | "set" => Ok(amount),
        other => Err(format!("unknown result operation '{other}'")),
    }
}

fn validate_result(
    transaction: &Connection,
    input: &ResultAddInput,
) -> Result<(GoalRow, i64, String, Option<i64>), String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    let row = load_goal_row(transaction, parsed_id)?
        .ok_or_else(|| format!("goal id {parsed_id} does not exist"))?;
    if row.kind != "number" {
        return Err("results can be added only to a number goal".into());
    }
    if row.archived_at.is_some() {
        return Err("archived goal cannot receive results".into());
    }
    check_expected_revision(input.expected_revision, row.revision)?;
    let operation = input.operation.as_str();
    let amount = result_amount(operation, &input.value, row.scale)?;
    let fact_date = normalize_fact_date(&input.fact_date)?;
    let project_id = parse_optional_project(transaction, input.project_id.as_deref())?;
    Ok((row, amount, fact_date, project_id))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultPreview {
    pub revision: i64,
    pub current_value: String,
    pub next_value: String,
    pub normalized_value: String,
    pub later_set: bool,
}

pub fn preview_result(input: ResultAddInput) -> Result<ResultPreview, String> {
    let mut db = crate::storage::open_app_database_connection()?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let (row, amount, date, _) = validate_result(&tx, &input)?;
    let events = load_goal_results(&tx, row.id)?;
    // The next SQLite row sorts after all events already recorded for that day.
    let index = events.partition_point(|event| event.fact_date <= date);
    let (before, after) = events.split_at(index);
    let start = row.start_value.unwrap_or(0);
    let base = numeric_current_value(start, before, row.scale)?;
    let current = numeric_current_value(base, after, row.scale)?;
    let inserted = apply_measurement(base, &input.operation, amount)?;
    let next = numeric_current_value(inserted, after, row.scale)?;
    Ok(ResultPreview {
        revision: row.revision,
        current_value: format_decimal(current, row.scale),
        next_value: format_decimal(next, row.scale),
        normalized_value: format_decimal(amount, row.scale),
        later_set: after.iter().any(|e| e.operation == "set" && e.voided_at.is_none()),
    })
}

fn add_result_inner(
    transaction: &Transaction<'_>,
    input: &ResultAddInput,
    author: &str,
) -> Result<GoalDetail, String> {
    let (row, amount, fact_date, project_id) = validate_result(transaction, input)?;
    let parsed_id = row.id;
    let operation = input.operation.as_str();
    let project_label = match project_id {
        Some(id) => Some(
            transaction
                .query_row("SELECT name FROM projects WHERE id=?1", [id], |r| {
                    r.get::<_, String>(0)
                })
                .map_err(|error| format!("failed to load project: {error}"))?,
        ),
        None => None,
    };
    let note = crate::storage::normalize_optional_text(input.note.clone());
    let today = today_local();
    let card_before = build_goal_card(transaction, row.clone(), &today)?;
    let now = now_rfc3339();
    transaction
        .execute(
            "INSERT INTO goal_results (goal_id, fact_date, operation, amount, project_id,
                project_label_at_entry, note, author, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                parsed_id,
                fact_date,
                operation,
                amount,
                project_id,
                project_label,
                note,
                author,
                now
            ],
        )
        .map_err(|error| format!("failed to insert goal result: {error}"))?;
    let result_id = transaction.last_insert_rowid();
    let next_revision = row.revision + 1;
    transaction
        .execute(
            "UPDATE goals SET revision=?2, updated_at=?3 WHERE id=?1",
            params![parsed_id, next_revision, now],
        )
        .map_err(|error| format!("failed to bump goal revision: {error}"))?;
    let card_after = build_goal_card(
        transaction,
        load_goal_row(transaction, parsed_id)?.unwrap(),
        &today,
    )?;
    insert_history(
        transaction,
        parsed_id,
        next_revision,
        "result_added",
        author,
        &json!({
            "resultId": result_id,
            "operation": operation,
            "amount": format_decimal(amount, row.scale),
            "factDate": fact_date,
            "projectId": project_id.map(|id| id.to_string()),
            "previousValue": card_before.current_value,
            "newValue": card_after.current_value,
            "previousStatus": card_before.status,
            "newStatus": card_after.status
        }),
    )?;
    load_goal_detail_from_connection(transaction, &parsed_id.to_string())
}

pub fn void_result(input: ResultVoidInput) -> Result<GoalDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start result void: {error}"))?;
    let author = normalize_author(input.author.as_deref());
    let detail = void_result_in_transaction(&transaction, &input, &author)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit result void: {error}"))?;
    Ok(detail)
}

pub(crate) fn void_result_in_transaction(
    transaction: &Transaction<'_>,
    input: &ResultVoidInput,
    author: &str,
) -> Result<GoalDetail, String> {
    if let Some(request_id) = &input.request_id {
        let mut normalized = serde_json::to_value(input).map_err(|error| error.to_string())?;
        if let Some(object) = normalized.as_object_mut() {
            object.remove("requestId");
        }
        let fingerprint = sha256_json(&normalized)?;
        if let Some(cached) = check_receipt(transaction, request_id, "result_void", &fingerprint)? {
            let goal_id = cached
                .get("goalId")
                .and_then(Value::as_str)
                .ok_or("stored receipt is missing goalId")?;
            return load_goal_detail_from_connection(transaction, goal_id);
        }
        let detail = void_result_inner(transaction, input, author)?;
        save_receipt(
            transaction,
            request_id,
            "result_void",
            &fingerprint,
            &json!({"goalId": detail.card.id, "revision": detail.card.revision}),
        )?;
        return Ok(detail);
    }
    void_result_inner(transaction, input, author)
}

fn void_result_inner(
    transaction: &Transaction<'_>,
    input: &ResultVoidInput,
    author: &str,
) -> Result<GoalDetail, String> {
    let parsed_id = parse_goal_id(&input.goal_id)?;
    let row = load_goal_row(transaction, parsed_id)?
        .ok_or_else(|| format!("goal id {parsed_id} does not exist"))?;
    if row.kind != "number" {
        return Err("results exist only for a number goal".into());
    }
    check_expected_revision(input.expected_revision, row.revision)?;
    let reason = crate::storage::normalize_non_empty_text(&input.reason, "reason")?;
    let parsed_result_id: i64 = input
        .result_id
        .trim()
        .parse()
        .map_err(|_| "invalid result id".to_string())?;
    let existing: Option<(i64, Option<String>)> = transaction
        .query_row(
            "SELECT goal_id, voided_at FROM goal_results WHERE id=?1",
            [parsed_result_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("failed to load result: {error}"))?;
    let Some((result_goal_id, voided_at)) = existing else {
        return Err(format!("result id {parsed_result_id} does not exist"));
    };
    if result_goal_id != parsed_id {
        return Err("result does not belong to the goal".into());
    }
    if voided_at.is_some() {
        return Err("result is already voided".into());
    }
    let today = today_local();
    let card_before = build_goal_card(transaction, row.clone(), &today)?;
    let now = now_rfc3339();
    transaction
        .execute(
            "UPDATE goal_results SET voided_at=?2, void_reason=?3 WHERE id=?1",
            params![parsed_result_id, now, reason],
        )
        .map_err(|error| format!("failed to void result: {error}"))?;
    let mut replacement_id = None;
    if let Some(replacement) = &input.replacement {
        let op = replacement.operation.as_str();
        let amount = result_amount(op, &replacement.value, row.scale)?;
        let fact_date = match &replacement.fact_date {
            Some(value) => normalize_fact_date(value)?,
            None => {
                let stored: String = transaction
                    .query_row(
                        "SELECT fact_date FROM goal_results WHERE id=?1",
                        [parsed_result_id],
                        |row| row.get(0),
                    )
                    .map_err(|error| error.to_string())?;
                stored
            }
        };
        let project_id = match &replacement.project_id {
            Some(value) => parse_optional_project(transaction, value.as_deref())?,
            None => transaction
                .query_row(
                    "SELECT project_id FROM goal_results WHERE id=?1",
                    [parsed_result_id],
                    |row| row.get::<_, Option<i64>>(0),
                )
                .map_err(|error| error.to_string())?,
        };
        let project_label = match project_id {
            Some(id) => Some(
                transaction
                    .query_row("SELECT name FROM projects WHERE id=?1", [id], |r| {
                        r.get::<_, String>(0)
                    })
                    .map_err(|error| format!("failed to load project: {error}"))?,
            ),
            None => None,
        };
        let note = match &replacement.note {
            Some(value) => crate::storage::normalize_optional_text(value.clone()),
            None => transaction
                .query_row(
                    "SELECT note FROM goal_results WHERE id=?1",
                    [parsed_result_id],
                    |row| row.get::<_, Option<String>>(0),
                )
                .map_err(|error| error.to_string())?,
        };
        transaction
            .execute(
                "INSERT INTO goal_results (goal_id, fact_date, operation, amount, project_id,
                    project_label_at_entry, note, author, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    parsed_id,
                    fact_date,
                    op,
                    amount,
                    project_id,
                    project_label,
                    note,
                    author,
                    now
                ],
            )
            .map_err(|error| format!("failed to insert replacement result: {error}"))?;
        replacement_id = Some(transaction.last_insert_rowid());
    }
    let next_revision = row.revision + 1;
    transaction
        .execute(
            "UPDATE goals SET revision=?2, updated_at=?3 WHERE id=?1",
            params![parsed_id, next_revision, now],
        )
        .map_err(|error| format!("failed to bump goal revision: {error}"))?;
    let card_after = build_goal_card(
        transaction,
        load_goal_row(transaction, parsed_id)?.unwrap(),
        &today,
    )?;
    insert_history(
        transaction,
        parsed_id,
        next_revision,
        "result_voided",
        author,
        &json!({
            "resultId": parsed_result_id,
            "reason": reason,
            "replacementResultId": replacement_id,
            "previousValue": card_before.current_value,
            "newValue": card_after.current_value,
            "previousStatus": card_before.status,
            "newStatus": card_after.status
        }),
    )?;
    load_goal_detail_from_connection(transaction, &parsed_id.to_string())
}

pub fn set_project_goals(input: SetGoalLinksInput) -> Result<GoalLinksResult, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start project goals save: {error}"))?;
    let result = set_project_goals_in_transaction(&transaction, &input)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit project goals save: {error}"))?;
    Ok(result)
}

pub(crate) fn set_project_goals_in_transaction(
    transaction: &Transaction<'_>,
    input: &SetGoalLinksInput,
) -> Result<GoalLinksResult, String> {
    let project_id: i64 = input
        .target_id
        .trim()
        .parse()
        .map_err(|_| "invalid project id".to_string())?;
    let exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
            [project_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to load project: {error}"))?;
    if !exists {
        return Err(format!("project id {project_id} does not exist"));
    }
    if let Some(request_id) = &input.request_id {
        let mut normalized = serde_json::to_value(input).map_err(|error| error.to_string())?;
        if let Some(object) = normalized.as_object_mut() {
            object.remove("requestId");
        }
        let fingerprint = sha256_json(&normalized)?;
        if let Some(cached) =
            check_receipt(transaction, request_id, "project_goals_set", &fingerprint)?
        {
            return serde_json::from_value(cached).map_err(|error| error.to_string());
        }
        let result = replace_project_goals(
            transaction,
            project_id,
            &input.goal_ids,
            input.previous_goal_ids.as_deref(),
        )?;
        save_receipt(
            transaction,
            request_id,
            "project_goals_set",
            &fingerprint,
            &serde_json::to_value(&result).map_err(|e| e.to_string())?,
        )?;
        return Ok(result);
    }
    replace_project_goals(
        transaction,
        project_id,
        &input.goal_ids,
        input.previous_goal_ids.as_deref(),
    )
}

fn replace_project_goals(
    transaction: &Connection,
    project_id: i64,
    goal_ids: &[String],
    previous_goal_ids: Option<&[String]>,
) -> Result<GoalLinksResult, String> {
    let previous = load_project_goal_ids(transaction, project_id)?;
    if let Some(expected) = previous_goal_ids {
        let mut expected_sorted: Vec<String> =
            expected.iter().map(|id| id.trim().to_string()).collect();
        expected_sorted.sort();
        if expected_sorted != previous {
            return Err("STALE_LINKS: project goals were changed; refresh and retry".into());
        }
    }
    let normalized = normalize_goal_id_list(transaction, goal_ids, &previous)?;
    transaction
        .execute(
            "DELETE FROM project_goals WHERE project_id=?1",
            [project_id],
        )
        .map_err(|error| format!("failed to clear project goals: {error}"))?;
    for goal_id in &normalized {
        transaction
            .execute(
                "INSERT INTO project_goals (project_id, goal_id) VALUES (?1, ?2)",
                params![project_id, goal_id],
            )
            .map_err(|error| format!("failed to link project goal: {error}"))?;
    }
    Ok(GoalLinksResult {
        goal_ids: normalized.into_iter().map(|id| id.to_string()).collect(),
    })
}

pub fn set_task_goals(input: SetGoalLinksInput) -> Result<GoalLinksResult, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start task goals save: {error}"))?;
    let result = set_task_goals_in_transaction(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit task goals save: {error}"))?;
    Ok(result)
}

pub(crate) fn set_task_goals_in_transaction(
    transaction: &Transaction<'_>,
    input: &SetGoalLinksInput,
    author: &str,
) -> Result<GoalLinksResult, String> {
    let task_id: i64 = input
        .target_id
        .trim()
        .parse()
        .map_err(|_| "invalid task id".to_string())?;
    let exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE id=?1)",
            [task_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to load task: {error}"))?;
    if !exists {
        return Err(format!("task id {task_id} does not exist"));
    }
    if let Some(request_id) = &input.request_id {
        let mut normalized = serde_json::to_value(input).map_err(|error| error.to_string())?;
        if let Some(object) = normalized.as_object_mut() {
            object.remove("requestId");
        }
        let fingerprint = sha256_json(&normalized)?;
        if let Some(cached) =
            check_receipt(transaction, request_id, "task_goals_set", &fingerprint)?
        {
            return serde_json::from_value(cached).map_err(|error| error.to_string());
        }
        let result = replace_task_goals(
            transaction,
            task_id,
            &input.goal_ids,
            input.previous_goal_ids.as_deref(),
            author,
        )?;
        save_receipt(
            transaction,
            request_id,
            "task_goals_set",
            &fingerprint,
            &serde_json::to_value(&result).map_err(|e| e.to_string())?,
        )?;
        return Ok(result);
    }
    replace_task_goals(
        transaction,
        task_id,
        &input.goal_ids,
        input.previous_goal_ids.as_deref(),
        author,
    )
}

fn replace_task_goals(
    transaction: &Connection,
    task_id: i64,
    goal_ids: &[String],
    previous_goal_ids: Option<&[String]>,
    author: &str,
) -> Result<GoalLinksResult, String> {
    let previous = load_task_goal_ids(transaction, task_id)?;
    if let Some(expected) = previous_goal_ids {
        let mut expected_sorted: Vec<String> =
            expected.iter().map(|id| id.trim().to_string()).collect();
        expected_sorted.sort();
        if expected_sorted != previous {
            return Err("STALE_LINKS: task goals were changed; refresh and retry".into());
        }
    }
    let normalized = normalize_goal_id_list(transaction, goal_ids, &previous)?;
    let normalized_strings: Vec<String> = normalized.iter().map(|id| id.to_string()).collect();
    if normalized_strings == previous {
        return Ok(GoalLinksResult {
            goal_ids: normalized_strings,
        });
    }
    transaction
        .execute("DELETE FROM task_goals WHERE task_id=?1", [task_id])
        .map_err(|error| format!("failed to clear task goals: {error}"))?;
    for goal_id in &normalized {
        transaction
            .execute(
                "INSERT INTO task_goals (task_id, goal_id) VALUES (?1, ?2)",
                params![task_id, goal_id],
            )
            .map_err(|error| format!("failed to link task goal: {error}"))?;
    }
    let (task_date, time_length, project_id): (String, i64, Option<i64>) = transaction
        .query_row(
            "SELECT date, time_length, project_id FROM tasks WHERE id=?1",
            [task_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|error| format!("failed to load task: {error}"))?;
    let affected: BTreeSet<i64> = previous
        .iter()
        .filter_map(|id| id.parse().ok())
        .chain(normalized.iter().copied())
        .collect();
    for goal_id in affected {
        let change = json!({
            "taskId": task_id.to_string(),
            "taskDate": task_date,
            "durationMinutes": time_length,
            "projectId": project_id.map(|id| id.to_string()),
            "previousGoalIds": previous,
            "newGoalIds": normalized_strings,
        });
        bump_goal_for_record_change(
            transaction,
            goal_id,
            author,
            "record_links_updated",
            &change,
        )?;
    }
    Ok(GoalLinksResult {
        goal_ids: normalized_strings,
    })
}

/// Validates and normalizes a list of goal ids. New links to archived goals are rejected.
pub(crate) fn normalize_goal_id_list(
    connection: &Connection,
    goal_ids: &[String],
    previously_linked: &[String],
) -> Result<Vec<i64>, String> {
    let mut normalized = Vec::with_capacity(goal_ids.len());
    let mut seen = BTreeSet::new();
    for raw in goal_ids {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("goal id cannot be empty".into());
        }
        let parsed: i64 = trimmed
            .parse()
            .map_err(|_| format!("invalid goal id '{trimmed}'"))?;
        if !seen.insert(parsed) {
            return Err(format!("goal id {parsed} is repeated"));
        }
        let row: Option<(Option<String>,)> = connection
            .query_row(
                "SELECT archived_at FROM goals WHERE id=?1",
                [parsed],
                |row| Ok((row.get(0)?,)),
            )
            .optional()
            .map_err(|error| format!("failed to inspect goal {parsed}: {error}"))?;
        let Some((archived_at,)) = row else {
            return Err(format!("goal id {parsed} does not exist"));
        };
        let was_linked = previously_linked.iter().any(|id| id == trimmed);
        if archived_at.is_some() && !was_linked {
            return Err(format!(
                "goal id {parsed} is archived and cannot receive new links"
            ));
        }
        normalized.push(parsed);
    }
    normalized.sort();
    Ok(normalized)
}

pub(crate) fn bump_goal_for_record_change(
    connection: &Connection,
    goal_id: i64,
    author: &str,
    event_kind: &str,
    change: &Value,
) -> Result<(), String> {
    let row = load_goal_row(connection, goal_id)?;
    let Some(row) = row else {
        return Ok(());
    };
    let today = today_local();
    let before = build_goal_card(connection, row.clone(), &today)?;
    let next_revision = row.revision + 1;
    let now = now_rfc3339();
    connection
        .execute(
            "UPDATE goals SET revision=?2, updated_at=?3 WHERE id=?1",
            params![goal_id, next_revision, now],
        )
        .map_err(|error| format!("failed to bump goal revision: {error}"))?;
    let after_row = load_goal_row(connection, goal_id)?.unwrap();
    let after = build_goal_card(connection, after_row, &today)?;
    let mut payload = change.clone();
    if let Some(object) = payload.as_object_mut() {
        object.insert("previousStatus".into(), json!(before.status));
        object.insert("newStatus".into(), json!(after.status));
        object.insert("previousValue".into(), json!(before.current_value));
        object.insert("newValue".into(), json!(after.current_value));
        object.insert("previousLinkedMinutes".into(), json!(before.linked_minutes));
        object.insert("newLinkedMinutes".into(), json!(after.linked_minutes));
    }
    insert_history(
        connection,
        goal_id,
        next_revision,
        event_kind,
        author,
        &payload,
    )
}

fn insert_history(
    connection: &Connection,
    goal_id: i64,
    revision: i64,
    event_kind: &str,
    author: &str,
    change: &Value,
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO goal_history (goal_id, revision, event_kind, author, created_at, change_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                goal_id,
                revision,
                event_kind,
                author,
                now_rfc3339(),
                change.to_string()
            ],
        )
        .map_err(|error| format!("failed to insert goal history: {error}"))?;
    Ok(())
}

pub(crate) fn check_receipt(
    connection: &Connection,
    request_id: &str,
    operation: &str,
    fingerprint: &str,
) -> Result<Option<Value>, String> {
    let row: Option<(String, String, String)> = connection
        .query_row(
            "SELECT operation, fingerprint, result_json FROM planning_receipts WHERE request_id=?1",
            [request_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| format!("failed to read planning receipt: {error}"))?;
    let Some((stored_operation, stored_fingerprint, result_json)) = row else {
        return Ok(None);
    };
    if stored_operation != operation || stored_fingerprint != fingerprint {
        return Err("REQUEST_ID_REUSED".into());
    }
    let value: Value = serde_json::from_str(&result_json)
        .map_err(|error| format!("invalid receipt JSON: {error}"))?;
    Ok(Some(value))
}

pub(crate) fn save_receipt(
    connection: &Connection,
    request_id: &str,
    operation: &str,
    fingerprint: &str,
    result: &Value,
) -> Result<(), String> {
    if request_id.trim().is_empty() || request_id.len() > 256 {
        return Err("requestId must contain between 1 and 256 characters".into());
    }
    connection
        .execute(
            "INSERT INTO planning_receipts (request_id, operation, fingerprint, result_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                request_id,
                operation,
                fingerprint,
                result.to_string(),
                now_rfc3339()
            ],
        )
        .map_err(|error| format!("failed to save planning receipt: {error}"))?;
    Ok(())
}

fn goal_has_facts(connection: &Connection, goal_id: i64, kind: &str) -> Result<bool, String> {
    match kind {
        "number" => {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM goal_results WHERE goal_id=?1",
                    [goal_id],
                    |row| row.get(0),
                )
                .map_err(|error| format!("failed to inspect goal results: {error}"))?;
            Ok(count > 0)
        }
        "steps" => {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM goal_steps WHERE goal_id=?1 AND removed_at IS NULL",
                    [goal_id],
                    |row| row.get(0),
                )
                .map_err(|error| format!("failed to inspect goal steps: {error}"))?;
            Ok(count > 0)
        }
        "minutes" => {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM task_goals WHERE goal_id=?1",
                    [goal_id],
                    |row| row.get(0),
                )
                .map_err(|error| format!("failed to inspect goal task links: {error}"))?;
            Ok(count > 0)
        }
        _ => Ok(false),
    }
}

fn validate_kind(kind: &str) -> Result<String, String> {
    match kind {
        "number" | "steps" | "minutes" => Ok(kind.to_string()),
        other => Err(format!("unknown goal kind '{other}'")),
    }
}

fn validate_measurement(
    kind: &str,
    unit: Option<String>,
    scale: Option<u32>,
    start_raw: Option<&str>,
    target_raw: Option<&str>,
) -> Result<(Option<String>, u32, Option<i64>, Option<i64>), String> {
    match kind {
        "number" => {
            let unit =
                crate::storage::normalize_non_empty_text(unit.as_deref().unwrap_or(""), "unit")?;
            let scale = scale.unwrap_or(0);
            if scale > 6 {
                return Err("scale must be between 0 and 6".into());
            }
            let start = parse_decimal(
                start_raw.ok_or_else(|| "startValue is required for a number goal".to_string())?,
                scale,
            )?;
            let target = parse_decimal(
                target_raw
                    .ok_or_else(|| "targetValue is required for a number goal".to_string())?,
                scale,
            )?;
            if start == target {
                return Err("targetValue must differ from startValue".into());
            }
            Ok((Some(unit), scale, Some(start), Some(target)))
        }
        "minutes" => {
            let target = parse_decimal(
                target_raw
                    .ok_or_else(|| "targetValue is required for a minutes goal".to_string())?,
                0,
            )?;
            if target <= 0 {
                return Err("targetValue for a minutes goal must be positive".into());
            }
            Ok((None, 0, Some(0), Some(target)))
        }
        "steps" => Ok((None, 0, None, None)),
        other => Err(format!("unknown goal kind '{other}'")),
    }
}

fn normalize_goal_due_date(raw: &str) -> Result<String, String> {
    let date = parse_date(raw, "dueDate")?;
    Ok(date.format("%Y-%m-%d").to_string())
}

fn normalize_fact_date(raw: &str) -> Result<String, String> {
    let date = parse_date(raw, "factDate")?;
    let today = parse_date(&today_local(), "today")?;
    if date > today {
        return Err("factDate cannot be in the future".into());
    }
    Ok(date.format("%Y-%m-%d").to_string())
}

fn parse_optional_project(
    connection: &Connection,
    raw: Option<&str>,
) -> Result<Option<i64>, String> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let id: i64 = trimmed
        .parse()
        .map_err(|_| format!("invalid project id '{trimmed}'"))?;
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
            [id],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to load project {id}: {error}"))?;
    if !exists {
        return Err(format!("project id {id} does not exist"));
    }
    Ok(Some(id))
}

fn parse_goal_id(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("goalId cannot be empty".into());
    }
    trimmed
        .parse::<i64>()
        .map_err(|_| format!("invalid goal id '{trimmed}'"))
}

fn ensure_goal_exists(connection: &Connection, goal_id: i64) -> Result<(), String> {
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM goals WHERE id=?1)",
            [goal_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to load goal {goal_id}: {error}"))?;
    if !exists {
        return Err(format!("goal id {goal_id} does not exist"));
    }
    Ok(())
}

fn check_expected_revision(expected: Option<i64>, actual: i64) -> Result<(), String> {
    if let Some(expected) = expected {
        if expected != actual {
            return Err(format!(
                "STALE_REVISION: expected revision {expected}, current revision is {actual}"
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct GoalRow {
    id: i64,
    title: String,
    direction_id: Option<String>,
    motivation: Option<String>,
    notes: Option<String>,
    due_date: String,
    kind: String,
    unit: Option<String>,
    scale: u32,
    start_value: Option<i64>,
    target_value: Option<i64>,
    state: String,
    archived_at: Option<String>,
    revision: i64,
    created_at: String,
    updated_at: String,
}

fn map_goal_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GoalRow> {
    Ok(GoalRow {
        id: row.get(0)?,
        title: row.get(1)?,
        direction_id: row.get(2)?,
        motivation: row.get(3)?,
        notes: row.get(4)?,
        due_date: row.get(5)?,
        kind: row.get(6)?,
        unit: row.get(7)?,
        scale: row.get::<_, i64>(8)? as u32,
        start_value: row.get(9)?,
        target_value: row.get(10)?,
        state: row.get(11)?,
        archived_at: row.get(12)?,
        revision: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn load_goal_row(connection: &Connection, goal_id: i64) -> Result<Option<GoalRow>, String> {
    connection
        .query_row(
            &format!("SELECT {GOAL_COLUMNS} FROM goals WHERE id=?1"),
            [goal_id],
            map_goal_row,
        )
        .optional()
        .map_err(|error| format!("failed to load goal {goal_id}: {error}"))
}

fn build_goal_card(connection: &Connection, row: GoalRow, today: &str) -> Result<GoalCard, String> {
    let steps = if row.kind == "steps" {
        load_goal_steps(connection, row.id, true)?
    } else {
        Vec::new()
    };
    let steps_total = steps.len() as i64;
    let steps_done = steps.iter().filter(|step| step.done).count() as i64;

    let results = if row.kind == "number" {
        load_goal_results(connection, row.id)?
    } else {
        Vec::new()
    };
    let (current_value, achieved) = match row.kind.as_str() {
        "number" => {
            let current = numeric_current_value(row.start_value.unwrap_or(0), &results, row.scale)?;
            let target = row.target_value.unwrap_or(0);
            let start = row.start_value.unwrap_or(0);
            let achieved = if target > start {
                current >= target
            } else {
                current <= target
            };
            (Some(format_decimal(current, row.scale)), achieved)
        }
        "minutes" => {
            let linked = linked_minutes(connection, row.id)?;
            let target = row.target_value.unwrap_or(0);
            (None, linked >= target)
        }
        "steps" => (None, steps_total > 0 && steps_done == steps_total),
        _ => (None, false),
    };
    let kind_for_minutes = row.kind.clone();
    let progress_percent = match row.kind.as_str() {
        "number" => {
            let current = numeric_current_value(row.start_value.unwrap_or(0), &results, row.scale)?;
            let start = row.start_value.unwrap_or(0);
            let target = row.target_value.unwrap_or(0);
            percent_between(current, start, target, achieved)
        }
        "minutes" => {
            let linked = linked_minutes(connection, row.id)?;
            percent_between(linked, 0, row.target_value.unwrap_or(0), achieved)
        }
        "steps" => {
            if steps_total == 0 {
                0
            } else {
                ((steps_done as i128 * 100) / steps_total as i128).min(100) as i64
            }
        }
        _ => 0,
    };
    let linked = linked_stats(connection, row.id)?;
    let project_ids = load_goal_project_ids(connection, row.id)?;
    let status = if row.archived_at.is_some() {
        "archived"
    } else if row.state == "closed" {
        "closed"
    } else if achieved {
        "achieved"
    } else if row.due_date.as_str() < today {
        "overdue"
    } else {
        "active"
    };
    let today_date = parse_date(today, "today")?;
    let due = parse_date(&row.due_date, "dueDate")?;
    let days_left = (due - today_date).num_days();

    Ok(GoalCard {
        id: row.id.to_string(),
        title: row.title,
        direction_id: row.direction_id,
        motivation: row.motivation,
        notes: row.notes,
        due_date: row.due_date,
        kind: row.kind,
        unit: row.unit,
        scale: row.scale,
        start_value: row
            .start_value
            .map(|value| format_decimal(value, row.scale)),
        target_value: row
            .target_value
            .map(|value| format_decimal(value, row.scale)),
        state: row.state,
        archived_at: row.archived_at,
        revision: row.revision,
        created_at: row.created_at,
        updated_at: row.updated_at,
        current_value,
        current_minutes: if kind_for_minutes == "minutes" {
            Some(linked.0)
        } else {
            None
        },
        progress_percent,
        achieved,
        status: status.to_string(),
        days_left,
        linked_minutes: linked.0,
        linked_record_count: linked.1,
        last_activity_date: linked.2,
        project_ids,
        steps_total,
        steps_done,
        steps,
    })
}

fn apply_measurement(current: i64, operation: &str, amount: i64) -> Result<i64, String> {
    match operation {
        "add" => add_decimal(current, amount),
        "set" => Ok(amount),
        _ => Err("Invalid result operation".into()),
    }
}

fn numeric_current_value(
    start: i64,
    results: &[GoalResultItem],
    scale: u32,
) -> Result<i64, String> {
    let mut current = start;
    for result in results {
        if result.voided_at.is_some() {
            continue;
        }
        let amount = parse_decimal(&result.amount, scale)?;
        current = apply_measurement(current, &result.operation, amount)?;
    }
    Ok(current)
}

fn percent_between(current: i64, start: i64, target: i64, achieved: bool) -> i64 {
    if achieved {
        return 100;
    }
    let denominator = target as i128 - start as i128;
    if denominator == 0 {
        return 0;
    }
    let numerator = (current as i128 - start as i128) * 100;
    let value = numerator / denominator;
    if value <= 0 {
        0
    } else if value >= 100 {
        99
    } else {
        value as i64
    }
}

fn linked_minutes(connection: &Connection, goal_id: i64) -> Result<i64, String> {
    Ok(linked_stats(connection, goal_id)?.0)
}

fn linked_stats(
    connection: &Connection,
    goal_id: i64,
) -> Result<(i64, i64, Option<String>), String> {
    connection
        .query_row(
            "SELECT COALESCE(SUM(t.time_length), 0), COUNT(t.id), MAX(t.date)
             FROM task_goals tg JOIN tasks t ON t.id = tg.task_id
             WHERE tg.goal_id = ?1",
            [goal_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|error| format!("failed to compute goal linked effort: {error}"))
}

fn load_goal_steps(
    connection: &Connection,
    goal_id: i64,
    include_removed: bool,
) -> Result<Vec<GoalStepItem>, String> {
    let sql = if include_removed {
        "SELECT id, title, position, done FROM goal_steps WHERE goal_id=?1 AND removed_at IS NULL ORDER BY position ASC, id ASC"
    } else {
        "SELECT id, title, position, done FROM goal_steps WHERE goal_id=?1 ORDER BY position ASC, id ASC"
    };
    let mut statement = connection
        .prepare(sql)
        .map_err(|error| format!("failed to prepare goal steps: {error}"))?;
    let steps = statement
        .query_map([goal_id], |row| {
            Ok(GoalStepItem {
                id: row.get::<_, i64>(0)?.to_string(),
                title: row.get(1)?,
                position: row.get(2)?,
                done: row.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(|error| format!("failed to query goal steps: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal steps: {error}"))?;
    Ok(steps)
}

fn load_goal_results(connection: &Connection, goal_id: i64) -> Result<Vec<GoalResultItem>, String> {
    let mut statement = connection
        .prepare(
            "SELECT r.id, r.goal_id, r.fact_date, r.operation, r.amount, r.project_id,
                COALESCE(p.name, r.project_label_at_entry), r.note, r.author, r.created_at,
                r.voided_at, r.void_reason
             FROM goal_results r
             LEFT JOIN projects p ON p.id = r.project_id
             WHERE r.goal_id = ?1
             ORDER BY r.fact_date ASC, r.id ASC",
        )
        .map_err(|error| format!("failed to prepare goal results: {error}"))?;
    let rows = statement
        .query_map([goal_id], |row| {
            Ok((GoalResultItem {
                id: row.get::<_, i64>(0)?.to_string(),
                goal_id: row.get::<_, i64>(1)?.to_string(),
                fact_date: row.get(2)?,
                operation: row.get(3)?,
                amount: row.get::<_, i64>(4)?.to_string(),
                project_id: row.get::<_, Option<i64>>(5)?.map(|id| id.to_string()),
                project_label: row.get(6)?,
                note: row.get(7)?,
                author: row.get(8)?,
                created_at: row.get(9)?,
                voided_at: row.get(10)?,
                void_reason: row.get(11)?,
            },))
        })
        .map_err(|error| format!("failed to query goal results: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal results: {error}"))?;
    // Scale-aware formatting happens in the caller; the raw amount is converted here
    // by reading the goal scale.
    let scale: u32 = connection
        .query_row("SELECT scale FROM goals WHERE id=?1", [goal_id], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|error| format!("failed to read goal scale: {error}"))?
        as u32;
    Ok(rows
        .into_iter()
        .map(|(mut item,)| {
            item.amount = format_decimal(item.amount.parse::<i64>().unwrap_or(0), scale);
            item
        })
        .collect())
}

fn load_goal_projects(
    connection: &Connection,
    goal_id: i64,
    scale: u32,
) -> Result<Vec<GoalLinkedProject>, String> {
    let mut statement = connection
        .prepare(
            "SELECT p.id, p.name, p.is_done,
                (SELECT COALESCE(SUM(t.time_length), 0)
                 FROM tasks t JOIN task_goals tg ON tg.task_id = t.id
                 WHERE t.project_id = p.id AND tg.goal_id = ?1),
                (SELECT COALESCE(SUM(r.amount), 0)
                 FROM goal_results r
                 WHERE r.goal_id = ?1 AND r.project_id = p.id
                   AND r.voided_at IS NULL AND r.operation = 'add'),
                (SELECT EXISTS(SELECT 1 FROM goal_results r
                 WHERE r.goal_id = ?1 AND r.project_id = p.id
                   AND r.voided_at IS NULL AND r.operation = 'add'))
             FROM project_goals pg JOIN projects p ON p.id = pg.project_id
             WHERE pg.goal_id = ?1
             ORDER BY p.is_done ASC, p.name ASC, p.id ASC",
        )
        .map_err(|error| format!("failed to prepare goal projects: {error}"))?;
    let rows = statement
        .query_map([goal_id], |row| {
            Ok((
                row.get::<_, i64>(0)?.to_string(),
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)? != 0,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)? != 0,
            ))
        })
        .map_err(|error| format!("failed to query goal projects: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal projects: {error}"))?;
    Ok(rows
        .into_iter()
        .map(
            |(project_id, label, is_done, minutes, contribution, has_contribution)| {
                GoalLinkedProject {
                    project_id,
                    label,
                    is_done,
                    minutes,
                    result_contribution: format_decimal(contribution, scale),
                    has_result_contribution: has_contribution,
                }
            },
        )
        .collect())
}

fn load_goal_history_rows(
    connection: &Connection,
    goal_id: i64,
    limit: Option<usize>,
) -> Result<Vec<GoalHistoryItem>, String> {
    let sql = match limit {
        Some(limit) => format!(
            "SELECT revision, event_kind, author, created_at, change_json FROM goal_history
             WHERE goal_id=?1 ORDER BY revision DESC LIMIT {}",
            limit.min(200)
        ),
        None => "SELECT revision, event_kind, author, created_at, change_json FROM goal_history WHERE goal_id=?1 ORDER BY revision DESC".to_string(),
    };
    let mut statement = connection
        .prepare(&sql)
        .map_err(|error| format!("failed to prepare goal history: {error}"))?;
    let rows = statement
        .query_map([goal_id], |row| {
            let change_json: String = row.get(4)?;
            Ok(GoalHistoryItem {
                revision: row.get(0)?,
                event_kind: row.get(1)?,
                author: row.get(2)?,
                created_at: row.get(3)?,
                change: serde_json::from_str(&change_json).unwrap_or(Value::Null),
            })
        })
        .map_err(|error| format!("failed to query goal history: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal history: {error}"))?;
    Ok(rows)
}

pub(crate) fn load_project_goal_ids(
    connection: &Connection,
    project_id: i64,
) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("SELECT goal_id FROM project_goals WHERE project_id=?1 ORDER BY goal_id")
        .map_err(|error| format!("failed to prepare project goals: {error}"))?;
    let rows = statement
        .query_map([project_id], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("failed to query project goals: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read project goals: {error}"))?;
    Ok(rows.into_iter().map(|id| id.to_string()).collect())
}

pub(crate) fn load_task_goal_ids(
    connection: &Connection,
    task_id: i64,
) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("SELECT goal_id FROM task_goals WHERE task_id=?1 ORDER BY goal_id")
        .map_err(|error| format!("failed to prepare task goals: {error}"))?;
    let rows = statement
        .query_map([task_id], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("failed to query task goals: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read task goals: {error}"))?;
    Ok(rows.into_iter().map(|id| id.to_string()).collect())
}

fn load_goal_project_ids(connection: &Connection, goal_id: i64) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("SELECT project_id FROM project_goals WHERE goal_id=?1 ORDER BY project_id")
        .map_err(|error| format!("failed to prepare goal project links: {error}"))?;
    let rows = statement
        .query_map([goal_id], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("failed to query goal project links: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal project links: {error}"))?;
    Ok(rows.into_iter().map(|id| id.to_string()).collect())
}

fn index_category_labels(
    nodes: &[crate::categories::TaskCategoryNode],
    labels: &mut BTreeMap<String, String>,
) {
    for node in nodes {
        labels.insert(node.id.clone(), node.label.clone());
        if let Some(children) = &node.children {
            index_category_labels(children, labels);
        }
    }
}

fn sha256_json(value: &Value) -> Result<String, String> {
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    let mut digest = Sha256::new();
    digest.update(bytes);
    Ok(format!("{:x}", digest.finalize()))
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
