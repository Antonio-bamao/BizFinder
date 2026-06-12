use std::future::Future;
use std::path::{Path, PathBuf};

use chrono::Utc;
use sqlx::SqlitePool;

use crate::db::{transition_job_status_with_pool, upsert_business_with_pool};
use crate::domain::{Business, JobStatus, PlaceRef, SearchInput, StageError};
use crate::logging::{append_stage_event, StageEvent, StageOutcome};
use crate::paths::AppPaths;
use crate::pipeline::resume::place_cursor;
use crate::pipeline::{
    build_search_url, extract_detail, load_page, load_page_visible, open_detail, scroll_results,
};

pub trait CollectionPipeline {
    fn build_search_url(
        &self,
        input: &SearchInput,
    ) -> impl Future<Output = Result<String, StageError>> + Send;

    fn load_page(
        &self,
        url: &str,
        visible: bool,
    ) -> impl Future<Output = Result<(), StageError>> + Send;

    fn scroll_results(
        &self,
        target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send;

    fn open_detail(&self, place: &PlaceRef) -> impl Future<Output = Result<(), StageError>> + Send;

    fn extract_detail(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultCollectionPipeline;

impl CollectionPipeline for DefaultCollectionPipeline {
    fn build_search_url(
        &self,
        input: &SearchInput,
    ) -> impl Future<Output = Result<String, StageError>> + Send {
        let region = input.region.clone();
        let keyword = input.keyword.clone();
        async move { build_search_url(&region, &keyword).await }
    }

    fn load_page(
        &self,
        url: &str,
        visible: bool,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let url = url.to_string();
        async move {
            if visible {
                load_page_visible(&url).await
            } else {
                load_page(&url).await
            }
        }
    }

    fn scroll_results(
        &self,
        target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send {
        async move { scroll_results(target_count).await }
    }

    fn open_detail(&self, place: &PlaceRef) -> impl Future<Output = Result<(), StageError>> + Send {
        let place = place.clone();
        async move { open_detail(&place).await }
    }

    fn extract_detail(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send {
        let place = place.clone();
        async move { extract_detail(&place).await }
    }
}

pub async fn run_collection_job(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
) -> Result<(), StageError> {
    run_collection_job_with_pipeline(pool, log_file, job_id, input, &DefaultCollectionPipeline)
        .await
}

pub async fn run_collection_job_with_pipeline(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl CollectionPipeline,
) -> Result<(), StageError> {
    let result = run_collection_job_inner(pool, log_file, job_id, input, pipeline).await;
    if let Err(error) = &result {
        fail_collection_job(pool, job_id, error).await?;
    }

    result
}

async fn run_collection_job_inner(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl CollectionPipeline,
) -> Result<(), StageError> {
    let url = run_job_stage(log_file, job_id, "build_search_url", None, || {
        pipeline.build_search_url(input)
    })
    .await?;

    run_job_stage(log_file, job_id, "load_page", None, || {
        pipeline.load_page(&url, input.visible_browser)
    })
    .await?;

    let places = run_job_stage(log_file, job_id, "scroll_results", None, || {
        pipeline.scroll_results(usize::from(input.target_count))
    })
    .await?;

    for place in places {
        run_job_stage(log_file, job_id, "open_detail", Some(place.index), || {
            pipeline.open_detail(&place)
        })
        .await?;

        let business = run_job_stage(
            log_file,
            job_id,
            "extract_detail",
            Some(place.index),
            || pipeline.extract_detail(&place),
        )
        .await?;

        run_job_stage(
            log_file,
            job_id,
            "save_business",
            Some(place.index),
            || async {
                upsert_business_with_pool(pool, job_id, &business)
                    .await
                    .map(|_| ())
            },
        )
        .await?;
        record_place_progress(pool, job_id, place.index).await?;
    }

    transition_job_status_with_pool(pool, job_id, JobStatus::Done, None, None).await?;
    Ok(())
}

pub fn pipeline_stage_log_file(paths: &AppPaths) -> PathBuf {
    paths.logs_dir.join("pipeline.jsonl")
}

async fn run_job_stage<T, Fut>(
    log_file: &Path,
    job_id: i64,
    stage: &str,
    place_index: Option<usize>,
    action: impl FnOnce() -> Fut,
) -> Result<T, StageError>
where
    Fut: Future<Output = Result<T, StageError>> + Send,
{
    append_event(
        log_file,
        job_id,
        stage,
        place_index,
        StageOutcome::Started,
        None,
    )?;

    match action().await {
        Ok(value) => {
            append_event(
                log_file,
                job_id,
                stage,
                place_index,
                StageOutcome::Success,
                None,
            )?;
            Ok(value)
        }
        Err(error) => {
            append_event(
                log_file,
                job_id,
                stage,
                place_index,
                StageOutcome::Error,
                Some(error.to_string()),
            )?;
            Err(error)
        }
    }
}

async fn record_place_progress(
    pool: &SqlitePool,
    job_id: i64,
    place_index: usize,
) -> Result<(), StageError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
UPDATE jobs
SET scraped_count = COALESCE(scraped_count, 0) + 1,
    last_cursor = ?,
    updated_at = ?
WHERE id = ?
"#,
    )
    .bind(place_cursor(place_index))
    .bind(now)
    .bind(job_id)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(())
}

pub async fn fail_collection_job(
    pool: &SqlitePool,
    job_id: i64,
    error: &StageError,
) -> Result<(), StageError> {
    transition_job_status_with_pool(
        pool,
        job_id,
        JobStatus::Failed,
        None,
        Some(format!("{}: {}", error.kind(), error)),
    )
    .await?;
    Ok(())
}

fn append_event(
    log_file: &Path,
    job_id: i64,
    stage: &str,
    place_index: Option<usize>,
    outcome: StageOutcome,
    error: Option<String>,
) -> Result<(), StageError> {
    append_stage_event(
        log_file,
        &StageEvent {
            job_id,
            stage: stage.to_string(),
            place_index,
            outcome,
            error,
        },
    )
    .map_err(|error| StageError::Storage(error.to_string()))
}
