use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportBatch {
    pub api_version: u8,
    pub batch_id: String,
    pub entries: Vec<ImportEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportEntry {
    pub client_row_id: String,
    pub task_date: String,
    pub duration_minutes: i64,
    pub category_id: String,
    pub project_id: Option<String>,
    pub action_id: Option<String>,
    pub note: Option<String>,
    pub relationship: Option<ImportRelationship>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_ids: Option<Vec<String>>,
    pub source_refs: Vec<SourceRef>,
    pub duplicate_resolution: Option<DuplicateResolution>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportRelationship {
    pub interaction_type_id: String,
    pub person_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceRef {
    pub provider: String,
    pub scope: String,
    pub event_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "camelCase", deny_unknown_fields)]
pub enum DuplicateResolution {
    CreateSeparate,
    LinkExisting {
        #[serde(rename = "taskId")]
        task_id: String,
    },
}

impl ImportBatch {
    /// Normalization produces a stable representation for retry fingerprints.
    pub fn normalize(mut self) -> Result<Self, String> {
        if self.api_version != 1 {
            return Err("apiVersion must be 1".into());
        }
        let uuid = self.batch_id.as_bytes();
        if uuid.len() != 36
            || !uuid.iter().enumerate().all(|(index, byte)| {
                if [8, 13, 18, 23].contains(&index) {
                    *byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            })
        {
            return Err("batchId must be a UUID".into());
        }
        self.batch_id.make_ascii_lowercase();
        if self.entries.is_empty() || self.entries.len() > 100 {
            return Err("entries must contain between 1 and 100 records".into());
        }
        let mut row_ids = HashSet::new();
        let mut all_sources = HashSet::new();
        for entry in &mut self.entries {
            normalize_id(&mut entry.client_row_id, "clientRowId")?;
            if !row_ids.insert(entry.client_row_id.clone()) {
                return Err("clientRowId must be unique".into());
            }
            entry.task_date = crate::storage::normalize_iso_date(&entry.task_date, "taskDate")?;
            if !(1..=1440).contains(&entry.duration_minutes) {
                return Err("durationMinutes must be between 1 and 1440".into());
            }
            normalize_id(&mut entry.category_id, "categoryId")?;
            if let Some(id) = &mut entry.project_id {
                normalize_id(id, "projectId")?;
            }
            if let Some(id) = &mut entry.action_id {
                normalize_id(id, "actionId")?;
            }
            if let Some(note) = entry.note.take() {
                if note.chars().count() > 4000 {
                    return Err("note exceeds 4000 characters".into());
                }
                entry.note = crate::storage::normalize_optional_text(Some(note));
            }
            if let Some(goal_ids) = &mut entry.goal_ids {
                if goal_ids.len() > 20 {
                    return Err("goalIds must contain at most 20 entries".into());
                }
                for id in goal_ids.iter_mut() {
                    normalize_id(id, "goalIds")?;
                }
                goal_ids.sort();
                if goal_ids.windows(2).any(|pair| pair[0] == pair[1]) {
                    return Err("goalIds must be unique".into());
                }
            }
            if let Some(relationship) = &mut entry.relationship {
                normalize_id(&mut relationship.interaction_type_id, "interactionTypeId")?;
                if relationship.person_ids.is_empty() || relationship.person_ids.len() > 20 {
                    return Err("personIds must contain between 1 and 20 entries".into());
                }
                for id in &mut relationship.person_ids {
                    normalize_id(id, "personIds")?;
                }
                relationship.person_ids.sort();
                if relationship
                    .person_ids
                    .windows(2)
                    .any(|pair| pair[0] == pair[1])
                {
                    return Err("personIds must be unique".into());
                }
            }
            if entry.source_refs.is_empty() || entry.source_refs.len() > 20 {
                return Err("sourceRefs must contain between 1 and 20 entries".into());
            }
            for source in &mut entry.source_refs {
                if source.provider.is_empty()
                    || source.provider.len() > 32
                    || !source.provider.bytes().all(|byte| {
                        byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || byte == b'-'
                            || byte == b'_'
                    })
                {
                    return Err("source provider is invalid".into());
                }
                normalize_id(&mut source.scope, "scope")?;
                normalize_id(&mut source.event_id, "eventId")?;
                if !all_sources.insert(source.clone()) {
                    return Err("sourceRefs must be unique across the batch".into());
                }
            }
            entry.source_refs.sort_by(|a, b| {
                (&a.provider, &a.scope, &a.event_id).cmp(&(&b.provider, &b.scope, &b.event_id))
            });
            if let Some(DuplicateResolution::LinkExisting { task_id }) =
                &mut entry.duplicate_resolution
            {
                normalize_id(task_id, "duplicateResolution.taskId")?;
            }
        }
        Ok(self)
    }
}

fn normalize_id(id: &mut String, name: &str) -> Result<(), String> {
    *id = id.trim().to_owned();
    if id.is_empty() || id.chars().count() > 256 {
        return Err(format!("{name} must contain between 1 and 256 characters"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn batch() -> serde_json::Value {
        json!({"apiVersion":1,"batchId":"B9213B41-39BA-4CB4-9D63-64C09A7652EC",
          "entries":[{"clientRowId":" row ","taskDate":"2026-03-12","durationMinutes":45,
          "categoryId":"logic","note":"  done  ","sourceRefs":[
            {"provider":"weeek","scope":"work","eventId":"2"},
            {"provider":"notes","scope":"daily","eventId":"1"}]}]})
    }

    #[test]
    fn normalizes_retry_representation_and_rejects_unknown_fields() {
        let parsed: ImportBatch = serde_json::from_value(batch()).unwrap();
        let normalized = parsed.normalize().unwrap();
        assert_eq!(normalized.batch_id, "b9213b41-39ba-4cb4-9d63-64c09a7652ec");
        assert_eq!(normalized.entries[0].client_row_id, "row");
        assert_eq!(normalized.entries[0].note.as_deref(), Some("done"));
        assert_eq!(normalized.entries[0].source_refs[0].provider, "notes");
        let mut invalid = batch();
        invalid["entries"][0]["extra"] = json!(true);
        assert!(serde_json::from_value::<ImportBatch>(invalid).is_err());
    }

    #[test]
    fn parser_limits_packet_size() {
        let oversized = vec![b' '; 1024 * 1024 + 1];
        assert!(super::super::parse_batch(&oversized)
            .unwrap_err()
            .contains("1 MiB"));
        let parsed = super::super::parse_batch(&serde_json::to_vec(&batch()).unwrap()).unwrap();
        assert_eq!(parsed.entries[0].source_refs[0].provider, "notes");
    }

    #[test]
    fn rejects_reused_sources_and_invalid_inputs() {
        let mut invalid = batch();
        invalid["entries"][0]["sourceRefs"][1] = invalid["entries"][0]["sourceRefs"][0].clone();
        assert!(serde_json::from_value::<ImportBatch>(invalid)
            .unwrap()
            .normalize()
            .is_err());
        let mut invalid = batch();
        invalid["entries"][0]["durationMinutes"] = json!(1441);
        assert!(serde_json::from_value::<ImportBatch>(invalid)
            .unwrap()
            .normalize()
            .is_err());
        let mut invalid = batch();
        invalid["entries"][0]["taskDate"] = json!("2026-02-30");
        assert!(serde_json::from_value::<ImportBatch>(invalid)
            .unwrap()
            .normalize()
            .is_err());
    }
}
