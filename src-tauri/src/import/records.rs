use super::DevImportRuntime;
use crate::analytics::TimeBreakdownInput;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordQuery {
    from_date: String,
    to_date: String,
    category_id: Option<String>,
    project_id: Option<String>,
    project_type_id: Option<String>,
    action_id: Option<String>,
    query: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

impl DevImportRuntime {
    pub fn records(&self, input: RecordQuery) -> Result<Value, String> {
        let limit = input.limit.unwrap_or(50);
        if !(1..=200).contains(&limit) {
            return Err("INVALID_INPUT: limit must be between 1 and 200".into());
        }
        super::runtime::validate_read_range(&input.from_date, &input.to_date)?;
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
        let category_path = self
            .category_path()
            .to_str()
            .ok_or("invalid category path")?;
        let project_path = self.project_path().to_str().ok_or("invalid project path")?;
        let tree = crate::categories::load_task_category_tree_from_path(category_path)?;
        let types = crate::project_categories::read_project_category_list_from_path(project_path)?;
        let filter = TimeBreakdownInput {
            from_date: input.from_date.clone(),
            to_date: input.to_date.clone(),
            group_by: None,
            category_id: input.category_id.clone(),
            project_id: input.project_id.clone(),
            project_type_id: input.project_type_id.clone(),
            action_id: input.action_id.clone(),
        };
        let result = crate::analytics::build_time_breakdown(&transaction, &tree, &types, &filter)?;
        let mut records = Vec::with_capacity(result.records.len());
        for record in result.records {
            if input.query.as_ref().is_some_and(|query| {
                !record
                    .note
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query.trim().to_lowercase())
            }) {
                continue;
            }
            let task_id = record
                .task_id
                .parse::<i64>()
                .map_err(|error| error.to_string())?;
            let mut value = serde_json::to_value(record).map_err(|error| error.to_string())?;
            let (created, closing): (Option<String>, bool) = transaction
                .query_row(
                    "SELECT c.created_at, t.is_project_closing_task FROM tasks t LEFT JOIN task_created_times c ON c.task_id=t.id WHERE t.id=?1",
                    [task_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|e| e.to_string())?;
            value["isProjectClosingTask"] = json!(closing);
            value["createdAt"] = json!(created);
            value["relationship"] = relationship(&transaction, task_id)?;
            value["goalIds"] = json!(crate::goals::load_task_goal_ids(&transaction, task_id)?);
            value["sourceRefs"] = sources(&transaction, task_id)?;
            records.push(value);
        }
        let binding = json!({
            "runtimeId":self.runtime_id(), "fromDate":input.from_date,"toDate":input.to_date,
            "categoryId":input.category_id,"projectId":input.project_id,
            "projectTypeId":input.project_type_id,"actionId":input.action_id,"query":input.query,
            "limit":limit,"records":records
        });
        let revision = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&binding).map_err(|e| e.to_string())?)
        );
        let offset = if let Some(cursor) = input.cursor {
            let (hash, offset) = cursor
                .split_once(':')
                .ok_or("INVALID_INPUT: invalid cursor")?;
            if hash != revision {
                return Err("INVALID_INPUT: cursor no longer matches records".into());
            }
            offset
                .parse::<usize>()
                .map_err(|_| "INVALID_INPUT: invalid cursor")?
        } else {
            0
        };
        if offset > records.len() {
            return Err("INVALID_INPUT: invalid cursor".into());
        }
        let end = offset.saturating_add(limit).min(records.len());
        let items = records[offset..end].to_vec();
        let next = (end < records.len()).then(|| format!("{revision}:{end}"));
        transaction.rollback().map_err(|error| error.to_string())?;
        Ok(json!({"items":items,"nextCursor":next}))
    }
}

fn relationship(connection: &Connection, task_id: i64) -> Result<Value, String> {
    let interaction: Option<String> = connection
        .query_row(
            "SELECT interaction_type_id FROM tasks WHERE id=?1",
            [task_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .flatten();
    let mut statement = connection.prepare(
        "SELECT person_id FROM task_relationship_participants WHERE task_id=?1 ORDER BY person_id"
    ).map_err(|error| error.to_string())?;
    let people = statement
        .query_map([task_id], |row| {
            row.get::<_, i64>(0).map(|id| id.to_string())
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    match (interaction, people.is_empty()) {
        (None, true) => Ok(Value::Null),
        (Some(interaction), false) => {
            Ok(json!({"interactionTypeId":interaction,"personIds":people}))
        }
        _ => Err(format!(
            "RUNTIME_UNAVAILABLE: incomplete relationship record {task_id}"
        )),
    }
}

fn sources(connection: &Connection, task_id: i64) -> Result<Value, String> {
    let mut statement = connection.prepare(
        "SELECT provider,scope,event_id FROM import_source_refs WHERE task_id=?1 ORDER BY provider,scope,event_id"
    ).map_err(|error| error.to_string())?;
    let refs = statement.query_map([task_id], |row| Ok(json!({
        "provider":row.get::<_,String>(0)?,"scope":row.get::<_,String>(1)?,"eventId":row.get::<_,String>(2)?
    }))).map_err(|error| error.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|error| error.to_string())?;
    Ok(json!(refs))
}
