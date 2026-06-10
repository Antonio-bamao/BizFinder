use crate::domain::{Business, StageError, UpsertOutcome};

pub async fn upsert_business(
    _job_id: i64,
    _business: &Business,
) -> Result<UpsertOutcome, StageError> {
    Err(StageError::NotImplemented(
        "SQLite repository will be implemented in M2".to_string(),
    ))
}
