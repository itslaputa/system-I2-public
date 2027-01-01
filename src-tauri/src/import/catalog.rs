use super::DevImportRuntime;
use crate::categories::TaskCategoryNode;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogInput {
    kind: String,
    query: Option<String>,
    category_id: Option<String>,
    project_type_id: Option<String>,
    #[serde(default)]
    include_archived: bool,
    limit: Option<usize>,
    cursor: Option<String>,
}

impl DevImportRuntime {
    pub fn catalog(&self, input: CatalogInput) -> Result<Value, String> {
        let limit = input.limit.unwrap_or(50);
        if !(1..=200).contains(&limit) {
            return Err("INVALID_INPUT: limit must be between 1 and 200".into());
        }
        let mut db = self.connect()?;
        let transaction = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| format!("DATABASE_BUSY: {error}"))?;
        let category_bytes =
            std::fs::read(self.category_path()).map_err(|error| error.to_string())?;
        let type_bytes = std::fs::read(self.project_path()).map_err(|error| error.to_string())?;
        let catalog_revision = catalog_revision(&transaction, &category_bytes, &type_bytes)?;
        let tree: Vec<TaskCategoryNode> =
            serde_json::from_slice(&category_bytes).map_err(|error| error.to_string())?;
        let tree = crate::categories::normalize_category_tree(&tree)?;
        let types: Vec<crate::project_categories::ProjectCategoryNode> =
            serde_json::from_slice(&type_bytes).map_err(|error| error.to_string())?;
        let types = crate::project_categories::normalize_project_category_list(&types)?;
        let mut items = Vec::new();
        match input.kind.as_str() {
            "categories" => {
                for root in &tree {
                    let kind = match root.id.as_str() {
                        "10053" => "routine",
                        "10036" => "relationship",
                        _ => "standard",
                    };
                    collect_categories(
                        root,
                        None,
                        &[],
                        false,
                        kind,
                        0,
                        input.include_archived,
                        &mut items,
                    );
                }
            }
            "projectTypes" => {
                for item in &types {
                    if input.include_archived || !item.is_archived {
                        items.push(
                            json!({"id":item.id,"label":item.label,"archived":item.is_archived}),
                        );
                    }
                }
            }
            "actions" => {
                for item in &types {
                    if input
                        .project_type_id
                        .as_ref()
                        .is_some_and(|id| id != &item.id)
                    {
                        continue;
                    }
                    for action in &item.actions {
                        if input.include_archived || (!item.is_archived && !action.is_archived) {
                            items.push(json!({"id":action.id,"label":action.label,"projectTypeId":item.id,"archived":item.is_archived || action.is_archived}));
                        }
                    }
                }
            }
            "projects" => {
                let mut query = transaction
                    .prepare("SELECT id,name,project_category_id,is_done,note FROM projects ORDER BY id")
                    .map_err(|e| e.to_string())?;
                let rows = query
                    .query_map([], |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, bool>(3)?,
                            row.get::<_, Option<String>>(4)?,
                        ))
                    })
                    .map_err(|e| e.to_string())?;
                for row in rows {
                    let (id, label, project_type, closed, note) = row.map_err(|e| e.to_string())?;
                    if input.project_type_id.as_ref().is_some_and(|id| Some(id) != project_type.as_ref()) {
                        continue;
                    }
                    if closed && !input.include_archived {
                        continue;
                    }
                    let allowed = allowed_categories(&transaction, id)?;
                    if input
                        .category_id
                        .as_ref()
                        .is_some_and(|value| !allowed.contains(value))
                    {
                        continue;
                    }
                    items.push(json!({"id":id.to_string(),"label":label,"allowedCategoryIds":allowed,"projectTypeId":project_type,"closed":closed,"note":note}));
                }
            }
            "people" => {
                let mut query = transaction.prepare("SELECT id,name,relationship_label,is_archived,is_legacy FROM relationship_people ORDER BY id").map_err(|e| e.to_string())?;
                let rows = query
                    .query_map([], |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, bool>(3)?,
                            row.get::<_, bool>(4)?,
                        ))
                    })
                    .map_err(|e| e.to_string())?;
                for row in rows {
                    let (id, name, role, archived, legacy) = row.map_err(|e| e.to_string())?;
                    if input.include_archived || (!archived && !legacy) {
                        items.push(json!({"id":id.to_string(),"name":name,"relationshipLabel":role,"archived":archived || legacy}));
                    }
                }
            }
            "interactionTypes" => {
                let mut query = transaction
                    .prepare("SELECT id,label,is_archived FROM interaction_types ORDER BY id")
                    .map_err(|e| e.to_string())?;
                let rows = query
                    .query_map([], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, bool>(2)?,
                        ))
                    })
                    .map_err(|e| e.to_string())?;
                for row in rows {
                    let (id, label, archived) = row.map_err(|e| e.to_string())?;
                    if input.include_archived || !archived {
                        items.push(json!({"id":id,"label":label,"archived":archived}));
                    }
                }
            }
            _ => return Err("INVALID_INPUT: unknown catalog kind".into()),
        }
        if let Some(query) = &input.query {
            let search = query.trim().to_lowercase();
            items.retain(|item| {
                item.get("label")
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str)
                    .is_some_and(|label| label.to_lowercase().contains(&search))
            });
        }
        let binding = json!({"runtimeId":self.runtime_id(),"kind":input.kind,"query":input.query,
            "categoryId":input.category_id,"projectTypeId":input.project_type_id,"includeArchived":input.include_archived,
            "limit":limit,"items":items});
        let revision = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&binding).map_err(|e| e.to_string())?)
        );
        let offset = if let Some(cursor) = input.cursor {
            let (hash, offset) = cursor
                .split_once(':')
                .ok_or("INVALID_INPUT: invalid cursor")?;
            if hash != revision {
                return Err("INVALID_INPUT: cursor no longer matches catalog".into());
            }
            offset
                .parse::<usize>()
                .map_err(|_| "INVALID_INPUT: invalid cursor")?
        } else {
            0
        };
        if offset > items.len() {
            return Err("INVALID_INPUT: invalid cursor".into());
        }
        let end = offset.saturating_add(limit).min(items.len());
        let next = (end < items.len()).then(|| format!("{revision}:{end}"));
        let page = items[offset..end].to_vec();
        transaction.rollback().map_err(|e| e.to_string())?;
        Ok(json!({"items":page,"nextCursor":next,"catalogRevision":catalog_revision}))
    }
}

