mod assessment;
mod catalog;
mod commit;
mod identity;
mod manage;
mod plan;
mod planning_api;
mod planning_package;
mod records;
mod runtime;
mod types;

pub use assessment::{assess_batch, AssessedDay, AssessedRow, Assessment};
pub use catalog::CatalogInput;
pub use commit::{commit_batch, import_status, ImportReceipt, ImportReceiptRow};
pub use identity::{batch_fingerprint, facts_fingerprint, lookup_sources, SourceLookup};
pub use manage::manage;
pub use plan::{prepare_plan, PreparedPlan};
pub use planning_api::{planning_read, planning_write};
pub use planning_package::{apply_package, preview_package};
pub use records::RecordQuery;
pub use runtime::DevImportRuntime;
pub use types::{DuplicateResolution, ImportBatch, ImportEntry, ImportRelationship, SourceRef};

/// Parse a complete import packet before querying or modifying the runtime.
pub fn parse_batch(bytes: &[u8]) -> Result<ImportBatch, String> {
    if bytes.len() > 1024 * 1024 {
        return Err("batch exceeds 1 MiB".into());
    }
    let batch: ImportBatch =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid batch JSON: {error}"))?;
    batch.normalize()
}
