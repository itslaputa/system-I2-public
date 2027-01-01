use super::periods::{
    hash_json, load_period_detail_from_connection, load_report_draft, parse_period_id,
    write_period_revision, PLANNING_FORMAT_VERSION,
};
use super::progress::compute_progress_document;
use super::types::*;
use crate::goals::types::{normalize_author, now_rfc3339, today_local};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};

pub fn load_report(input: ReportInput) -> Result<ReportDocument, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_report_on(&connection, &input)
}

pub(crate) fn load_report_on(
    connection: &Connection,
    input: &ReportInput,
) -> Result<ReportDocument, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let period = load_period_detail_from_connection(connection, &period_id.to_string())?;
    if let Some(version) = input.version {
        return load_frozen_report(connection, period_id, version, &period);
    }
    let today = today_local();
    let progress = compute_progress_document(connection, period_id, None, false, &today)?;
    let draft = load_report_draft(connection, period_id)?;
    let preview_token = compute_preview_token(&period, &progress)?;
    let snapshot = build_snapshot(&period, &progress, draft.as_ref());
    Ok(ReportDocument {
        period_id: period_id.to_string(),
        version: None,
        created_at: None,
        author: None,
        period_revision: period.summary.revision,
        format_version: PLANNING_FORMAT_VERSION,
        preview_token: Some(preview_token),
        is_frozen: false,
        period: serde_json::to_value(&period).map_err(|error| error.to_string())?,
        snapshot,
        draft,
    })
}

fn load_frozen_report(
    connection: &Connection,
    period_id: i64,
    version: i64,
    period: &PlanningPeriodDetail,
) -> Result<ReportDocument, String> {
    let row: Option<(i64, String, String, i64, String)> = connection
        .query_row(
            "SELECT period_revision, created_at, author, format_version, snapshot_json
             FROM planning_reports WHERE period_id=?1 AND version=?2",
            params![period_id, version],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("failed to load report version: {error}"))?;
    let Some((period_revision, created_at, author, format_version, snapshot_json)) = row else {
        return Err(format!("report version {version} does not exist"));
    };
    let snapshot: Value = serde_json::from_str(&snapshot_json)
        .map_err(|error| format!("invalid snapshot: {error}"))?;
    Ok(ReportDocument {
        period_id: period_id.to_string(),
        version: Some(version),
        created_at: Some(created_at),
        author: Some(author),
        period_revision,
        format_version,
        preview_token: None,
        is_frozen: true,
        period: serde_json::to_value(period).map_err(|error| error.to_string())?,
        snapshot,
        draft: None,
    })
}

pub fn list_report_versions(input: PeriodIdInput) -> Result<Vec<ReportVersionSummary>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    list_report_versions_on(&connection, &input)
}

pub(crate) fn list_report_versions_on(
    connection: &Connection,
    input: &PeriodIdInput,
) -> Result<Vec<ReportVersionSummary>, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let today = today_local();
    let current_progress = compute_progress_document(connection, period_id, None, false, &today)?;
    let current_total = current_progress["sliceFactMinutes"].as_i64();
    let mut statement = connection
        .prepare(
            "SELECT version, created_at, author, period_revision, format_version, snapshot_json
             FROM planning_reports WHERE period_id=?1 ORDER BY version DESC",
        )
        .map_err(|error| format!("failed to prepare report versions: {error}"))?;
    let rows = statement
        .query_map([period_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .map_err(|error| format!("failed to query report versions: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read report versions: {error}"))?;
    let mut items = Vec::with_capacity(rows.len());
    for (version, created_at, author, period_revision, format_version, snapshot_json) in rows {
        let snapshot: Value = serde_json::from_str(&snapshot_json).unwrap_or(Value::Null);
        let snapshot_total = snapshot["progress"]["sliceFactMinutes"].as_i64();
        items.push(ReportVersionSummary {
            version,
            created_at,
            author,
            period_revision,
            format_version,
            differs_from_current: snapshot_total != current_total,
            current_total_minutes: current_total,
            snapshot_total_minutes: snapshot_total,
        });
    }
    Ok(items)
}

pub fn save_report_draft(input: ReportDraftSaveInput) -> Result<ReportDraft, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start report draft save: {error}"))?;
    let result = save_report_draft_on(&transaction, &input)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit report draft: {error}"))?;
    Ok(result)
}

