use crate::tasks::{InteractionTypeOption, RelationshipPersonOption, TaskRelationshipMetadata};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;

pub const CATEGORY_ID: &str = "10036";

pub fn load_active_relationship_people() -> Result<Vec<RelationshipPersonOption>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_active_people(&connection)
}
pub fn load_active_interaction_types() -> Result<Vec<InteractionTypeOption>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_active_interactions(&connection)
}
pub(crate) fn load_active_people(
    connection: &Connection,
) -> Result<Vec<RelationshipPersonOption>, String> {
    let mut statement = connection.prepare("SELECT p.id, p.name, COALESCE(p.relationship_type_id,''), COALESCE(p.relationship_label,rt.label,'') FROM relationship_people p LEFT JOIN relationship_types rt ON rt.id=p.relationship_type_id WHERE p.is_archived=0 AND p.is_legacy=0 ORDER BY p.name, p.id").map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| {
            Ok(RelationshipPersonOption {
                id: r.get::<_, i64>(0)?.to_string(),
                name: r.get(1)?,
                relationship_type_id: r.get(2)?,
                relationship_type_label: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}
pub(crate) fn load_active_interactions(
    connection: &Connection,
) -> Result<Vec<InteractionTypeOption>, String> {
    let mut statement = connection
        .prepare("SELECT id,label FROM interaction_types WHERE is_archived=0 ORDER BY label, id")
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| {
            Ok(InteractionTypeOption {
                id: r.get(0)?,
                label: r.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}
pub(crate) fn load_task_relationship(
    connection: &Connection,
    task_id: i64,
    interaction_type_id: Option<String>,
) -> Result<Option<TaskRelationshipMetadata>, String> {
    let Some(interaction_id) = interaction_type_id else {
        return Ok(None);
    };
    let interaction = connection
        .query_row(
            "SELECT id,label FROM interaction_types WHERE id=?1",
            [&interaction_id],
            |r| {
                Ok(InteractionTypeOption {
                    id: r.get(0)?,
                    label: r.get(1)?,
                })
            },
        )
        .map_err(|e| format!("failed to load interaction type: {e}"))?;
    let mut statement = connection.prepare("SELECT p.id,p.name,COALESCE(p.relationship_type_id,''),COALESCE(p.relationship_label,rt.label,'') FROM task_relationship_participants trp JOIN relationship_people p ON p.id=trp.person_id LEFT JOIN relationship_types rt ON rt.id=p.relationship_type_id WHERE trp.task_id=?1 ORDER BY p.name,p.id").map_err(|e| e.to_string())?;
    let participants = statement
        .query_map([task_id], |r| {
            Ok(RelationshipPersonOption {
                id: r.get::<_, i64>(0)?.to_string(),
                name: r.get(1)?,
                relationship_type_id: r.get(2)?,
                relationship_type_label: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(Some(TaskRelationshipMetadata {
        interaction_type: interaction,
        participants,
    }))
}
pub(crate) fn task_participant_ids(
    connection: &Connection,
    task_id: i64,
) -> Result<Vec<i64>, String> {
    let mut s = connection
        .prepare("SELECT person_id FROM task_relationship_participants WHERE task_id=?1")
        .map_err(|e| e.to_string())?;
    let rows = s
        .query_map([task_id], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}
pub(crate) fn count_task_participants(
    connection: &Connection,
    task_id: i64,
) -> Result<i64, String> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM task_relationship_participants WHERE task_id = ?1",
            [task_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to count relationship participants: {error}"))
}
pub(crate) fn validate_metadata(
    connection: &Connection,
    interaction_id: &str,
    person_ids: &[String],
    existing_interaction: Option<&str>,
    existing_people: &[i64],
) -> Result<(String, Vec<i64>), String> {
    let interaction_id =
        crate::storage::normalize_non_empty_text(interaction_id, "relationship.interactionTypeId")?;
    if person_ids.is_empty() {
        return Err("relationship.personIds must include at least one person".into());
    }
    let active_or_existing = connection
        .query_row(
            "SELECT is_archived FROM interaction_types WHERE id=?1",
            [&interaction_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("interaction type '{interaction_id}' does not exist"))?
        == 0
        || existing_interaction == Some(interaction_id.as_str());
    if !active_or_existing {
        return Err(format!("interaction type '{interaction_id}' is archived"));
    }
    let mut unique = HashSet::new();
    let mut parsed = Vec::new();
    for id in person_ids {
        let person_id =
            crate::storage::parse_optional_i64_id(Some(id.clone()), "relationship.personIds")?
                .ok_or_else(|| "relationship person id cannot be empty".to_string())?;
        if !unique.insert(person_id) {
            return Err("relationship.personIds cannot contain duplicates".into());
        }
        let (archived, is_legacy): (i64, i64) = connection
            .query_row(
                "SELECT is_archived, is_legacy FROM relationship_people WHERE id=?1",
                [person_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("relationship person id {person_id} does not exist"))?;
        if (archived != 0 || is_legacy != 0) && !existing_people.contains(&person_id) {
            return Err(format!("relationship person id {person_id} is archived"));
        }
        parsed.push(person_id);
    }
    Ok((interaction_id, parsed))
}
pub(crate) fn replace_participants(
    connection: &Connection,
    task_id: i64,
    person_ids: &[i64],
) -> Result<(), String> {
    connection
        .execute(
            "DELETE FROM task_relationship_participants WHERE task_id=?1",
            [task_id],
        )
        .map_err(|e| e.to_string())?;
    for person_id in person_ids {
        connection
            .execute(
                "INSERT INTO task_relationship_participants (task_id,person_id) VALUES (?1,?2)",
                params![task_id, person_id],
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[cfg(debug_assertions)]
pub fn seed_dev_relationship_people() -> Result<(), String> {
    let c = crate::storage::open_app_database_connection()?;
    for (name, type_id) in [
        ("Мама", "family"),
        ("Участник А", "best-friend"),
        ("Участник Б", "girlfriend"),
    ] {
        c.execute("INSERT INTO relationship_people (name,relationship_type_id) SELECT ?1,?2 WHERE NOT EXISTS (SELECT 1 FROM relationship_people WHERE name=?1 AND relationship_type_id=?2)",params![name,type_id]).map_err(|e|e.to_string())?;
    }
    Ok(())
}
#[cfg(test)]
pub(crate) fn seed_test_relationship_people(connection: &Connection) -> Result<Vec<i64>, String> {
    let fixtures = [
        ("Мама", "family"),
        ("Участник А", "best-friend"),
        ("Участник Б", "girlfriend"),
    ];
    let mut ids = Vec::with_capacity(fixtures.len());
    for (name, relationship_type_id) in fixtures {
        connection
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id)
             SELECT ?1, ?2
             WHERE NOT EXISTS (
                 SELECT 1 FROM relationship_people
                 WHERE name = ?1 AND relationship_type_id = ?2
             )",
                params![name, relationship_type_id],
            )
            .map_err(|error| format!("failed to seed relationship test person: {error}"))?;
        ids.push(connection.query_row(
            "SELECT id FROM relationship_people WHERE name = ?1 AND relationship_type_id = ?2 ORDER BY id LIMIT 1",
            params![name, relationship_type_id],
            |row| row.get(0),
        ).map_err(|error| format!("failed to read relationship test person: {error}"))?);
    }
    Ok(ids)
}
