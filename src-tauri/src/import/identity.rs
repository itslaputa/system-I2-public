use super::{ImportBatch, ImportEntry};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, PartialEq, Eq)]
pub enum SourceLookup {
    New,
    Imported { task_id: i64 },
    Removed { task_id: i64 },
    Changed { task_id: i64 },
    Conflict,
}

/// Fingerprints the entire normalized request, including notes and duplicate decisions.
pub fn batch_fingerprint(batch: &ImportBatch) -> Result<String, String> {
    fingerprint("system-i2-batch-v1", batch)
}

/// Source facts exclude presentation text, batch-specific IDs and source keys.
pub fn facts_fingerprint(entry: &ImportEntry) -> Result<String, String> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Facts<'a> {
        task_date: &'a str,
        duration_minutes: i64,
        category_id: &'a str,
        project_id: &'a Option<String>,
        action_id: &'a Option<String>,
        relationship: &'a Option<super::ImportRelationship>,
    }
    fingerprint(
        "system-i2-source-facts-v1",
        &Facts {
            task_date: &entry.task_date,
            duration_minutes: entry.duration_minutes,
            category_id: &entry.category_id,
            project_id: &entry.project_id,
            action_id: &entry.action_id,
            relationship: &entry.relationship,
        },
    )
}

fn fingerprint<T: Serialize>(domain: &str, value: &T) -> Result<String, String> {
    let payload = serde_json::to_vec(value)
        .map_err(|error| format!("failed to serialize import fingerprint: {error}"))?;
    let mut digest = Sha256::new();
    digest.update(domain.as_bytes());
    digest.update([0]);
    digest.update(payload);
    Ok(format!("{:x}", digest.finalize()))
}

/// Resolves all known source keys without inspecting mutable task fields.
pub fn lookup_sources(
    connection: &Connection,
    entry: &ImportEntry,
) -> Result<SourceLookup, String> {
    let expected_facts = facts_fingerprint(entry)?;
    let mut original_id = None;
    let mut removed = false;
    let mut changed = false;
    for source in &entry.source_refs {
        let stored: Option<(Option<i64>, i64, String)> = connection
            .query_row(
                "SELECT task_id, original_task_id, facts_fingerprint FROM import_source_refs
             WHERE provider=?1 AND scope=?2 AND event_id=?3",
                (&source.provider, &source.scope, &source.event_id),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("failed to find source: {error}"))?;
        if let Some((task_id, stored_id, stored_facts)) = stored {
            if original_id.is_some_and(|id| id != stored_id) {
                return Ok(SourceLookup::Conflict);
            }
            original_id = Some(stored_id);
            removed |= task_id.is_none();
            changed |= stored_facts != expected_facts;
        }
    }
    match original_id {
        None => Ok(SourceLookup::New),
        Some(task_id) if removed => Ok(SourceLookup::Removed { task_id }),
        Some(task_id) if changed => Ok(SourceLookup::Changed { task_id }),
        Some(task_id) => Ok(SourceLookup::Imported { task_id }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn batch() -> ImportBatch {
        let data = json!({"apiVersion":1,"batchId":"b9213b41-39ba-4cb4-9d63-64c09a7652ec",
            "entries":[{"clientRowId":"a","taskDate":"2026-03-12","durationMinutes":45,
            "categoryId":"logic","note":"original","sourceRefs":[
                {"provider":"notes","scope":"daily","eventId":"a"},
                {"provider":"weeek","scope":"work","eventId":"1"}]}]});
        super::super::parse_batch(&serde_json::to_vec(&data).unwrap()).unwrap()
    }

    #[test]
    fn fingerprints_track_original_facts_and_batch_content_separately() {
        let first = batch();
        let mut second = first.clone();
        second.entries[0].note = Some("edited description".into());
        assert_eq!(
            facts_fingerprint(&first.entries[0]).unwrap(),
            facts_fingerprint(&second.entries[0]).unwrap()
        );
        assert_ne!(
            batch_fingerprint(&first).unwrap(),
            batch_fingerprint(&second).unwrap()
        );
        second.entries[0].duration_minutes = 46;
        assert_ne!(
            facts_fingerprint(&first.entries[0]).unwrap(),
            facts_fingerprint(&second.entries[0]).unwrap()
        );
    }

    #[test]
    fn source_lookup_detects_repeat_changed_removed_and_conflict() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE import_source_refs (
            provider TEXT, scope TEXT, event_id TEXT, task_id INTEGER,
            original_task_id INTEGER, facts_fingerprint TEXT
        );",
        )
        .unwrap();
        let mut entry = batch().entries.remove(0);
        let facts = facts_fingerprint(&entry).unwrap();
        assert_eq!(lookup_sources(&db, &entry).unwrap(), SourceLookup::New);
        db.execute(
            "INSERT INTO import_source_refs VALUES ('notes', 'daily', 'a', 7, 7, ?1)",
            [&facts],
        )
        .unwrap();
        assert_eq!(
            lookup_sources(&db, &entry).unwrap(),
            SourceLookup::Imported { task_id: 7 }
        );
        entry.duration_minutes = 46;
        assert_eq!(
            lookup_sources(&db, &entry).unwrap(),
            SourceLookup::Changed { task_id: 7 }
        );
        entry.duration_minutes = 45;
        db.execute("UPDATE import_source_refs SET task_id=NULL", [])
            .unwrap();
        assert_eq!(
            lookup_sources(&db, &entry).unwrap(),
            SourceLookup::Removed { task_id: 7 }
        );
        db.execute(
            "INSERT INTO import_source_refs VALUES ('weeek', 'work', '1', 8, 8, ?1)",
            [&facts],
        )
        .unwrap();
        assert_eq!(lookup_sources(&db, &entry).unwrap(), SourceLookup::Conflict);
    }
}
