use bizfinder_core::commands::{
    get_job_progress_with_pool, list_recent_stage_events_from_file, pause_collection_job_with_pool,
    resume_collection_job_with_pool, start_collection_job_with_pool,
};
use bizfinder_core::domain::SearchInput;
use bizfinder_core::logging::{append_stage_event, StageEvent, StageOutcome};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

#[tokio::test]
async fn start_collection_job_creates_running_job() {
    let pool = test_pool().await;

    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");

    assert_eq!(job.status, "running");
    assert_eq!(job.last_cursor, None);

    let row: (String, String, String, i64) =
        sqlx::query_as("SELECT region, keyword, status, target_count FROM jobs WHERE id = ?")
            .bind(job.job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "Barcelona");
    assert_eq!(row.1, "camisetas de futbol");
    assert_eq!(row.2, "running");
    assert_eq!(row.3, 25);
}

#[tokio::test]
async fn pause_collection_job_records_last_cursor() {
    let pool = test_pool().await;
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");

    let paused = pause_collection_job_with_pool(&pool, job.job_id, Some(7))
        .await
        .expect("pause job");

    assert_eq!(paused.status, "paused");
    assert_eq!(paused.last_cursor.as_deref(), Some("place_index:7"));
}

#[tokio::test]
async fn resume_collection_job_keeps_last_cursor_for_resume() {
    let pool = test_pool().await;
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");
    pause_collection_job_with_pool(&pool, job.job_id, Some(2))
        .await
        .expect("pause job");

    let resumed = resume_collection_job_with_pool(&pool, job.job_id)
        .await
        .expect("resume job");

    assert_eq!(resumed.status, "running");
    assert_eq!(resumed.last_cursor.as_deref(), Some("place_index:2"));
}

#[tokio::test]
async fn job_progress_reports_counts_status_cursor_and_error() {
    let pool = test_pool().await;
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");

    sqlx::query(
        "UPDATE jobs SET scraped_count = 4, last_cursor = ?, error_summary = ? WHERE id = ?",
    )
    .bind("place_index:3")
    .bind("selector_missing: business_name")
    .bind(job.job_id)
    .execute(&pool)
    .await
    .expect("update progress");

    let progress = get_job_progress_with_pool(&pool, job.job_id)
        .await
        .expect("progress");

    assert_eq!(progress.job_id, job.job_id);
    assert_eq!(progress.status, "running");
    assert_eq!(progress.scraped_count, 4);
    assert_eq!(progress.target_count, 25);
    assert_eq!(progress.last_cursor.as_deref(), Some("place_index:3"));
    assert_eq!(
        progress.error_summary.as_deref(),
        Some("selector_missing: business_name")
    );
}

#[test]
fn recent_stage_events_are_filtered_by_job_and_newest_first() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    append_stage_event(
        &log_file,
        &event(7, "load_page", None, StageOutcome::Started, None),
    )
    .expect("append first event");
    append_stage_event(
        &log_file,
        &event(8, "load_page", None, StageOutcome::Error, Some("timeout")),
    )
    .expect("append other job");
    append_stage_event(
        &log_file,
        &event(7, "scroll_results", Some(1), StageOutcome::Success, None),
    )
    .expect("append second event");

    let events = list_recent_stage_events_from_file(&log_file, 7, 10).expect("recent events");

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].stage, "scroll_results");
    assert_eq!(events[0].place_index, Some(1));
    assert_eq!(events[1].stage, "load_page");
}

async fn test_pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite pool");

    sqlx::query(include_str!("../migrations/0001_local_schema.sql"))
        .execute(&pool)
        .await
        .expect("run schema");

    pool
}

fn event(
    job_id: i64,
    stage: &str,
    place_index: Option<usize>,
    outcome: StageOutcome,
    error: Option<&str>,
) -> StageEvent {
    StageEvent {
        job_id,
        stage: stage.to_string(),
        place_index,
        outcome,
        error: error.map(str::to_string),
    }
}

fn search_input() -> SearchInput {
    SearchInput {
        region: "Barcelona".to_string(),
        keyword: "camisetas de futbol".to_string(),
        target_count: 25,
        visible_browser: true,
    }
}
