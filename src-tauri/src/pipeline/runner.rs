use std::future::Future;
use std::path::{Path, PathBuf};

use chrono::Utc;
use sqlx::SqlitePool;

use crate::db::{transition_job_status_with_pool, upsert_business_with_pool};
use crate::domain::{Business, JobStatus, PlaceRef, SearchInput, StageError, UpsertOutcome};
use crate::environment::{run_startup_checks_with_probe, StartupCheckStatus, StdSystemProbe};
use crate::logging::{append_stage_event, StageEvent, StageOutcome};
use crate::paths::AppPaths;
use crate::pipeline::browser::{
    BrowserDiagnosticsConfig, BrowserLaunchOptions, ChromiumoxideMapsSession,
};
use crate::pipeline::detail::{
    extract_detail_with_driver, open_detail_with_driver, ChromiumoxideDetailPanelDriver,
    OpenDetailOptions,
};
use crate::pipeline::results::{
    scroll_results_with_driver, ChromiumoxideResultListDriver, ScrollResultsOptions,
};
use crate::pipeline::resume::place_cursor;
use crate::pipeline::{
    build_search_url, extract_detail, load_page, load_page_visible, open_detail, scroll_results,
};
use crate::quota::{QuotaClient, QuotaDecision, QuotaReservation};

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

pub trait PersistentCollectionPipeline {
    type Session: Send;

    fn build_search_url(
        &self,
        input: &SearchInput,
    ) -> impl Future<Output = Result<String, StageError>> + Send;

    fn open_session(
        &self,
        url: &str,
        visible: bool,
    ) -> impl Future<Output = Result<Self::Session, StageError>> + Send;

