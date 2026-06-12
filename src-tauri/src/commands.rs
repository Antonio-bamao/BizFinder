use crate::db::{
    create_job_with_pool, job_last_cursor_with_pool, resume_job_with_pool,
    transition_job_status_with_pool,
};
use crate::domain::{JobStatus, SearchInput, StageError};
use crate::environment::{run_startup_checks_with_probe, StartupReport, StdSystemProbe};
use crate::paths::AppPaths;
use crate::pipeline::resume::place_cursor;
use serde::{Deserialize, Serialize};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobControlState {
    pub job_id: i64,
    pub status: String,
    pub last_cursor: Option<String>,
}

#[tauri::command]
pub fn validate_search_input(input: SearchInput) -> Result<SearchInput, StageError> {
    input.validate()?;
    Ok(input)
}

#[tauri::command]
pub fn run_startup_checks() -> StartupReport {
    let paths = AppPaths::default_local();
    run_startup_checks_with_probe(&paths, &StdSystemProbe)
}

#[tauri::command]
pub async fn start_collection_job(input: SearchInput) -> Result<JobControlState, StageError> {
    let pool = open_local_pool().await?;
    start_collection_job_with_pool(&pool, input).await
}

pub async fn start_collection_job_with_pool(
    pool: &SqlitePool,
    input: SearchInput,
) -> Result<JobControlState, StageError> {
    let job_id = create_job_with_pool(pool, &input).await?;
    transition_job_status_with_pool(pool, job_id, JobStatus::Running, None, None).await?;
    job_control_state(pool, job_id, JobStatus::Running).await
}

#[tauri::command]
pub async fn pause_collection_job(
    job_id: i64,
    last_completed_place_index: Option<usize>,
) -> Result<JobControlState, StageError> {
    let pool = open_local_pool().await?;
    pause_collection_job_with_pool(&pool, job_id, last_completed_place_index).await
}

pub async fn pause_collection_job_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    last_completed_place_index: Option<usize>,
) -> Result<JobControlState, StageError> {
    let cursor = last_completed_place_index.map(place_cursor);
    transition_job_status_with_pool(
        pool,
        job_id,
        JobStatus::Paused,
        cursor,
        Some("user_paused".to_string()),
    )
    .await?;
    job_control_state(pool, job_id, JobStatus::Paused).await
}

#[tauri::command]
pub async fn resume_collection_job(job_id: i64) -> Result<JobControlState, StageError> {
    let pool = open_local_pool().await?;
    resume_collection_job_with_pool(&pool, job_id).await
}

pub async fn resume_collection_job_with_pool(
    pool: &SqlitePool,
    job_id: i64,
) -> Result<JobControlState, StageError> {
    resume_job_with_pool(pool, job_id).await?;
    job_control_state(pool, job_id, JobStatus::Running).await
}

async fn job_control_state(
    pool: &SqlitePool,
    job_id: i64,
    status: JobStatus,
) -> Result<JobControlState, StageError> {
    Ok(JobControlState {
        job_id,
        status: status.as_str().to_string(),
        last_cursor: job_last_cursor_with_pool(pool, job_id).await?,
    })
}

async fn open_local_pool() -> Result<SqlitePool, StageError> {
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

    Ok(pool)
}
