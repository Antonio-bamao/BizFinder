use bizfinder_core::commands::{
    pause_collection_job_with_pool, resume_collection_job_with_pool, start_collection_job_with_pool,
};
use bizfinder_core::domain::SearchInput;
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
        target_count: 25,
        visible_browser: true,
    }
}
