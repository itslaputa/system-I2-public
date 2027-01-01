use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct StorageInspectorSnapshot {
    pub tasks: Vec<StorageInspectorTaskRow>,
    pub relationship_people: Vec<StorageInspectorPersonRow>,
    pub relationship_types: Vec<StorageInspectorLookupRow>,
    pub interaction_types: Vec<StorageInspectorLookupRow>,
    pub participant_links: Vec<StorageInspectorParticipantLinkRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageInspectorTaskRow {
    pub id: String,
    pub category_id: String,
    pub time_length: i64,
    pub date: String,
    pub note: Option<String>,
    pub project_id: Option<String>,
    pub project_label: Option<String>,
    pub is_project_closing_task: bool,
    pub interaction_type_id: Option<String>,
    pub interaction_type_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageInspectorPersonRow {
    pub id: String,
    pub name: String,
    pub relationship_type_id: String,
    pub relationship_type_label: String,
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageInspectorLookupRow {
    pub id: String,
    pub label: String,
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageInspectorParticipantLinkRow {
    pub task_id: String,
    pub person_id: String,
    pub person_name: String,
}

pub fn load_storage_inspector_snapshot() -> Result<StorageInspectorSnapshot, String> {
    let connection = super::open_app_database_connection()?;
    load_storage_inspector_snapshot_from_connection(&connection)
}

fn load_storage_inspector_snapshot_from_connection(
    connection: &Connection,
) -> Result<StorageInspectorSnapshot, String> {
    Ok(StorageInspectorSnapshot {
        tasks: load_task_rows(connection)?,
        relationship_people: load_people_rows(connection)?,
        relationship_types: load_lookup_rows(connection, "relationship_types")?,
        interaction_types: load_lookup_rows(connection, "interaction_types")?,
        participant_links: load_participant_link_rows(connection)?,
    })
}

fn load_task_rows(connection: &Connection) -> Result<Vec<StorageInspectorTaskRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.category_id, t.time_length, t.date, t.note, t.project_id, p.name,
                    t.is_project_closing_task, t.interaction_type_id, it.label
             FROM tasks t
             LEFT JOIN projects p ON p.id = t.project_id
             LEFT JOIN interaction_types it ON it.id = t.interaction_type_id
             ORDER BY t.date DESC, t.id DESC",
        )
        .map_err(|error| format!("failed to prepare storage inspector task query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(StorageInspectorTaskRow {
                id: row.get::<_, i64>(0)?.to_string(),
                category_id: row.get(1)?,
                time_length: row.get(2)?,
                date: row.get(3)?,
                note: row.get(4)?,
                project_id: row.get::<_, Option<i64>>(5)?.map(|value| value.to_string()),
                project_label: row.get(6)?,
                is_project_closing_task: row.get::<_, i64>(7)? != 0,
                interaction_type_id: row.get(8)?,
                interaction_type_label: row.get(9)?,
            })
        })
        .map_err(|error| format!("failed to query storage inspector tasks: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect storage inspector tasks: {error}"))
}

fn load_people_rows(connection: &Connection) -> Result<Vec<StorageInspectorPersonRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT p.id, p.name, COALESCE(p.relationship_type_id, ''), COALESCE(p.relationship_label, rt.label, ''), p.is_archived
             FROM relationship_people p
             LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id
             ORDER BY p.id ASC",
        )
        .map_err(|error| format!("failed to prepare storage inspector people query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(StorageInspectorPersonRow {
                id: row.get::<_, i64>(0)?.to_string(),
                name: row.get(1)?,
                relationship_type_id: row.get(2)?,
                relationship_type_label: row.get(3)?,
                is_archived: row.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(|error| format!("failed to query storage inspector people: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect storage inspector people: {error}"))
}

fn load_lookup_rows(
    connection: &Connection,
    table_name: &str,
) -> Result<Vec<StorageInspectorLookupRow>, String> {
    let sql = format!("SELECT id, label, is_archived FROM {table_name} ORDER BY id ASC");
    let mut statement = connection.prepare(&sql).map_err(|error| {
        format!("failed to prepare storage inspector {table_name} query: {error}")
    })?;
    let rows = statement
        .query_map([], |row| {
            Ok(StorageInspectorLookupRow {
                id: row.get(0)?,
                label: row.get(1)?,
                is_archived: row.get::<_, i64>(2)? != 0,
            })
        })
        .map_err(|error| format!("failed to query storage inspector {table_name}: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect storage inspector {table_name}: {error}"))
}

fn load_participant_link_rows(
    connection: &Connection,
) -> Result<Vec<StorageInspectorParticipantLinkRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT trp.task_id, trp.person_id, p.name
             FROM task_relationship_participants trp
             JOIN relationship_people p ON p.id = trp.person_id
             ORDER BY trp.task_id ASC, trp.person_id ASC",
        )
        .map_err(|error| {
            format!("failed to prepare storage inspector participant query: {error}")
        })?;
    let rows = statement
        .query_map([], |row| {
            Ok(StorageInspectorParticipantLinkRow {
                task_id: row.get::<_, i64>(0)?.to_string(),
                person_id: row.get::<_, i64>(1)?.to_string(),
                person_name: row.get(2)?,
            })
        })
        .map_err(|error| format!("failed to query storage inspector participants: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect storage inspector participant links: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_task_rows_separate_from_multiple_participant_links() {
        let database_path = crate::test_support::unique_temp_database_path("storage-inspector");
        crate::storage::init_database_at_path(&database_path).unwrap();
        let connection =
            crate::storage::open_app_database_connection_for_tests(&database_path).unwrap();
        connection
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id) VALUES ('Тест А', 'friend')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id) VALUES ('Тест А', 'family')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, interaction_type_id) VALUES ('10036', 120, '2026-03-18', 'walk')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (1, 1), (1, 2)",
                [],
            )
            .unwrap();

        let snapshot = load_storage_inspector_snapshot_from_connection(&connection).unwrap();
        assert_eq!(snapshot.tasks.len(), 1);
        assert_eq!(snapshot.tasks[0].time_length, 120);
        assert_eq!(
            snapshot.tasks[0].interaction_type_id.as_deref(),
            Some("walk")
        );
        assert_eq!(snapshot.participant_links.len(), 2);
        assert_eq!(snapshot.participant_links[0].person_name, "Тест А");
        assert_ne!(
            snapshot.participant_links[0].person_id,
            snapshot.participant_links[1].person_id
        );

        crate::test_support::cleanup_database_artifacts(&database_path);
    }
}