    fn scroll_results(
        &self,
        session: &Self::Session,
        target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send;

    fn open_detail(
        &self,
        session: &Self::Session,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send;

    fn extract_detail(
        &self,
        session: &Self::Session,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send;

    fn close_session(
        &self,
        session: Self::Session,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultCollectionPipeline;

#[derive(Debug, Clone)]
pub struct DefaultPersistentCollectionPipeline {
    options: BrowserLaunchOptions,
}

impl DefaultPersistentCollectionPipeline {
    pub fn new(options: BrowserLaunchOptions) -> Self {
        Self { options }
    }
}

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

impl PersistentCollectionPipeline for DefaultPersistentCollectionPipeline {
    type Session = ChromiumoxideMapsSession;

    fn build_search_url(
        &self,
        input: &SearchInput,
    ) -> impl Future<Output = Result<String, StageError>> + Send {
        let region = input.region.clone();
        let keyword = input.keyword.clone();
        async move { build_search_url(&region, &keyword).await }
    }

    fn open_session(
        &self,
        url: &str,
        visible: bool,
    ) -> impl Future<Output = Result<Self::Session, StageError>> + Send {
        let mut options = self.options.clone();
        options.visible = visible;
        let url = url.to_string();
        async move { ChromiumoxideMapsSession::open(options, &url).await }
    }

    fn scroll_results(
        &self,
        session: &Self::Session,
        target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send {
        let driver = ChromiumoxideResultListDriver::new(session.page());
        async move {
            scroll_results_with_driver(
                &driver,
                ScrollResultsOptions {
                    target_count,
                    max_stable_rounds: 3,
                    max_scroll_rounds: 50,
                },
            )
            .await
        }
    }

    fn open_detail(
        &self,
        session: &Self::Session,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let driver = ChromiumoxideDetailPanelDriver::new(session.page());
        let place = place.clone();
        async move {
            open_detail_with_driver(
                &driver,
                &place,
                OpenDetailOptions {
                    detail_timeout: std::time::Duration::from_secs(15),
                },
            )
            .await
        }
    }

    fn extract_detail(
        &self,
        session: &Self::Session,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send {
        let driver = ChromiumoxideDetailPanelDriver::new(session.page());
        let place = place.clone();
        async move { extract_detail_with_driver(&driver, &place).await }
    }

    fn close_session(
        &self,
        session: Self::Session,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async move { session.close().await }
    }
}

pub async fn run_collection_job(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
) -> Result<(), StageError> {
    let options = browser_options_for_runner(log_file, job_id, input)?;
    let pipeline = DefaultPersistentCollectionPipeline::new(options);
    run_collection_job_with_persistent_pipeline(pool, log_file, job_id, input, &pipeline).await
}

pub async fn run_collection_job_with_quota_reservation(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
) -> Result<(), StageError> {
    let options = browser_options_for_runner(log_file, job_id, input)?;
    let pipeline = DefaultPersistentCollectionPipeline::new(options);
    run_collection_job_with_persistent_pipeline_and_quota_reservation(
        pool,
        log_file,
        job_id,
        input,
        &pipeline,
        quota,
        reservation,
    )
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

pub async fn run_collection_job_with_pipeline_and_quota(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl CollectionPipeline,
    quota: &impl QuotaClient,
) -> Result<(), StageError> {
    let result = run_collection_job_with_pipeline_and_quota_inner(
        pool, log_file, job_id, input, pipeline, quota,
    )
    .await;
    if let Err(error) = &result {
        fail_collection_job(pool, job_id, error).await?;
    }

    result
}

async fn run_collection_job_with_pipeline_and_quota_inner(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl CollectionPipeline,
    quota: &impl QuotaClient,
) -> Result<(), StageError> {
    let reservation = run_job_stage(log_file, job_id, "quota_reserve", None, || {
        quota.reserve(input.target_count)
    })
    .await?;

    run_collection_job_inner_with_quota(
        pool,
        log_file,
        job_id,
        input,
        pipeline,
        quota,
        &reservation,
    )
    .await
}

pub async fn run_collection_job_with_persistent_pipeline(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl PersistentCollectionPipeline,
) -> Result<(), StageError> {
    let result = run_collection_job_persistent_inner(pool, log_file, job_id, input, pipeline).await;
    if let Err(error) = &result {
        fail_collection_job(pool, job_id, error).await?;
    }

    result
}

pub async fn run_collection_job_with_persistent_pipeline_and_quota_reservation(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl PersistentCollectionPipeline,
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
) -> Result<(), StageError> {
    let result = run_collection_job_persistent_inner_with_quota(
        pool,
        log_file,
        job_id,
        input,
        pipeline,
        quota,
        reservation,
    )
    .await;
    if let Err(error) = &result {
        fail_collection_job(pool, job_id, error).await?;
    }

    result
}

async fn run_collection_job_persistent_inner(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl PersistentCollectionPipeline,
) -> Result<(), StageError> {
    let url = run_job_stage(log_file, job_id, "build_search_url", None, || {
        pipeline.build_search_url(input)
    })
    .await?;

    let session = run_job_stage(log_file, job_id, "load_page", None, || {
        pipeline.open_session(&url, input.visible_browser)
    })
    .await?;

    let run_result =
        run_collection_with_open_session(pool, log_file, job_id, input, pipeline, &session).await;
    let close_result = pipeline.close_session(session).await;

    match (run_result, close_result) {
        (Ok(()), Ok(())) => {
            transition_job_status_with_pool(pool, job_id, JobStatus::Done, None, None).await?;
            Ok(())
        }
        (Err(error), _) => Err(error),
        (Ok(()), Err(error)) => Err(error),
    }
}

async fn run_collection_with_open_session<P>(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &P,
    session: &P::Session,
) -> Result<(), StageError>
where
    P: PersistentCollectionPipeline,
{
    let places = run_job_stage(log_file, job_id, "scroll_results", None, || {
        pipeline.scroll_results(session, usize::from(input.target_count))
    })
    .await?;

    for place in places {
        run_job_stage(log_file, job_id, "open_detail", Some(place.index), || {
            pipeline.open_detail(session, &place)
        })
        .await?;

        let business = run_job_stage(
            log_file,
            job_id,
            "extract_detail",
            Some(place.index),
            || pipeline.extract_detail(session, &place),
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

    Ok(())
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

async fn run_collection_job_inner_with_quota(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl CollectionPipeline,
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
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
        run_place_with_quota(
            pool,
            log_file,
            job_id,
            &place,
            quota,
            reservation,
            || async {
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
                    || async { upsert_business_with_pool(pool, job_id, &business).await },
                )
                .await
                .map(|outcome| (business, outcome))
            },
        )
        .await?;
    }

    transition_job_status_with_pool(pool, job_id, JobStatus::Done, None, None).await?;
    Ok(())
}

async fn run_collection_job_persistent_inner_with_quota(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &impl PersistentCollectionPipeline,
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
) -> Result<(), StageError> {
    let url = run_job_stage(log_file, job_id, "build_search_url", None, || {
        pipeline.build_search_url(input)
    })
    .await?;

    let session = run_job_stage(log_file, job_id, "load_page", None, || {
        pipeline.open_session(&url, input.visible_browser)
    })
    .await?;

    let run_result = run_collection_with_open_session_and_quota(
        pool,
        log_file,
        job_id,
        input,
        pipeline,
        &session,
        quota,
        reservation,
    )
    .await;
    let close_result = pipeline.close_session(session).await;

    match (run_result, close_result) {
        (Ok(()), Ok(())) => {
            transition_job_status_with_pool(pool, job_id, JobStatus::Done, None, None).await?;
            Ok(())
        }
        (Err(error), _) => Err(error),
        (Ok(()), Err(error)) => Err(error),
    }
}

async fn run_collection_with_open_session_and_quota<P>(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
    pipeline: &P,
    session: &P::Session,
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
) -> Result<(), StageError>
where
    P: PersistentCollectionPipeline,
{
    let places = run_job_stage(log_file, job_id, "scroll_results", None, || {
        pipeline.scroll_results(session, usize::from(input.target_count))
    })
    .await?;

    for place in places {
        run_place_with_quota(
            pool,
            log_file,
            job_id,
            &place,
            quota,
            reservation,
            || async {
                run_job_stage(log_file, job_id, "open_detail", Some(place.index), || {
                    pipeline.open_detail(session, &place)
                })
                .await?;

                let business = run_job_stage(
                    log_file,
                    job_id,
                    "extract_detail",
                    Some(place.index),
                    || pipeline.extract_detail(session, &place),
                )
                .await?;

                run_job_stage(
                    log_file,
                    job_id,
                    "save_business",
                    Some(place.index),
                    || async { upsert_business_with_pool(pool, job_id, &business).await },
                )
                .await
                .map(|outcome| (business, outcome))
            },
        )
        .await?;
    }

    Ok(())
}

async fn run_place_with_quota<Fut>(
    pool: &SqlitePool,
    log_file: &Path,
    job_id: i64,
    place: &PlaceRef,
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
    action: impl FnOnce() -> Fut,
) -> Result<(), StageError>
where
    Fut: Future<Output = Result<(Business, UpsertOutcome), StageError>>,
{
    let place_result = action().await;

    match place_result {
        Ok((business, outcome)) => {
            let has_phone = business
                .phone
                .as_deref()
                .map(str::trim)
                .is_some_and(|phone| !phone.is_empty());
            let (stage, decision, confirm) =
                if matches!(outcome, UpsertOutcome::Inserted) && has_phone {
                    ("quota_confirm", QuotaDecision::ConfirmedPhone, true)
                } else {
                    ("quota_release", QuotaDecision::DuplicateOrEmptyPhone, false)
                };

            if confirm {
                run_job_stage(log_file, job_id, stage, Some(place.index), || {
                    quota.confirm(&reservation.id, place.index, decision)
                })
                .await?;
            } else {
                run_job_stage(log_file, job_id, stage, Some(place.index), || {
                    quota.release(&reservation.id, place.index, decision)
                })
                .await?;
            }
            record_place_progress(pool, job_id, place.index).await
        }
        Err(error) => {
            run_job_stage(log_file, job_id, "quota_release", Some(place.index), || {
                quota.release(&reservation.id, place.index, QuotaDecision::StageFailed)
            })
            .await?;
            Err(error)
        }
    }
}

pub fn pipeline_stage_log_file(paths: &AppPaths) -> PathBuf {
    paths.logs_dir.join("pipeline.jsonl")
}

fn browser_options_for_runner(
    log_file: &Path,
    job_id: i64,
    input: &SearchInput,
) -> Result<BrowserLaunchOptions, StageError> {
    let paths = AppPaths::default_local();
    let startup = run_startup_checks_with_probe(&paths, &StdSystemProbe);
    let chrome_executable = startup
        .chrome_path
        .clone()
        .ok_or_else(|| StageError::Navigation("Chrome executable was not found".to_string()))?;

    if startup.status_for("path_length") == Some(StartupCheckStatus::Fail) {
        return Err(StageError::Navigation(
            "managed app path is too long for a stable browser profile".to_string(),
        ));
    }

    if startup.status_for("disk_space") == Some(StartupCheckStatus::Fail) {
        return Err(StageError::Navigation(
            "not enough free disk space to start browser".to_string(),
        ));
    }

    Ok(BrowserLaunchOptions {
        chrome_executable,
        profile_dir: paths.browser_profile_dir,
        visible: input.visible_browser,
        navigation_timeout_secs: 30,
        diagnostics: Some(BrowserDiagnosticsConfig {
            log_file: log_file.to_path_buf(),
            job_id,
            stage: "browser_session".to_string(),
            place_index: None,
        }),
        stealth: None,
    })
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
