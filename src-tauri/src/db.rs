use crate::domain::{Business, JobStatus, SearchInput, StageError, UpsertOutcome};
use crate::paths::AppPaths;
use crate::pipeline::resume::place_cursor;
use crate::quota::QuotaReservation;
use chrono::Utc;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};

pub async fn create_job_with_pool(
    pool: &SqlitePool,
    input: &SearchInput,
) -> Result<i64, StageError> {
    input.validate()?;
    let now = Utc::now().to_rfc3339();

    let result = sqlx::query(
        r#"
INSERT INTO jobs (
  region, keyword, status, target_count, scraped_count, created_at, updated_at
) VALUES (?, ?, ?, ?, 0, ?, ?)
"#,
    )
    .bind(input.region.trim())
    .bind(input.keyword.trim())
    .bind(JobStatus::Pending.as_str())
    .bind(i64::from(input.target_count))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(result.last_insert_rowid())
}

pub async fn attach_quota_reservation_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    reservation: &QuotaReservation,
) -> Result<(), StageError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
UPDATE jobs
SET quota_reservation_id = ?,
    quota_reserved_count = ?,
    updated_at = ?
WHERE id = ?
"#,
    )
    .bind(&reservation.id)
    .bind(i64::from(reservation.reserved_count))
    .bind(now)
    .bind(job_id)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(())
}

pub async fn quota_reservation_for_job_with_pool(
    pool: &SqlitePool,
    job_id: i64,
) -> Result<QuotaReservation, StageError> {
    let row: (Option<String>, Option<i64>) =
        sqlx::query_as("SELECT quota_reservation_id, quota_reserved_count FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(pool)
            .await
            .map_err(|error| StageError::Storage(error.to_string()))?;

    let id = row
        .0
        .ok_or_else(|| StageError::CloudQuota("job has no cloud quota reservation".to_string()))?;
    let reserved_count = row.1.unwrap_or_default();
    if reserved_count <= 0 || reserved_count > i64::from(u16::MAX) {
        return Err(StageError::CloudQuota(format!(
            "invalid quota reserved count for job {job_id}: {reserved_count}"
        )));
    }

    Ok(QuotaReservation {
        id,
        reserved_count: reserved_count as u16,
        remaining_balance: None,
    })
}

pub async fn job_search_input_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    visible_browser: bool,
) -> Result<SearchInput, StageError> {
    let row: (String, String, i64) =
        sqlx::query_as("SELECT region, keyword, target_count FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(pool)
            .await
            .map_err(|error| StageError::Storage(error.to_string()))?;

    if row.2 <= 0 || row.2 > i64::from(u16::MAX) {
        return Err(StageError::Storage(format!(
            "invalid target_count for job {job_id}: {}",
            row.2
        )));
    }

    Ok(SearchInput {
        region: row.0,
        keyword: row.1,
        target_count: row.2 as u16,
        visible_browser,
    })
}

pub async fn job_status_with_pool(pool: &SqlitePool, job_id: i64) -> Result<JobStatus, StageError> {
    let status: (String,) = sqlx::query_as("SELECT status FROM jobs WHERE id = ?")
        .bind(job_id)
        .fetch_one(pool)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))?;

    JobStatus::try_from(status.0.as_str())
}

pub async fn job_last_cursor_with_pool(
    pool: &SqlitePool,
    job_id: i64,
) -> Result<Option<String>, StageError> {
    let cursor: (Option<String>,) = sqlx::query_as("SELECT last_cursor FROM jobs WHERE id = ?")
        .bind(job_id)
        .fetch_one(pool)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(cursor.0)
}

pub async fn transition_job_status_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    next_status: JobStatus,
    last_cursor: Option<String>,
    error_summary: Option<String>,
) -> Result<JobStatus, StageError> {
    let current: (String, Option<String>) =
        sqlx::query_as("SELECT status, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(pool)
            .await
            .map_err(|error| StageError::Storage(error.to_string()))?;
    let current_status = JobStatus::try_from(current.0.as_str())?;

    if !current_status.can_transition_to(next_status) {
        return Err(StageError::Validation(format!(
            "invalid job status transition: {} -> {}",
            current_status.as_str(),
            next_status.as_str()
        )));
    }

    let next_cursor = last_cursor.or(current.1);
    let next_error = if matches!(next_status, JobStatus::Paused | JobStatus::Failed) {
        error_summary
    } else {
        None
    };
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        r#"
UPDATE jobs
SET status = ?,
    last_cursor = ?,
    error_summary = ?,
    updated_at = ?
WHERE id = ?
"#,
    )
    .bind(next_status.as_str())
    .bind(next_cursor)
    .bind(next_error)
    .bind(now)
    .bind(job_id)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(next_status)
}