pub(crate) fn save_report_draft_on(
    connection: &Connection,
    input: &ReportDraftSaveInput,
) -> Result<ReportDraft, String> {
    let transaction = connection;
    let period_id = parse_period_id(&input.period_id)?;
    let period = load_period_detail_from_connection(&transaction, &period_id.to_string())?;
    if let Some(expected) = input.expected_revision {
        if expected != period.summary.revision {
            return Err(format!(
                "STALE_REVISION: expected revision {expected}, current revision is {}",
                period.summary.revision
            ));
        }
    }
    let author = normalize_author(input.author.as_deref());
    let existing = load_report_draft(&transaction, period_id)?;
    let successes = match &input.successes {
        Some(value) => crate::storage::normalize_optional_text(Some(value.clone())),
        None => existing.as_ref().and_then(|draft| draft.successes.clone()),
    };
    let obstacles = match &input.obstacles {
        Some(value) => crate::storage::normalize_optional_text(Some(value.clone())),
        None => existing.as_ref().and_then(|draft| draft.obstacles.clone()),
    };
    let next_steps = match &input.next_steps {
        Some(value) => crate::storage::normalize_optional_text(Some(value.clone())),
        None => existing.as_ref().and_then(|draft| draft.next_steps.clone()),
    };
    let now = now_rfc3339();
    transaction
        .execute(
            "INSERT INTO planning_report_drafts (period_id, revision, successes, obstacles, next_steps, author, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(period_id) DO UPDATE SET
                revision=excluded.revision, successes=excluded.successes, obstacles=excluded.obstacles,
                next_steps=excluded.next_steps, author=excluded.author, updated_at=excluded.updated_at",
            params![
                period_id,
                period.summary.revision,
                successes,
                obstacles,
                next_steps,
                author,
                now
            ],
        )
        .map_err(|error| format!("failed to save report draft: {error}"))?;
    Ok(ReportDraft {
        period_id: period_id.to_string(),
        revision: period.summary.revision,
        successes,
        obstacles,
        next_steps,
        author,
        updated_at: now,
    })
}

pub fn finalize_report(input: ReportFinalizeInput) -> Result<ReportDocument, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start report finalization: {error}"))?;
    let period_id = parse_period_id(&input.period_id)?;
    let result = finalize_report_on(&transaction, &input, period_id)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit report finalization: {error}"))?;
    Ok(result)
}

pub(crate) fn finalize_report_on(
    transaction: &Connection,
    input: &ReportFinalizeInput,
    period_id: i64,
) -> Result<ReportDocument, String> {
    let period = load_period_detail_from_connection(transaction, &period_id.to_string())?;
    if let Some(expected) = input.expected_revision {
        if expected != period.summary.revision {
            return Err(format!(
                "STALE_REVISION: expected revision {expected}, current revision is {}",
                period.summary.revision
            ));
        }
    }
    let today = today_local();
    // Finalization is allowed after endExclusive or on that day.
    if today.as_str() < period.summary.end_date_exclusive.as_str() {
        return Err(format!(
            "report cannot be finalized before {} (endExclusive)",
            period.summary.end_date_exclusive
        ));
    }
    if period.summary.locked {
        return Err("report is already finalized".into());
    }
    let progress = compute_progress_document(transaction, period_id, None, false, &today)?;
    let preview_token = compute_preview_token(&period, &progress)?;
    if preview_token != input.preview_token {
        return Err(
            "PREVIEW_STALE: the report preview is outdated; refresh the report before finalizing"
                .into(),
        );
    }
    let draft = load_report_draft(transaction, period_id)?;
    let snapshot = build_snapshot(&period, &progress, draft.as_ref());
    let snapshot_json = serde_json::to_string(&snapshot).map_err(|error| error.to_string())?;
    let author = normalize_author(input.author.as_deref());
    let next_version: i64 = transaction
        .query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM planning_reports WHERE period_id=?1",
            [period_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to compute report version: {error}"))?;
    let now = now_rfc3339();
    transaction
        .execute(
            "INSERT INTO planning_reports (period_id, version, period_revision, created_at, author, format_version, snapshot_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                period_id,
                next_version,
                period.summary.revision,
                now,
                author,
                PLANNING_FORMAT_VERSION,
                snapshot_json
            ],
        )
        .map_err(|error| format!("failed to save report: {error}"))?;
    let next_revision = period.summary.revision + 1;
    transaction
        .execute(
            "UPDATE planning_periods SET locked=1, revision=?2, updated_at=?3 WHERE id=?1",
            params![period_id, next_revision, now],
        )
        .map_err(|error| format!("failed to lock period after report finalization: {error}"))?;
    write_period_revision(transaction, period_id, next_revision, &author)?;
    load_frozen_report(transaction, period_id, next_version, &period)
}