pub(super) fn catalog_revision(
    connection: &Connection,
    category_bytes: &[u8],
    type_bytes: &[u8],
) -> Result<String, String> {
    let mut hash = Sha256::new();
    for bytes in [
        b"system-i2-catalog-v1".as_slice(),
        category_bytes,
        type_bytes,
    ] {
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    }
    for query in [
        "SELECT id,name,project_category_id,is_done,note FROM projects ORDER BY id",
        "SELECT project_id,category_id FROM project_allowed_categories ORDER BY project_id,category_id",
        "SELECT id,name,relationship_label,is_archived,is_legacy FROM relationship_people ORDER BY id",
        "SELECT id,label,is_archived FROM interaction_types ORDER BY id",
    ] {
        hash.update((query.len() as u64).to_be_bytes());
        hash.update(query.as_bytes());
        let mut statement = connection.prepare(query).map_err(|e| e.to_string())?;
        let count = statement.column_count();
        let mut rows = statement.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            for column in 0..count {
                let value = match row.get_ref(column).map_err(|e| e.to_string())? {
                    rusqlite::types::ValueRef::Null => vec![0],
                    rusqlite::types::ValueRef::Integer(n) => { let mut v = vec![1]; v.extend_from_slice(&n.to_be_bytes()); v },
                    rusqlite::types::ValueRef::Text(s) => { let mut v = vec![2]; v.extend_from_slice(s); v },
                    _ => return Err("invalid catalog value".into()),
                };
                hash.update((value.len() as u64).to_be_bytes());
                hash.update(value);
            }
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn allowed_categories(connection: &Connection, id: i64) -> Result<Vec<String>, String> {
    let mut statement = connection.prepare("SELECT category_id FROM project_allowed_categories WHERE project_id=?1 ORDER BY category_id").map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([id], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

fn collect_categories(
    node: &TaskCategoryNode,
    parent: Option<&str>,
    path: &[String],
    inherited: bool,
    kind: &str,
    depth: usize,
    include_archived: bool,
    items: &mut Vec<Value>,
) {
    let mut next_path = path.to_vec();
    next_path.push(node.label.clone());
    let archived = inherited || node.is_archived_for_new_tasks || (depth > 0 && kind != "routine");
    if include_archived || !archived {
        items.push(json!({"id":node.id,"label":node.label,"parentId":parent,"path":next_path,"archived":archived,"captureKind":kind}));
    }
    for child in node.children.iter().flatten() {
        collect_categories(
            child,
            Some(&node.id),
            &next_path,
            archived,
            kind,
            depth + 1,
            include_archived,
            items,
        );
    }
}