pub async fn pause_job_for_manual_intervention_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    last_cursor: Option<String>,
    reason: String,
) -> Result<JobStatus, StageError> {
    transition_job_status_with_pool(pool, job_id, JobStatus::Paused, last_cursor, Some(reason))
        .await
}

pub async fn pause_job_for_captcha_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    last_completed_place_index: Option<usize>,
) -> Result<JobStatus, StageError> {
    transition_job_status_with_pool(
        pool,
        job_id,
        JobStatus::Paused,
        last_completed_place_index.map(place_cursor),
        Some("captcha_detected: user verification required".to_string()),
    )
    .await
}

pub async fn resume_job_with_pool(pool: &SqlitePool, job_id: i64) -> Result<JobStatus, StageError> {
    transition_job_status_with_pool(pool, job_id, JobStatus::Running, None, None).await
}

pub async fn upsert_business(
    job_id: i64,
    business: &Business,
) -> Result<UpsertOutcome, StageError> {
    let paths = AppPaths::default_local();
    std::fs::create_dir_all(&paths.data_dir)
        .map_err(|error| StageError::Storage(error.to_string()))?;

    let connect_options = SqliteConnectOptions::new()
        .filename(&paths.sqlite_path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(connect_options)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))?;

    sqlx::query(include_str!("../migrations/0001_local_schema.sql"))
        .execute(&pool)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))?;
    ensure_local_schema_upgrades_with_pool(&pool).await?;

    upsert_business_with_pool(&pool, job_id, business).await
}

pub async fn ensure_local_schema_upgrades_with_pool(pool: &SqlitePool) -> Result<(), StageError> {
    ignore_duplicate_column(
        sqlx::query("ALTER TABLE jobs ADD COLUMN quota_reservation_id TEXT")
            .execute(pool)
            .await,
    )?;
    ignore_duplicate_column(
        sqlx::query("ALTER TABLE jobs ADD COLUMN quota_reserved_count INTEGER DEFAULT 0")
            .execute(pool)
            .await,
    )?;
    Ok(())
}

fn ignore_duplicate_column(
    result: Result<sqlx::sqlite::SqliteQueryResult, sqlx::Error>,
) -> Result<(), StageError> {
    match result {
        Ok(_) => Ok(()),
        Err(error) if error.to_string().contains("duplicate column name") => Ok(()),
        Err(error) => Err(StageError::Storage(error.to_string())),
    }
}

pub async fn upsert_business_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    business: &Business,
) -> Result<UpsertOutcome, StageError> {
    let existing_id =
        find_existing_business_id(pool, &business.name, business.address.as_deref()).await?;

    if existing_id.is_some() {
        return Ok(UpsertOutcome::Duplicate);
    }

    insert_business(pool, job_id, business).await?;
    Ok(UpsertOutcome::Inserted)
}

async fn find_existing_business_id(
    pool: &SqlitePool,
    name: &str,
    address: Option<&str>,
) -> Result<Option<i64>, StageError> {
    let row: Option<(i64,)> = match address {
        Some(address) => {
            sqlx::query_as("SELECT id FROM businesses WHERE name = ? AND address = ? LIMIT 1")
                .bind(name)
                .bind(address)
                .fetch_optional(pool)
                .await
        }
        None => {
            sqlx::query_as("SELECT id FROM businesses WHERE name = ? AND address IS NULL LIMIT 1")
                .bind(name)
                .fetch_optional(pool)
                .await
        }
    }
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(row.map(|(id,)| id))
}

async fn insert_business(
    pool: &SqlitePool,
    job_id: i64,
    business: &Business,
) -> Result<(), StageError> {
    let phone = business
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|phone| !phone.is_empty());

    sqlx::query(
        r#"
INSERT INTO businesses (
  job_id, name, phone, phone_raw, address, lat, lng, website, social, source_url, scraped_at
) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, datetime('now'))
"#,
    )
    .bind(job_id)
    .bind(&business.name)
    .bind(phone)
    .bind(&business.phone_raw)
    .bind(&business.address)
    .bind(business.lat)
    .bind(business.lng)
    .bind(&business.website)
    .bind(&business.social)
    .bind(&business.source_url)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(())
}