pub fn reopen_report(input: ReportReopenInput) -> Result<PlanningPeriodDetail, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start report reopen: {error}"))?;
    let result = reopen_report_on(&transaction, &input, "user")?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit report reopen: {error}"))?;
    Ok(result)
}

pub(crate) fn reopen_report_on(
    transaction: &Connection,
    input: &ReportReopenInput,
    author: &str,
) -> Result<PlanningPeriodDetail, String> {
    let period_id = parse_period_id(&input.period_id)?;
    let period = load_period_detail_from_connection(transaction, &period_id.to_string())?;
    if let Some(expected) = input.expected_revision {
        if expected != period.summary.revision {
            return Err(format!(
                "STALE_REVISION: expected revision {expected}, current revision is {}",
                period.summary.revision
            ));
        }
    }
    if !period.summary.locked {
        return Err("period report is not finalized".into());
    }
    let next_revision = period.summary.revision + 1;
    let now = now_rfc3339();
    transaction
        .execute(
            "UPDATE planning_periods SET locked=0, revision=?2, updated_at=?3 WHERE id=?1",
            params![period_id, next_revision, now],
        )
        .map_err(|error| format!("failed to unlock period: {error}"))?;
    write_period_revision(transaction, period_id, next_revision, author)?;
    load_period_detail_from_connection(transaction, &period_id.to_string())
}

fn compute_preview_token(
    period: &PlanningPeriodDetail,
    progress: &Value,
) -> Result<String, String> {
    let tree = crate::categories::load_task_category_tree()?;
    let payload = json!({
        "periodRevision": period.summary.revision,
        "period": serde_json::to_value(period).map_err(|e| e.to_string())?,
        "progress": progress,
        "categories": tree,
    });
    hash_json(&payload)
}

fn build_snapshot(
    period: &PlanningPeriodDetail,
    progress: &Value,
    draft: Option<&ReportDraft>,
) -> Value {
    let tasks = progress["rows"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = period
        .items
        .iter()
        .map(|item| {
            json!({
                "id": item.id, "kind": item.kind, "title": item.title,
                "dueDate": item.due_date, "done": item.done
            })
        })
        .collect();
    let targets: Vec<Value> = progress["rows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            json!({
                "targetId": row["targetId"], "title": row["title"], "mode": row["mode"],
                "targetMinutes": row["targetMinutes"], "factMinutes": row["factMinutes"],
                "expectedMinutes": row["expectedMinutes"], "deviationMinutes": row["deviationMinutes"],
                "remainingMinutes": row["remainingMinutes"], "status": row["status"],
                "statusText": row["statusText"], "forecastMinutes": row["forecastMinutes"],
                "isGroup": row["isGroup"], "members": row["members"],
                "exclusions": row["exclusions"], "customSchedule": row["customSchedule"],
                "warnings": row["warnings"], "notes": row["notes"],
                "unresolvedRule": row["unresolvedRule"],
            })
        })
        .collect();
    let _ = tasks;
    json!({
        "formatVersion": PLANNING_FORMAT_VERSION,
        "period": {
            "id": period.summary.id,
            "title": period.summary.title,
            "startDate": period.summary.start_date,
            "endDate": period.summary.end_date,
            "endDateExclusive": period.summary.end_date_exclusive,
            "focus": period.focus,
            "notes": period.notes,
            "availableMinutes": period.summary.available_minutes,
            "reservedMinutes": period.summary.reserved_minutes,
            "revision": period.summary.revision,
        },
        "items": items,
        "targets": targets,
        "progress": progress,
        "warnings": progress["warnings"],
        "draft": draft.map(|draft| json!({
            "successes": draft.successes,
            "obstacles": draft.obstacles,
            "nextSteps": draft.next_steps,
            "author": draft.author,
            "updatedAt": draft.updated_at,
        })),
    })
}
