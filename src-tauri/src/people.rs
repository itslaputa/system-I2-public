use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipPersonItem {
    pub person_id: String,
    pub name: String,
    pub relationship_type_id: String,
    pub relationship_type_label: String,
    pub is_archived: bool,
    pub task_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipTypeItem {
    pub type_id: String,
    pub label: String,
    pub is_archived: bool,
    pub people_count: i64,
}

#[derive(Debug, Clone)]
pub struct AddRelationshipPersonInput {
    pub name: String,
    pub relationship_type_id: String,
}

#[derive(Debug, Clone)]
pub struct UpdateRelationshipPersonInput {
    pub person_id: String,
    pub name: String,
    pub relationship_type_id: String,
}

impl<'de> Deserialize<'de> for AddRelationshipPersonInput {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Raw {
            name: String,
            relationship_type_id: Option<String>,
            relationship_label: Option<String>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let value = raw
            .relationship_label
            .map(|label| format!("@label:{label}"))
            .or(raw.relationship_type_id)
            .ok_or_else(|| serde::de::Error::missing_field("relationshipLabel"))?;
        Ok(Self {
            name: raw.name,
            relationship_type_id: value,
        })
    }
}

impl<'de> Deserialize<'de> for UpdateRelationshipPersonInput {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Raw {
            person_id: String,
            name: String,
            relationship_type_id: Option<String>,
            relationship_label: Option<String>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let value = raw
            .relationship_label
            .map(|label| format!("@label:{label}"))
            .or(raw.relationship_type_id)
            .ok_or_else(|| serde::de::Error::missing_field("relationshipLabel"))?;
        Ok(Self {
            person_id: raw.person_id,
            name: raw.name,
            relationship_type_id: value,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRelationshipPersonArchivedInput {
    pub person_id: String,
    pub archived: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRelationshipPersonInput {
    pub person_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRelationshipTypeInput {
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRelationshipTypeInput {
    pub type_id: String,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRelationshipTypeArchivedInput {
    pub type_id: String,
    pub archived: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRelationshipTypeInput {
    pub type_id: String,
}

pub fn load_relationship_people_list() -> Result<Vec<RelationshipPersonItem>, String> {
    let connection = crate::storage::open_app_database_connection()?;

    let mut statement = connection
        .prepare(
            "SELECT p.id, p.name, COALESCE(p.relationship_type_id, ''),
                    COALESCE(p.relationship_label, rt.label, ''), p.is_archived,
                    (SELECT COUNT(*) FROM task_relationship_participants trp WHERE trp.person_id = p.id)
             FROM relationship_people p
             LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id
             WHERE p.is_legacy = 0
             ORDER BY p.name ASC, p.id ASC",
        )
        .map_err(|error| format!("failed to prepare relationship people list query: {error}"))?;

    let rows = statement
        .query_map([], map_relationship_person_row)
        .map_err(|error| format!("failed to load relationship people rows: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect relationship people rows: {error}"))?;

    Ok(rows)
}

pub fn add_relationship_person(
    input: AddRelationshipPersonInput,
) -> Result<RelationshipPersonItem, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let tx = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let result = add_relationship_person_in_transaction(&tx, input)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}
pub(crate) fn add_relationship_person_in_transaction(
    connection: &Connection,
    input: AddRelationshipPersonInput,
) -> Result<RelationshipPersonItem, String> {
    let normalized_name = crate::storage::normalize_non_empty_text(&input.name, "person name")?;
    let raw_value = input.relationship_type_id.strip_prefix("@label:");
    let normalized_value = crate::storage::normalize_non_empty_text(
        raw_value.unwrap_or(&input.relationship_type_id),
        "relationship label",
    )?;
    let legacy_type = connection
        .query_row(
            "SELECT label FROM relationship_types WHERE id=?1",
            [&normalized_value],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| format!("failed to load relationship type: {e}"))?;
    let (type_id, label) = if let Some(label) = raw_value {
        (
            None,
            crate::storage::normalize_non_empty_text(label, "relationship label")?,
        )
    } else {
        match legacy_type {
            Some(label) => {
                validate_relationship_type_is_active(&connection, &normalized_value)?;
                (Some(normalized_value), label)
            }
            None => {
                return Err(format!(
                    "relationship type '{normalized_value}' does not exist"
                ))
            }
        }
    };

    connection
        .execute(
            "INSERT INTO relationship_people (name, relationship_type_id, relationship_label) VALUES (?1, ?2, ?3)",
            params![normalized_name, type_id, label],
        )
        .map_err(|error| format!("failed to insert relationship person: {error}"))?;

    let created_person_id = connection.last_insert_rowid();

    load_relationship_person_item(&connection, created_person_id)?.ok_or_else(|| {
        format!("failed to reload newly inserted relationship person id {created_person_id}")
    })
}

pub fn update_relationship_person(
    input: UpdateRelationshipPersonInput,
) -> Result<RelationshipPersonItem, String> {
    let parsed_person_id = parse_person_id(input.person_id)?;
    let normalized_name = crate::storage::normalize_non_empty_text(&input.name, "person name")?;
    let connection = crate::storage::open_app_database_connection()?;
    let raw_value = input.relationship_type_id.strip_prefix("@label:");
    let normalized_value = crate::storage::normalize_non_empty_text(
        raw_value.unwrap_or(&input.relationship_type_id),
        "relationship label",
    )?;

    ensure_relationship_person_exists(&connection, parsed_person_id)?;
    let typed_label = if raw_value.is_some() {
        None
    } else {
        connection
            .query_row(
                "SELECT label FROM relationship_types WHERE id=?1",
                [&normalized_value],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
    };
    let (relationship_type_id, normalized_relationship_label) = if let Some(label) = typed_label {
        let current_type: Option<String> = connection
            .query_row(
                "SELECT relationship_type_id FROM relationship_people WHERE id=?1",
                [parsed_person_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if current_type.as_deref() != Some(normalized_value.as_str()) {
            validate_relationship_type_is_active(&connection, &normalized_value)?;
        }
        (Some(normalized_value), label)
    } else {
        (None, normalized_value)
    };
    connection
        .execute(
            "UPDATE relationship_people
             SET name = ?2,
                 relationship_type_id = ?3,
                 relationship_label = ?4
             WHERE id = ?1",
            params![
                parsed_person_id,
                normalized_name,
                relationship_type_id,
                normalized_relationship_label
            ],
        )
        .map_err(|error| {
            format!("failed to update relationship person {parsed_person_id}: {error}")
        })?;

    load_relationship_person_item(&connection, parsed_person_id)?.ok_or_else(|| {
        format!("failed to reload updated relationship person id {parsed_person_id}")
    })
}

pub fn set_relationship_person_archived(
    input: SetRelationshipPersonArchivedInput,
) -> Result<RelationshipPersonItem, String> {
    let parsed_person_id = parse_person_id(input.person_id)?;
    let archived_flag = if input.archived { 1 } else { 0 };

    let connection = crate::storage::open_app_database_connection()?;
    ensure_relationship_person_exists(&connection, parsed_person_id)?;

    connection
        .execute(
            "UPDATE relationship_people SET is_archived = ?2 WHERE id = ?1",
            params![parsed_person_id, archived_flag],
        )
        .map_err(|error| {
            format!("failed to change archived state of relationship person {parsed_person_id}: {error}")
        })?;

    load_relationship_person_item(&connection, parsed_person_id)?.ok_or_else(|| {
        format!("failed to reload updated relationship person id {parsed_person_id}")
    })
}

pub fn delete_relationship_person(input: DeleteRelationshipPersonInput) -> Result<(), String> {
    let parsed_person_id = parse_person_id(input.person_id)?;

    let connection = crate::storage::open_app_database_connection()?;
    let person_name = require_relationship_person_name(&connection, parsed_person_id)?;

    let link_count = connection
        .query_row(
            "SELECT COUNT(*) FROM task_relationship_participants WHERE person_id = ?1",
            [parsed_person_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| {
            format!("failed to count task participant links of relationship person {parsed_person_id}: {error}")
        })?;

    if link_count > 0 {
        return Err(format!(
            "relationship person '{person_name}' has {link_count} task participant link(s) and cannot be deleted; archive the person instead"
        ));
    }

    let deleted_rows = connection
        .execute(
            "DELETE FROM relationship_people WHERE id = ?1",
            [parsed_person_id],
        )
        .map_err(|error| {
            format!("failed to delete relationship person {parsed_person_id}: {error}")
        })?;

    if deleted_rows == 0 {
        return Err(format!(
            "relationship person id {parsed_person_id} does not exist"
        ));
    }

    Ok(())
}

pub fn load_relationship_type_list() -> Result<Vec<RelationshipTypeItem>, String> {
    let connection = crate::storage::open_app_database_connection()?;

    let mut statement = connection
        .prepare(
            "SELECT rt.id, rt.label, rt.is_archived,
                    (SELECT COUNT(*) FROM relationship_people rp WHERE rp.relationship_type_id = rt.id)
             FROM relationship_types rt
             ORDER BY rt.label ASC, rt.id ASC",
        )
        .map_err(|error| format!("failed to prepare relationship type list query: {error}"))?;

    let rows = statement
        .query_map([], map_relationship_type_row)
        .map_err(|error| format!("failed to load relationship type rows: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to collect relationship type rows: {error}"))?;

    Ok(rows)
}

pub fn load_interaction_type_list() -> Result<Vec<RelationshipTypeItem>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    let mut statement = connection.prepare("SELECT id,label,is_archived,(SELECT COUNT(*) FROM tasks WHERE interaction_type_id=interaction_types.id) FROM interaction_types ORDER BY label,id")
        .map_err(|e| format!("failed to prepare interaction type list: {e}"))?;
    let rows = statement
        .query_map([], map_relationship_type_row)
        .map_err(|e| format!("failed to load interaction type list: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("failed to collect interaction type list: {e}"))?;
    Ok(rows)
}

pub fn add_interaction_type(
    input: AddRelationshipTypeInput,
) -> Result<RelationshipTypeItem, String> {
    let label = crate::storage::normalize_non_empty_text(&input.label, "interaction type label")?;
    let connection = crate::storage::open_app_database_connection()?;
    let exists: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM interaction_types WHERE label=?1",
            [&label],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        return Err("interaction type label already exists".into());
    }
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let id = format!("interaction-{millis}");
    connection
        .execute(
            "INSERT INTO interaction_types(id,label) VALUES(?1,?2)",
            params![id, label],
        )
        .map_err(|e| format!("failed to insert interaction type: {e}"))?;
    Ok(RelationshipTypeItem {
        type_id: id,
        label,
        is_archived: false,
        people_count: 0,
    })
}

pub fn update_interaction_type(
    input: UpdateRelationshipTypeInput,
) -> Result<RelationshipTypeItem, String> {
    let id = crate::storage::normalize_non_empty_text(&input.type_id, "type_id")?;
    let label = crate::storage::normalize_non_empty_text(&input.label, "interaction type label")?;
    let connection = crate::storage::open_app_database_connection()?;
    let duplicate: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM interaction_types WHERE label=?1 AND id<>?2",
            params![label, id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if duplicate > 0 {
        return Err("interaction type label already exists".into());
    }
    let changed = connection
        .execute(
            "UPDATE interaction_types SET label=?2 WHERE id=?1",
            params![id, label],
        )
        .map_err(|e| format!("failed to update interaction type: {e}"))?;
    if changed == 0 {
        return Err(format!("interaction type '{id}' does not exist"));
    }
    let (is_archived, count): (i64,i64) = connection.query_row("SELECT is_archived,(SELECT COUNT(*) FROM tasks WHERE interaction_type_id=interaction_types.id) FROM interaction_types WHERE id=?1", [&id], |r| Ok((r.get(0)?,r.get(1)?))).map_err(|e| e.to_string())?;
    Ok(RelationshipTypeItem {
        type_id: id,
        label,
        is_archived: is_archived != 0,
        people_count: count,
    })
}

pub fn add_relationship_type(
    input: AddRelationshipTypeInput,
) -> Result<RelationshipTypeItem, String> {
    let normalized_label =
        crate::storage::normalize_non_empty_text(&input.label, "relationship type label")?;

    let connection = crate::storage::open_app_database_connection()?;
    ensure_relationship_type_label_is_free(&connection, &normalized_label, None)?;

    let type_id = generate_unique_relationship_type_id(&connection)?;

    connection
        .execute(
            "INSERT INTO relationship_types (id, label) VALUES (?1, ?2)",
            params![type_id, normalized_label],
        )
        .map_err(|error| format!("failed to insert relationship type: {error}"))?;

    load_relationship_type_item(&connection, &type_id)?
        .ok_or_else(|| format!("failed to reload newly inserted relationship type '{type_id}'"))
}

pub fn update_relationship_type(
    input: UpdateRelationshipTypeInput,
) -> Result<RelationshipTypeItem, String> {
    let normalized_type_id = crate::storage::normalize_non_empty_text(&input.type_id, "type_id")?;
    let normalized_label =
        crate::storage::normalize_non_empty_text(&input.label, "relationship type label")?;

    let connection = crate::storage::open_app_database_connection()?;
    ensure_relationship_type_exists(&connection, &normalized_type_id)?;
    ensure_relationship_type_label_is_free(
        &connection,
        &normalized_label,
        Some(&normalized_type_id),
    )?;

    connection
        .execute(
            "UPDATE relationship_types SET label = ?2 WHERE id = ?1",
            params![normalized_type_id, normalized_label],
        )
        .map_err(|error| {
            format!("failed to update relationship type '{normalized_type_id}': {error}")
        })?;

    load_relationship_type_item(&connection, &normalized_type_id)?
        .ok_or_else(|| format!("failed to reload updated relationship type '{normalized_type_id}'"))
}

pub fn set_relationship_type_archived(
    input: SetRelationshipTypeArchivedInput,
) -> Result<RelationshipTypeItem, String> {
    let normalized_type_id = crate::storage::normalize_non_empty_text(&input.type_id, "type_id")?;
    let archived_flag = if input.archived { 1 } else { 0 };

    let connection = crate::storage::open_app_database_connection()?;
    ensure_relationship_type_exists(&connection, &normalized_type_id)?;

    connection
        .execute(
            "UPDATE relationship_types SET is_archived = ?2 WHERE id = ?1",
            params![normalized_type_id, archived_flag],
        )
        .map_err(|error| {
            format!("failed to change archived state of relationship type '{normalized_type_id}': {error}")
        })?;

    load_relationship_type_item(&connection, &normalized_type_id)?
        .ok_or_else(|| format!("failed to reload updated relationship type '{normalized_type_id}'"))
}

pub fn delete_relationship_type(input: DeleteRelationshipTypeInput) -> Result<(), String> {
    let normalized_type_id = crate::storage::normalize_non_empty_text(&input.type_id, "type_id")?;

    let connection = crate::storage::open_app_database_connection()?;
    let type_label = require_relationship_type_label(&connection, &normalized_type_id)?;

    let people_count = connection
        .query_row(
            "SELECT COUNT(*) FROM relationship_people WHERE relationship_type_id = ?1",
            [&normalized_type_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| {
            format!(
                "failed to count people using relationship type '{normalized_type_id}': {error}"
            )
        })?;

    if people_count > 0 {
        return Err(format!(
            "relationship type '{type_label}' is used by {people_count} people and cannot be deleted; archive the type instead"
        ));
    }

    let deleted_rows = connection
        .execute(
            "DELETE FROM relationship_types WHERE id = ?1",
            [&normalized_type_id],
        )
        .map_err(|error| {
            format!("failed to delete relationship type '{normalized_type_id}': {error}")
        })?;

    if deleted_rows == 0 {
        return Err(format!(
            "relationship type '{normalized_type_id}' does not exist"
        ));
    }

    Ok(())
}

fn parse_person_id(person_id: String) -> Result<i64, String> {
    crate::storage::parse_optional_i64_id(Some(person_id), "person_id")?
        .ok_or_else(|| "person_id cannot be empty".to_string())
}

fn validate_relationship_type_is_active(
    connection: &Connection,
    relationship_type_id: &str,
) -> Result<(), String> {
    let is_archived = connection
        .query_row(
            "SELECT is_archived FROM relationship_types WHERE id = ?1",
            [relationship_type_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|error| {
            format!("failed to verify relationship type '{relationship_type_id}': {error}")
        })?;

    match is_archived {
        None => Err(format!(
            "relationship type '{relationship_type_id}' does not exist"
        )),
        Some(0) => Ok(()),
        Some(_) => Err(format!(
            "relationship type '{relationship_type_id}' is archived and cannot be assigned to people"
        )),
    }
}

fn ensure_relationship_person_exists(
    connection: &Connection,
    person_id: i64,
) -> Result<(), String> {
    let person_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM relationship_people WHERE id = ?1)",
            [person_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("failed to verify relationship person {person_id}: {error}"))?
        != 0;

    if !person_exists {
        return Err(format!("relationship person id {person_id} does not exist"));
    }

    Ok(())
}

fn require_relationship_person_name(
    connection: &Connection,
    person_id: i64,
) -> Result<String, String> {
    connection
        .query_row(
            "SELECT name FROM relationship_people WHERE id = ?1",
            [person_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("failed to load relationship person {person_id}: {error}"))?
        .ok_or_else(|| format!("relationship person id {person_id} does not exist"))
}

fn ensure_relationship_type_exists(connection: &Connection, type_id: &str) -> Result<(), String> {
    let type_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM relationship_types WHERE id = ?1)",
            [type_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("failed to verify relationship type '{type_id}': {error}"))?
        != 0;

    if !type_exists {
        return Err(format!("relationship type '{type_id}' does not exist"));
    }

    Ok(())
}

fn require_relationship_type_label(
    connection: &Connection,
    type_id: &str,
) -> Result<String, String> {
    connection
        .query_row(
            "SELECT label FROM relationship_types WHERE id = ?1",
            [type_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("failed to load relationship type '{type_id}': {error}"))?
        .ok_or_else(|| format!("relationship type '{type_id}' does not exist"))
}

fn ensure_relationship_type_label_is_free(
    connection: &Connection,
    label: &str,
    exclude_type_id: Option<&str>,
) -> Result<(), String> {
    let label_taken = match exclude_type_id {
        Some(exclude_type_id) => connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM relationship_types WHERE trim(label) = ?1 AND id <> ?2)",
                params![label, exclude_type_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|error| {
                format!("failed to check existing relationship type labels: {error}")
            })?
            != 0,
        None => connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM relationship_types WHERE trim(label) = ?1)",
                [label],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|error| {
                format!("failed to check existing relationship type labels: {error}")
            })?
            != 0,
    };

    if label_taken {
        return Err("relationship type label already exists".to_string());
    }

    Ok(())
}

fn generate_unique_relationship_type_id(connection: &Connection) -> Result<String, String> {
    let current_millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| format!("failed to read system clock for relationship type id: {error}"))?
        .as_millis();

    let mut candidate_millis = current_millis;
    loop {
        let candidate = format!("type-{candidate_millis}");
        let existing_type = connection
            .query_row(
                "SELECT 1 FROM relationship_types WHERE id = ?1",
                [&candidate],
                |_| Ok(()),
            )
            .optional()
            .map_err(|error| {
                format!("failed to check relationship type id '{candidate}': {error}")
            })?;

        if existing_type.is_none() {
            return Ok(candidate);
        }

        candidate_millis += 1;
    }
}

fn load_relationship_person_item(
    connection: &Connection,
    person_id: i64,
) -> Result<Option<RelationshipPersonItem>, String> {
    connection
        .query_row(
            "SELECT p.id, p.name, COALESCE(p.relationship_type_id, ''),
                    COALESCE(p.relationship_label, rt.label, ''), p.is_archived,
                    (SELECT COUNT(*) FROM task_relationship_participants trp WHERE trp.person_id = p.id)
             FROM relationship_people p
             LEFT JOIN relationship_types rt ON rt.id = p.relationship_type_id
             WHERE p.id = ?1",
            [person_id],
            map_relationship_person_row,
        )
        .optional()
        .map_err(|error| {
            format!("failed to load relationship person {person_id}: {error}")
        })
}

fn load_relationship_type_item(
    connection: &Connection,
    type_id: &str,
) -> Result<Option<RelationshipTypeItem>, String> {
    connection
        .query_row(
            "SELECT rt.id, rt.label, rt.is_archived,
                    (SELECT COUNT(*) FROM relationship_people rp WHERE rp.relationship_type_id = rt.id)
             FROM relationship_types rt
             WHERE rt.id = ?1",
            [type_id],
            map_relationship_type_row,
        )
        .optional()
        .map_err(|error| {
            format!("failed to load relationship type '{type_id}': {error}")
        })
}

fn map_relationship_person_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<RelationshipPersonItem> {
    Ok(RelationshipPersonItem {
        person_id: row.get::<_, i64>(0)?.to_string(),
        name: row.get(1)?,
        relationship_type_id: row.get(2)?,
        relationship_type_label: row.get(3)?,
        is_archived: row.get::<_, i64>(4)? != 0,
        task_count: row.get(5)?,
    })
}

fn map_relationship_type_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RelationshipTypeItem> {
    Ok(RelationshipTypeItem {
        type_id: row.get(0)?,
        label: row.get(1)?,
        is_archived: row.get::<_, i64>(2)? != 0,
        people_count: row.get(3)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    use std::path::Path;

    fn run_people_test<T>(scope: &str, callback: impl FnOnce(&Path) -> T) -> T {
        let database_path = crate::test_support::unique_temp_database_path(scope);
        crate::storage::init_database_at_path(&database_path).expect("expected temp sqlite init");
        let result = callback(&database_path);
        crate::test_support::cleanup_database_artifacts(&database_path);
        result
    }

    fn with_service_database<T>(database_path: &Path, callback: impl FnOnce() -> T) -> T {
        crate::storage::with_test_database_path(database_path, callback)
    }

    fn add_person(
        database_path: &Path,
        name: &str,
        relationship_type_id: &str,
    ) -> RelationshipPersonItem {
        with_service_database(database_path, || {
            add_relationship_person(AddRelationshipPersonInput {
                name: name.to_string(),
                relationship_type_id: relationship_type_id.to_string(),
            })
        })
        .expect("expected relationship person add to succeed")
    }

    fn add_type(database_path: &Path, label: &str) -> RelationshipTypeItem {
        with_service_database(database_path, || {
            add_relationship_type(AddRelationshipTypeInput {
                label: label.to_string(),
            })
        })
        .expect("expected relationship type add to succeed")
    }

    #[test]
    fn adds_and_lists_relationship_person_with_zero_task_count() {
        run_people_test("people-add-list", |database_path| {
            let created = add_person(database_path, "  Мама  ", "family");

            assert!(!created.person_id.is_empty());
            assert_eq!(created.name, "Мама");
            assert_eq!(created.relationship_type_id, "family");
            assert_eq!(created.relationship_type_label, "Семья");
            assert!(!created.is_archived);
            assert_eq!(created.task_count, 0);

            let list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            assert_eq!(list.len(), 1);
            assert_eq!(list[0], created);
        });
    }

    #[test]
    fn allows_two_people_with_the_same_name() {
        run_people_test("people-duplicate-name", |database_path| {
            let first = add_person(database_path, "Участник А", "friend");
            let second = add_person(database_path, "Участник А", "friend");

            assert_ne!(first.person_id, second.person_id);

            let list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            assert_eq!(list.len(), 2);
            assert_eq!(list[0].person_id, first.person_id);
            assert_eq!(list[1].person_id, second.person_id);
        });
    }

    #[test]
    fn rejects_adding_person_with_archived_or_missing_relationship_type() {
        run_people_test("people-add-archived-type", |database_path| {
            with_service_database(database_path, || {
                set_relationship_type_archived(SetRelationshipTypeArchivedInput {
                    type_id: "best-friend".to_string(),
                    archived: true,
                })
            })
            .expect("expected relationship type archive");

            let archived_error = with_service_database(database_path, || {
                add_relationship_person(AddRelationshipPersonInput {
                    name: "Участник Г".to_string(),
                    relationship_type_id: "best-friend".to_string(),
                })
            })
            .expect_err("expected archived relationship type to be rejected");
            assert!(archived_error.contains("archived"));

            let missing_error = with_service_database(database_path, || {
                add_relationship_person(AddRelationshipPersonInput {
                    name: "Участник Г".to_string(),
                    relationship_type_id: "missing-type".to_string(),
                })
            })
            .expect_err("expected missing relationship type to be rejected");
            assert!(missing_error.contains("does not exist"));
        });
    }

    #[test]
    fn update_person_keeps_archived_current_type_but_rejects_switching_to_archived() {
        run_people_test("people-update-archived-type", |database_path| {
            with_service_database(database_path, || {
                add_relationship_type(AddRelationshipTypeInput {
                    label: "Коллега".to_string(),
                })
            })
            .expect("expected second type");

            let person = with_service_database(database_path, || {
                add_relationship_person(AddRelationshipPersonInput {
                    name: "Участник Е".to_string(),
                    relationship_type_id: "friend".to_string(),
                })
            })
            .expect("expected person");

            with_service_database(database_path, || {
                set_relationship_type_archived(SetRelationshipTypeArchivedInput {
                    type_id: "friend".to_string(),
                    archived: true,
                })
            })
            .expect("expected friend type archived");

            // Renaming while keeping the current archived type must work.
            let renamed = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: person.person_id.clone(),
                    name: "Участник Е (в архиве)".to_string(),
                    relationship_type_id: "friend".to_string(),
                })
            })
            .expect("expected rename with unchanged archived type to succeed");
            assert_eq!(renamed.name, "Участник Е (в архиве)");
            assert_eq!(renamed.relationship_type_id, "friend");

            // Switching to a different archived type must be rejected.
            with_service_database(database_path, || {
                set_relationship_type_archived(SetRelationshipTypeArchivedInput {
                    type_id: "family".to_string(),
                    archived: true,
                })
            })
            .expect("expected family type archived");

            let switch_error = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: person.person_id.clone(),
                    name: "Участник Е".to_string(),
                    relationship_type_id: "family".to_string(),
                })
            })
            .expect_err("expected switch to a different archived type to be rejected");
            assert!(switch_error.contains("archived"));
        });
    }

    #[test]
    fn updates_person_name_and_relationship_type_and_rejects_missing_person() {
        run_people_test("people-update", |database_path| {
            let created = add_person(database_path, "Участник Б", "girlfriend");

            let updated = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: created.person_id.clone(),
                    name: "  Тест Б  ".to_string(),
                    relationship_type_id: "friend".to_string(),
                })
            })
            .expect("expected relationship person update");

            assert_eq!(updated.person_id, created.person_id);
            assert_eq!(updated.name, "Тест Б");
            assert_eq!(updated.relationship_type_id, "friend");
            assert_eq!(updated.relationship_type_label, "Друг");

            let missing_error = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: "999999".to_string(),
                    name: "Никто".to_string(),
                    relationship_type_id: "friend".to_string(),
                })
            })
            .expect_err("expected missing person update to fail");
            assert!(missing_error.contains("does not exist"));

            let parse_error = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: "not-a-number".to_string(),
                    name: "Никто".to_string(),
                    relationship_type_id: "friend".to_string(),
                })
            })
            .expect_err("expected unparseable person id to fail");
            assert!(parse_error.contains("parse"));
        });
    }

    #[test]
    fn archives_and_reopens_person() {
        run_people_test("people-archive-reopen", |database_path| {
            let created = add_person(database_path, "Мама", "family");

            let archived = with_service_database(database_path, || {
                set_relationship_person_archived(SetRelationshipPersonArchivedInput {
                    person_id: created.person_id.clone(),
                    archived: true,
                })
            })
            .expect("expected person archive");

            assert!(archived.is_archived);

            let archived_list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            assert_eq!(archived_list.len(), 1);
            assert!(archived_list[0].is_archived);

            let reopened = with_service_database(database_path, || {
                set_relationship_person_archived(SetRelationshipPersonArchivedInput {
                    person_id: created.person_id.clone(),
                    archived: false,
                })
            })
            .expect("expected person reopen");

            assert!(!reopened.is_archived);

            let reopened_list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            assert_eq!(reopened_list.len(), 1);
            assert!(!reopened_list[0].is_archived);
        });
    }

    #[test]
    fn deletes_unused_person_but_rejects_person_with_task_links() {
        run_people_test("people-delete-links", |database_path| {
            let unused = add_person(database_path, "Без задач", "family");

            with_service_database(database_path, || {
                delete_relationship_person(DeleteRelationshipPersonInput {
                    person_id: unused.person_id.clone(),
                })
            })
            .expect("expected unused person delete to succeed");

            let list_after_delete =
                with_service_database(database_path, load_relationship_people_list)
                    .expect("expected relationship people list");
            assert!(list_after_delete.is_empty());

            let linked = add_person(database_path, "С задачами", "family");

            let connection = crate::storage::open_app_database_connection_for_tests(database_path)
                .expect("expected temp sqlite connection");
            connection
                .execute(
                    "INSERT INTO tasks (category_id, time_length, date) VALUES ('10036', 15, '2026-09-01')",
                    [],
                )
                .expect("expected simulated task insert");
            let task_id = connection.last_insert_rowid();
            let person_id: i64 = linked
                .person_id
                .parse()
                .expect("expected numeric person id");
            connection
                .execute(
                    "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (?1, ?2)",
                    params![task_id, person_id],
                )
                .expect("expected simulated participant link insert");
            drop(connection);

            let delete_error = with_service_database(database_path, || {
                delete_relationship_person(DeleteRelationshipPersonInput {
                    person_id: linked.person_id.clone(),
                })
            })
            .expect_err("expected linked person delete to fail");

            assert!(delete_error.contains(&linked.name));
            assert!(delete_error.contains("archive the person instead"));

            let list_with_linked =
                with_service_database(database_path, load_relationship_people_list)
                    .expect("expected relationship people list");
            assert_eq!(list_with_linked.len(), 1);
            assert_eq!(list_with_linked[0].person_id, linked.person_id);
            assert_eq!(list_with_linked[0].task_count, 1);
        });
    }

    #[test]
    fn adds_relationship_type_with_generated_id_and_trimmed_label() {
        run_people_test("type-add", |database_path| {
            let created = add_type(database_path, "  Наставник  ");

            assert!(created.type_id.starts_with("type-"));
            assert_eq!(created.label, "Наставник");
            assert!(!created.is_archived);
            assert_eq!(created.people_count, 0);

            let duplicate_error = with_service_database(database_path, || {
                add_relationship_type(AddRelationshipTypeInput {
                    label: "Наставник".to_string(),
                })
            })
            .expect_err("expected duplicate type label to fail");
            assert_eq!(duplicate_error, "relationship type label already exists");

            let empty_error = with_service_database(database_path, || {
                add_relationship_type(AddRelationshipTypeInput {
                    label: "   ".to_string(),
                })
            })
            .expect_err("expected blank type label to fail");
            assert!(empty_error.contains("cannot be empty"));
        });
    }

    #[test]
    fn renames_relationship_type_and_rejects_duplicate_labels() {
        run_people_test("type-update", |database_path| {
            let created = add_type(database_path, "Наставник");

            let renamed = with_service_database(database_path, || {
                update_relationship_type(UpdateRelationshipTypeInput {
                    type_id: created.type_id.clone(),
                    label: "  Ментор  ".to_string(),
                })
            })
            .expect("expected relationship type rename");
            assert_eq!(renamed.label, "Ментор");

            let same_label_again = with_service_database(database_path, || {
                update_relationship_type(UpdateRelationshipTypeInput {
                    type_id: created.type_id.clone(),
                    label: "Ментор".to_string(),
                })
            })
            .expect("expected rename to own current label to succeed");
            assert_eq!(same_label_again.label, "Ментор");

            let duplicate_error = with_service_database(database_path, || {
                update_relationship_type(UpdateRelationshipTypeInput {
                    type_id: created.type_id.clone(),
                    label: "Семья".to_string(),
                })
            })
            .expect_err("expected duplicate type label to fail");
            assert_eq!(duplicate_error, "relationship type label already exists");

            let missing_error = with_service_database(database_path, || {
                update_relationship_type(UpdateRelationshipTypeInput {
                    type_id: "type-404".to_string(),
                    label: "Никто".to_string(),
                })
            })
            .expect_err("expected missing type update to fail");
            assert!(missing_error.contains("does not exist"));
        });
    }

    #[test]
    fn archives_type_with_people_and_blocks_delete_of_used_type() {
        run_people_test("type-archive-delete", |database_path| {
            let created = add_type(database_path, "Коллега");
            let person = add_person(database_path, "Участник В", &created.type_id);

            let archived = with_service_database(database_path, || {
                set_relationship_type_archived(SetRelationshipTypeArchivedInput {
                    type_id: created.type_id.clone(),
                    archived: true,
                })
            })
            .expect("expected relationship type archive");
            assert!(archived.is_archived);
            assert_eq!(archived.people_count, 1);

            let type_list = with_service_database(database_path, load_relationship_type_list)
                .expect("expected relationship type list");
            let archived_type = type_list
                .iter()
                .find(|item| item.type_id == created.type_id)
                .expect("expected archived type to stay in list");
            assert!(archived_type.is_archived);
            assert_eq!(archived_type.people_count, 1);

            let people_list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            let kept_person = people_list
                .iter()
                .find(|item| item.person_id == person.person_id)
                .expect("expected person with archived type to stay listed");
            assert_eq!(kept_person.relationship_type_id, created.type_id);

            let delete_error = with_service_database(database_path, || {
                delete_relationship_type(DeleteRelationshipTypeInput {
                    type_id: created.type_id.clone(),
                })
            })
            .expect_err("expected used type delete to fail");
            assert!(delete_error.contains(&created.label));
            assert!(delete_error.contains("archive the type instead"));

            let unused = add_type(database_path, "Временный");
            with_service_database(database_path, || {
                delete_relationship_type(DeleteRelationshipTypeInput {
                    type_id: unused.type_id.clone(),
                })
            })
            .expect("expected unused type delete to succeed");

            let type_list_after_delete =
                with_service_database(database_path, load_relationship_type_list)
                    .expect("expected relationship type list");
            assert!(type_list_after_delete
                .iter()
                .all(|item| item.type_id != unused.type_id));
            assert!(type_list_after_delete
                .iter()
                .any(|item| item.type_id == created.type_id));
        });
    }

    #[test]
    fn counts_people_per_type_and_orders_type_list() {
        run_people_test("type-people-count", |database_path| {
            add_person(database_path, "Мама", "family");
            add_person(database_path, "Папа", "family");
            add_person(database_path, "Участник Д", "friend");

            let type_list = with_service_database(database_path, load_relationship_type_list)
                .expect("expected relationship type list");

            let family = type_list
                .iter()
                .find(|item| item.type_id == "family")
                .expect("expected seeded family type");
            assert_eq!(family.people_count, 2);

            let friend = type_list
                .iter()
                .find(|item| item.type_id == "friend")
                .expect("expected seeded friend type");
            assert_eq!(friend.people_count, 1);

            let girlfriend = type_list
                .iter()
                .find(|item| item.type_id == "girlfriend")
                .expect("expected seeded girlfriend type");
            assert_eq!(girlfriend.people_count, 0);

            let mut sorted = type_list.clone();
            sorted.sort_by(|a, b| a.label.cmp(&b.label).then(a.type_id.cmp(&b.type_id)));
            assert_eq!(type_list, sorted);
        });
    }

    #[test]
    fn rejects_blank_person_names_and_blank_type_ids() {
        run_people_test("people-blank-inputs", |database_path| {
            let blank_add = with_service_database(database_path, || {
                add_relationship_person(AddRelationshipPersonInput {
                    name: "   ".to_string(),
                    relationship_type_id: "family".to_string(),
                })
            })
            .expect_err("expected blank person name to fail");
            assert!(blank_add.contains("cannot be empty"));

            let created = add_person(database_path, "Мама", "family");

            let blank_name_update = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: created.person_id.clone(),
                    name: "  ".to_string(),
                    relationship_type_id: "family".to_string(),
                })
            })
            .expect_err("expected blank person name on update to fail");
            assert!(blank_name_update.contains("cannot be empty"));

            let blank_type_update = with_service_database(database_path, || {
                update_relationship_person(UpdateRelationshipPersonInput {
                    person_id: created.person_id,
                    name: "Мама".to_string(),
                    relationship_type_id: "  ".to_string(),
                })
            })
            .expect_err("expected blank relationship type id on update to fail");
            assert!(blank_type_update.contains("cannot be empty"));

            let list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            assert_eq!(
                list.len(),
                1,
                "failed updates must leave the person row untouched"
            );
            assert_eq!(list[0].name, "Мама");
        });
    }

    #[test]
    fn rejects_missing_or_unparseable_person_ids_on_archive_and_delete() {
        run_people_test("people-id-parsing", |database_path| {
            let archive_parse_error = with_service_database(database_path, || {
                set_relationship_person_archived(SetRelationshipPersonArchivedInput {
                    person_id: "abc".to_string(),
                    archived: true,
                })
            })
            .expect_err("expected unparseable person id to fail");
            assert!(archive_parse_error.contains("parse"));

            let archive_missing = with_service_database(database_path, || {
                set_relationship_person_archived(SetRelationshipPersonArchivedInput {
                    person_id: "424242".to_string(),
                    archived: true,
                })
            })
            .expect_err("expected missing person archive to fail");
            assert!(archive_missing.contains("does not exist"));

            let delete_missing = with_service_database(database_path, || {
                delete_relationship_person(DeleteRelationshipPersonInput {
                    person_id: "424242".to_string(),
                })
            })
            .expect_err("expected missing person delete to fail");
            assert!(delete_missing.contains("does not exist"));

            let blank_id = with_service_database(database_path, || {
                delete_relationship_person(DeleteRelationshipPersonInput {
                    person_id: "   ".to_string(),
                })
            })
            .expect_err("expected blank person id to fail");
            assert!(blank_id.contains("cannot be empty"));

            let list = with_service_database(database_path, load_relationship_people_list)
                .expect("expected relationship people list");
            assert!(list.is_empty(), "failed commands must not create rows");
        });
    }

    #[test]
    fn type_label_uniqueness_is_case_sensitive() {
        run_people_test("type-label-case", |database_path| {
            add_type(database_path, "Наставник");

            let lower_case = with_service_database(database_path, || {
                add_relationship_type(AddRelationshipTypeInput {
                    label: "наставник".to_string(),
                })
            })
            .expect("expected a case-different label to be accepted");
            assert_eq!(lower_case.label, "наставник");

            let exact_duplicate = with_service_database(database_path, || {
                add_relationship_type(AddRelationshipTypeInput {
                    label: "Наставник".to_string(),
                })
            })
            .expect_err("expected the exact duplicate label to fail");
            assert_eq!(exact_duplicate, "relationship type label already exists");
        });
    }

    #[test]
    fn serializes_relationship_person_item_using_camel_case_keys() {
        let serialized = serde_json::to_value(RelationshipPersonItem {
            person_id: "7".to_string(),
            name: "Мама".to_string(),
            relationship_type_id: "family".to_string(),
            relationship_type_label: "Семья".to_string(),
            is_archived: false,
            task_count: 3,
        })
        .expect("expected relationship person item to serialize");

        assert_eq!(
            serialized,
            serde_json::json!({
                "personId": "7",
                "name": "Мама",
                "relationshipTypeId": "family",
                "relationshipTypeLabel": "Семья",
                "isArchived": false,
                "taskCount": 3
            })
        );
    }

    #[test]
    fn serializes_relationship_type_item_using_camel_case_keys() {
        let serialized = serde_json::to_value(RelationshipTypeItem {
            type_id: "type-1700000000000".to_string(),
            label: "Наставник".to_string(),
            is_archived: true,
            people_count: 2,
        })
        .expect("expected relationship type item to serialize");

        assert_eq!(
            serialized,
            serde_json::json!({
                "typeId": "type-1700000000000",
                "label": "Наставник",
                "isArchived": true,
                "peopleCount": 2
            })
        );
    }

    #[test]
    fn deserializes_people_inputs_from_camel_case_json() {
        let add_person_input =
            serde_json::from_value::<AddRelationshipPersonInput>(serde_json::json!({
                "name": "Мама",
                "relationshipTypeId": "family"
            }))
            .expect("expected add person input to deserialize");
        assert_eq!(add_person_input.name, "Мама");
        assert_eq!(add_person_input.relationship_type_id, "family");

        let update_person_input =
            serde_json::from_value::<UpdateRelationshipPersonInput>(serde_json::json!({
                "personId": "7",
                "name": "Мама",
                "relationshipTypeId": "family"
            }))
            .expect("expected update person input to deserialize");
        assert_eq!(update_person_input.person_id, "7");

        let archive_person_input =
            serde_json::from_value::<SetRelationshipPersonArchivedInput>(serde_json::json!({
                "personId": "7",
                "archived": true
            }))
            .expect("expected archive person input to deserialize");
        assert!(archive_person_input.archived);

        let delete_person_input = serde_json::from_value::<DeleteRelationshipPersonInput>(
            serde_json::json!({ "personId": "7" }),
        )
        .expect("expected delete person input to deserialize");
        assert_eq!(delete_person_input.person_id, "7");

        let add_type_input = serde_json::from_value::<AddRelationshipTypeInput>(
            serde_json::json!({ "label": "Наставник" }),
        )
        .expect("expected add type input to deserialize");
        assert_eq!(add_type_input.label, "Наставник");

        let update_type_input = serde_json::from_value::<UpdateRelationshipTypeInput>(
            serde_json::json!({ "typeId": "type-1", "label": "Наставник" }),
        )
        .expect("expected update type input to deserialize");
        assert_eq!(update_type_input.type_id, "type-1");

        let archive_type_input = serde_json::from_value::<SetRelationshipTypeArchivedInput>(
            serde_json::json!({ "typeId": "type-1", "archived": false }),
        )
        .expect("expected archive type input to deserialize");
        assert_eq!(archive_type_input.type_id, "type-1");
        assert!(!archive_type_input.archived);

        let delete_type_input = serde_json::from_value::<DeleteRelationshipTypeInput>(
            serde_json::json!({ "typeId": "type-1" }),
        )
        .expect("expected delete type input to deserialize");
        assert_eq!(delete_type_input.type_id, "type-1");
    }
}
