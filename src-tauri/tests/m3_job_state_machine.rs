use bizfinder_core::db::{
    create_job_with_pool, job_status_with_pool, pause_job_for_manual_intervention_with_pool,
    transition_job_status_with_pool,
};
use bizfinder_core::domain::{JobStatus, SearchInput, StageError};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

#[tokio::test]
async fn create_job_starts_pending() {
    let pool = test_pool().await;

    let job_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create job");

    let row: (String, String, String, i64, i64) = sqlx::query_as(
        "SELECT region, keyword, status, target_count, scraped_count FROM jobs WHERE id = ?",
    )
    .bind(job_id)
    .fetch_one(&pool)
    .await
    .expect("job row");

    assert_eq!(row.0, "Barcelona");
    assert_eq!(row.1, "camisetas de futbol");
    assert_eq!(row.2, "pending");
    assert_eq!(row.3, 3);
    assert_eq!(row.4, 0);
    assert_eq!(
        job_status_with_pool(&pool, job_id).await.expect("status"),
        JobStatus::Pending
    );
}

#[tokio::test]
async fn running_job_can_pause_with_last_cursor_and_resume() {
    let pool = test_pool().await;
    let job_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create job");

    transition_job_status_with_pool(&pool, job_id, JobStatus::Running, None, None)
        .await
        .expect("start job");
    transition_job_status_with_pool(
        &pool,
        job_id,
        JobStatus::Paused,
        Some("cursor:2".to_string()),
        None,
    )
    .await
    .expect("pause job");

    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("paused row");
    assert_eq!(row.0, "paused");
    assert_eq!(row.1.as_deref(), Some("cursor:2"));

    transition_job_status_with_pool(&pool, job_id, JobStatus::Running, None, None)
        .await
        .expect("resume job");
    assert_eq!(
        job_status_with_pool(&pool, job_id).await.expect("status"),
        JobStatus::Running
    );
}

#[tokio::test]
async fn running_job_can_pause_for_manual_navigation_intervention_with_reason() {
    let pool = test_pool().await;
    let job_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create job");

    transition_job_status_with_pool(&pool, job_id, JobStatus::Running, None, None)
        .await
        .expect("start job");
    pause_job_for_manual_intervention_with_pool(
        &pool,
        job_id,
        Some("navigation:google_consent".to_string()),
        "google_consent: automatic consent handling failed".to_string(),
    )
    .await
    .expect("pause for manual intervention");

    let row: (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT status, last_cursor, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("paused row");

    assert_eq!(row.0, "paused");
    assert_eq!(row.1.as_deref(), Some("navigation:google_consent"));
    assert_eq!(
        row.2.as_deref(),
        Some("google_consent: automatic consent handling failed")
    );
}

#[tokio::test]
async fn running_job_can_finish_or_fail_with_error_context() {
    let pool = test_pool().await;
    let done_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create done job");
    let failed_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create failed job");

    transition_job_status_with_pool(&pool, done_id, JobStatus::Running, None, None)
        .await
        .expect("start done job");
    transition_job_status_with_pool(&pool, done_id, JobStatus::Done, None, None)
        .await
        .expect("finish job");

    transition_job_status_with_pool(&pool, failed_id, JobStatus::Running, None, None)
        .await
        .expect("start failed job");
    transition_job_status_with_pool(
        &pool,
        failed_id,
        JobStatus::Failed,
        Some("cursor:1".to_string()),
        Some("selector_missing".to_string()),
    )
    .await
    .expect("fail job");

    let failed_row: (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT status, last_cursor, error_summary FROM jobs WHERE id = ?")
            .bind(failed_id)
            .fetch_one(&pool)
            .await
            .expect("failed row");

    assert_eq!(
        job_status_with_pool(&pool, done_id)
            .await
            .expect("done status"),
        JobStatus::Done
    );
    assert_eq!(failed_row.0, "failed");
    assert_eq!(failed_row.1.as_deref(), Some("cursor:1"));
    assert_eq!(failed_row.2.as_deref(), Some("selector_missing"));
}

#[tokio::test]
async fn rejects_invalid_or_terminal_transitions() {
    let pool = test_pool().await;
    let job_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create job");

    let invalid = transition_job_status_with_pool(&pool, job_id, JobStatus::Done, None, None)
        .await
        .expect_err("pending cannot finish directly");
    assert!(matches!(invalid, StageError::Validation(_)));

    transition_job_status_with_pool(&pool, job_id, JobStatus::Running, None, None)
        .await
        .expect("start job");
    transition_job_status_with_pool(&pool, job_id, JobStatus::Done, None, None)
        .await
        .expect("finish job");

    let terminal = transition_job_status_with_pool(&pool, job_id, JobStatus::Running, None, None)
        .await
        .expect_err("done cannot restart");
    assert!(matches!(terminal, StageError::Validation(_)));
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

fn search_input() -> SearchInput {
    SearchInput {
        region: "Barcelona".to_string(),
        keyword: "camisetas de futbol".to_string(),
        target_count: 3,
        visible_browser: false,
    }
}
