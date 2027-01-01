use super::AnalyticsDailyPoint;
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub(super) struct AnalyticsTaskRow {
    pub id: String,
    pub category_id: String,
    pub time_length: i64,
    pub date: String,
    pub note: Option<String>,
    pub project_id: Option<String>,
    pub project_label: Option<String>,
    pub project_note: Option<String>,
    pub project_is_done: bool,
    pub is_project_closing_task: bool,
    pub interaction_type_id: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct RelationshipEngagementRow {
    pub person_id: String,
    pub name: String,
    pub relationship_type_label: String,
    pub sessions: i64,
    pub last_date: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct PersonInteractionMinutesRow {
    pub person_id: String,
    pub interaction_type_id: String,
    pub total_minutes: i64,
    pub task_count: i64,
}

pub(super) fn load_person_interaction_minutes(
    connection: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<Vec<PersonInteractionMinutesRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT x.person_id, t.interaction_type_id, SUM(t.time_length), COUNT(DISTINCT t.id)
             FROM task_relationship_participants x
             JOIN tasks t ON t.id = x.task_id
             WHERE t.date >= ?1 AND t.date <= ?2 AND t.interaction_type_id IS NOT NULL
             GROUP BY x.person_id, t.interaction_type_id
             ORDER BY x.person_id ASC, t.interaction_type_id ASC",
        )
        .map_err(|error| format!("failed to prepare person interaction minutes query: {error}"))?;

    let rows = statement
        .query_map([start_date, end_date], |row| {
            Ok(PersonInteractionMinutesRow {
                person_id: row.get::<_, i64>(0)?.to_string(),
                interaction_type_id: row.get(1)?,
                total_minutes: row.get(2)?,
                task_count: row.get(3)?,
            })
        })
        .map_err(|error| format!("failed to query person interaction minutes: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect person interaction minutes: {error}"))
}

pub(super) fn load_ranged_task_rows(
    connection: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<Vec<AnalyticsTaskRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.category_id, t.time_length, t.date, t.note, t.project_id, p.name, p.note, p.is_done, t.is_project_closing_task, t.interaction_type_id
             FROM tasks t
             LEFT JOIN projects p ON p.id = t.project_id
             WHERE t.date >= ?1 AND t.date <= ?2
             ORDER BY t.date ASC, t.id ASC",
        )
        .map_err(|error| format!("failed to prepare analytics task query: {error}"))?;

    let rows = statement
        .query_map([start_date, end_date], |row| {
            let project_id = row.get::<_, Option<i64>>(5)?.map(|value| value.to_string());

            Ok(AnalyticsTaskRow {
                id: row.get::<_, i64>(0)?.to_string(),
                category_id: row.get(1)?,
                time_length: row.get(2)?,
                date: row.get(3)?,
                note: row.get(4)?,
                project_id,
                project_label: row.get::<_, Option<String>>(6)?,
                project_note: row.get::<_, Option<String>>(7)?,
                project_is_done: row.get::<_, Option<i64>>(8)?.unwrap_or(0) != 0,
                is_project_closing_task: row.get::<_, i64>(9)? != 0,
                interaction_type_id: row.get(10)?,
            })
        })
        .map_err(|error| format!("failed to query analytics task rows: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect analytics task rows: {error}"))
}

/// Keep the join separate from the ledger so a group meeting stays one row.
pub(super) fn load_participant_ids(
    connection: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut statement = connection
        .prepare(
            "SELECT x.task_id, x.person_id FROM task_relationship_participants x
             JOIN tasks t ON t.id = x.task_id WHERE t.date BETWEEN ?1 AND ?2
             ORDER BY x.task_id, x.person_id",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([start_date, end_date], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(|error| error.to_string())?;
    let mut people = BTreeMap::<String, Vec<String>>::new();
    for row in rows {
        let (task, person) = row.map_err(|error| error.to_string())?;
        people.entry(task.to_string()).or_default().push(person.to_string());
    }
    Ok(people)
}

pub(super) fn load_relationship_engagement_rows(
    connection: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<Vec<RelationshipEngagementRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT p.id, p.name, COALESCE(p.relationship_label, rt.label, ''), COUNT(DISTINCT t.id), MAX(t.date)
             FROM task_relationship_participants x
             JOIN tasks t ON t.id = x.task_id
             JOIN relationship_people p ON p.id = x.person_id
             LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id
             WHERE t.date >= ?1 AND t.date <= ?2
             GROUP BY p.id, p.name, p.relationship_label, rt.label
             ORDER BY COUNT(DISTINCT t.id) DESC, p.name ASC, p.id ASC",
        )
        .map_err(|error| format!("failed to prepare relationship engagement query: {error}"))?;

    let rows = statement
        .query_map([start_date, end_date], |row| {
            Ok(RelationshipEngagementRow {
                person_id: row.get::<_, i64>(0)?.to_string(),
                name: row.get(1)?,
                relationship_type_label: row.get(2)?,
                sessions: row.get(3)?,
                last_date: row.get(4)?,
            })
        })
        .map_err(|error| format!("failed to query relationship engagement: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect relationship engagement: {error}"))
}

pub(super) fn load_interaction_type_labels(
    connection: &Connection,
) -> Result<BTreeMap<String, String>, String> {
    let mut statement = connection
        .prepare("SELECT id, label FROM interaction_types")
        .map_err(|error| format!("failed to prepare interaction label query: {error}"))?;

    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| format!("failed to query interaction labels: {error}"))?;

    rows.collect::<Result<BTreeMap<_, _>, _>>()
        .map_err(|error| format!("failed to collect interaction labels: {error}"))
}

pub(super) fn load_daily_series(
    connection: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<Vec<AnalyticsDailyPoint>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH RECURSIVE date_range(day) AS (
                SELECT ?1
                UNION ALL
                SELECT date(day, '+1 day')
                FROM date_range
                WHERE day < ?2
            )
            SELECT
                date_range.day,
                COALESCE(SUM(tasks.time_length), 0) AS total_minutes,
                COALESCE(COUNT(tasks.id), 0) AS task_count
            FROM date_range
            LEFT JOIN tasks ON tasks.date = date_range.day
            GROUP BY date_range.day
            ORDER BY date_range.day ASC
            "#,
        )
        .map_err(|error| format!("failed to prepare analytics daily series query: {error}"))?;

    let rows = statement
        .query_map([start_date, end_date], |row| {
            Ok(AnalyticsDailyPoint {
                date: row.get(0)?,
                total_minutes: row.get(1)?,
                task_count: row.get(2)?,
                category_breakdown: vec![],
                project_breakdown: vec![],
            })
        })
        .map_err(|error| format!("failed to query analytics daily series: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect analytics daily series: {error}"))
}

pub(super) fn load_total_minutes(
    connection: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<i64, String> {
    connection
        .query_row(
            "SELECT COALESCE(SUM(time_length), 0) FROM tasks WHERE date >= ?1 AND date <= ?2",
            [start_date, end_date],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|error| {
            format!("failed to load analytics total minutes for {start_date}..{end_date}: {error}")
        })?
        .ok_or_else(|| "failed to read analytics total minutes".to_string())
}
