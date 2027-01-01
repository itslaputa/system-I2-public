use super::{TaskProjectContext, TaskRecord};
use rusqlite::{params, Connection, OptionalExtension};

const TASK_QUERY: &str = "SELECT t.id, t.category_id, t.time_length, t.date, t.note, t.project_id,
    p.name, t.is_project_closing_task, t.interaction_type_id,
    context.project_type_id, context.action_id, context.recorded_at_capture, created.created_at
    FROM tasks t
    LEFT JOIN projects p ON p.id = t.project_id
    LEFT JOIN task_project_context context ON context.task_id = t.id
    LEFT JOIN task_created_times created ON created.task_id = t.id";

struct StoredTaskRecord {
    record: TaskRecord,
    interaction_type_id: Option<String>,
}

pub(crate) fn insert_task_into_connection(
    connection: &Connection,
    category_id: &str,
    time_length: i64,
    date: &str,
    project_id: Option<i64>,
    is_project_closing_task: bool,
    note: Option<&str>,
    interaction_type_id: Option<&str>,
) -> Result<i64, String> {
    validate_project_exists(connection, project_id)?;

    connection
        .execute(
            "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note, interaction_type_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![category_id, time_length, date, project_id, if is_project_closing_task { 1_i64 } else { 0_i64 }, note, interaction_type_id],
        )
        .map_err(|error| format!("failed to insert task into sqlite: {error}"))?;

    let id = connection.last_insert_rowid();
    connection
        .execute(
            "INSERT INTO task_created_times(task_id, created_at) VALUES (?1, ?2)",
            params![id, chrono::Utc::now().to_rfc3339()],
        )
        .map_err(|e| format!("failed to save task creation time: {e}"))?;
    Ok(id)
}

pub(crate) fn update_task_in_connection(
    connection: &Connection,
    task_id: i64,
    category_id: &str,
    time_length: i64,
    date: &str,
    project_id: Option<i64>,
    is_project_closing_task: bool,
    note: Option<&str>,
    interaction_type_id: Option<&str>,
) -> Result<(), String> {
    validate_project_exists(connection, project_id)?;

    let updated_rows = connection
        .execute(
            "UPDATE tasks
             SET category_id = ?2,
                 time_length = ?3,
                 date = ?4,
                 project_id = ?5,
                 is_project_closing_task = ?6,
                 note = ?7,
                 interaction_type_id = ?8
             WHERE id = ?1",
            params![
                task_id,
                category_id,
                time_length,
                date,
                project_id,
                if is_project_closing_task {
                    1_i64
                } else {
                    0_i64
                },
                note,
                interaction_type_id
            ],
        )
        .map_err(|error| format!("failed to update task {task_id}: {error}"))?;

    if updated_rows == 0 {
        return Err(format!("task id {task_id} does not exist"));
    }

    Ok(())
}

pub(crate) fn load_task_records_from_connection(
    connection: &Connection,
) -> Result<Vec<TaskRecord>, String> {
    let mut statement = connection
        .prepare(&format!("{TASK_QUERY} ORDER BY t.date DESC, t.id DESC"))
        .map_err(|error| format!("failed to prepare task list query: {error}"))?;

    let task_rows = statement
        .query_map([], map_task_row)
        .map_err(|error| format!("failed to load task rows: {error}"))?;

    let stored_records = task_rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect task rows: {error}"))?;

    stored_records
        .into_iter()
        .map(|stored| hydrate_task_relationship(connection, stored))
        .collect()
}

pub(crate) fn load_task_record_by_id(
    connection: &Connection,
    task_id: i64,
) -> Result<Option<TaskRecord>, String> {
    connection
        .query_row(
            &format!("{TASK_QUERY} WHERE t.id = ?1"),
            [task_id],
            map_task_row,
        )
        .optional()
        .map_err(|error| format!("failed to load task {task_id}: {error}"))?
        .map(|stored| hydrate_task_relationship(connection, stored))
        .transpose()
}

fn map_task_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredTaskRecord> {
    let project_context = match row.get::<_, Option<String>>(9)? {
        Some(project_type_id) => Some(TaskProjectContext {
            project_type_id,
            action_id: row.get(10)?,
            recorded_at_capture: row.get(11)?,
        }),
        None => None,
    };
    Ok(StoredTaskRecord {
        record: TaskRecord {
            id: row.get::<_, i64>(0)?.to_string(),
            category_id: row.get(1)?,
            time_length: row.get(2)?,
            created_at: row.get(12)?,
            date: row.get(3)?,
            note: row.get(4)?,
            project_id: row.get::<_, Option<i64>>(5)?.map(|value| value.to_string()),
            project_label: row.get(6)?,
            project_context,
            is_project_closing_task: row.get::<_, i64>(7)? != 0,
            relationship: None,
            relationship_integrity_error: None,
            goal_ids: Vec::new(),
        },
        interaction_type_id: row.get(8)?,
    })
}

fn hydrate_task_relationship(
    connection: &Connection,
    mut stored: StoredTaskRecord,
) -> Result<TaskRecord, String> {
    let task_id = stored
        .record
        .id
        .parse::<i64>()
        .map_err(|_| "invalid task id".to_string())?;
    stored.record.relationship = crate::relationships::load_task_relationship(
        connection,
        task_id,
        stored.interaction_type_id,
    )?;
    let participant_count = crate::relationships::count_task_participants(connection, task_id)?;
    stored.record.goal_ids = crate::goals::load_task_goal_ids(connection, task_id)?;
    stored.record.relationship_integrity_error = match &stored.record.relationship {
        Some(metadata) if metadata.participants.is_empty() => {
            Some("Relationship task has an interaction type but no participants.".to_string())
        }
        None if participant_count > 0 => {
            Some("Relationship task has participants but no interaction type.".to_string())
        }
        _ => None,
    };
    Ok(stored.record)
}

fn validate_project_exists(connection: &Connection, project_id: Option<i64>) -> Result<(), String> {
    if let Some(project_id) = project_id {
        let project_exists = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
                [project_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|error| format!("failed to validate project {project_id}: {error}"))?
            != 0;

        if !project_exists {
            return Err(format!("project id {project_id} does not exist"));
        }
    }

    Ok(())
}
