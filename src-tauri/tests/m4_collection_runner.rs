use std::future::Future;

use bizfinder_core::db::create_job_with_pool;
use bizfinder_core::domain::{Business, PlaceRef, SearchInput, StageError};
use bizfinder_core::pipeline::runner::{run_collection_job_with_pipeline, CollectionPipeline};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

#[tokio::test]
async fn collection_runner_advances_progress_logs_and_finishes_job() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = create_job_with_pool(&pool, &input)
        .await
        .expect("create job");
    sqlx::query("UPDATE jobs SET status = 'running' WHERE id = ?")
        .bind(job_id)
        .execute(&pool)
        .await
        .expect("start job");
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::success();

    run_collection_job_with_pipeline(&pool, &log_file, job_id, &input, &pipeline)
        .await
        .expect("run job");

    let row: (String, i64, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT status, scraped_count, last_cursor, error_summary FROM jobs WHERE id = ?",
    )
    .bind(job_id)
    .fetch_one(&pool)
    .await
    .expect("job row");
    assert_eq!(row.0, "done");
    assert_eq!(row.1, 2);
    assert_eq!(row.2.as_deref(), Some("place_index:1"));
    assert_eq!(row.3, None);

    let business_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM businesses WHERE job_id = ?")
        .bind(job_id)
        .fetch_one(&pool)
        .await
        .expect("business count");
    assert_eq!(business_count.0, 2);

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"build_search_url""#));
    assert!(log_content.contains(r#""stage":"scroll_results""#));
    assert!(log_content.contains(r#""stage":"save_business""#));
    assert!(log_content.contains(r#""outcome":"success""#));
}

#[tokio::test]
async fn collection_runner_fails_job_and_logs_stage_error() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = create_job_with_pool(&pool, &input)
        .await
        .expect("create job");
    sqlx::query("UPDATE jobs SET status = 'running' WHERE id = ?")
        .bind(job_id)
        .execute(&pool)
        .await
        .expect("start job");
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::scroll_failure();

    let error = run_collection_job_with_pipeline(&pool, &log_file, job_id, &input, &pipeline)
        .await
        .expect_err("runner fails");

    assert!(matches!(error, StageError::SelectorMissing(_)));
    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "failed");
    assert_eq!(
        row.1.as_deref(),
        Some("selector_missing: selector missing: results feed")
    );

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"scroll_results""#));
    assert!(log_content.contains(r#""outcome":"error""#));
    assert!(log_content.contains("selector missing: results feed"));
}

#[derive(Debug)]
struct FakePipeline {
    fail_scroll: bool,
}

impl FakePipeline {
    fn success() -> Self {
        Self { fail_scroll: false }
    }

    fn scroll_failure() -> Self {
        Self { fail_scroll: true }
    }
}

impl CollectionPipeline for FakePipeline {
    fn build_search_url(
        &self,
        _input: &SearchInput,
    ) -> impl Future<Output = Result<String, StageError>> + Send {
        async { Ok("https://www.google.com/maps/search/test".to_string()) }
    }

    fn load_page(
        &self,
        _url: &str,
        _visible: bool,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }

    fn scroll_results(
        &self,
        _target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send {
        let fail_scroll = self.fail_scroll;
        async move {
            if fail_scroll {
                Err(StageError::SelectorMissing("results feed".to_string()))
            } else {
                Ok(vec![place(0), place(1)])
            }
        }
    }

    fn open_detail(
        &self,
        _place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }

    fn extract_detail(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send {
        let place = place.clone();
        async move {
            let mut business = Business::from_scraped(
                format!("Business {}", place.index),
                place.detail_url.clone(),
            )?;
            business.address = Some(format!("Address {}", place.index));
            Ok(business)
        }
    }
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
        target_count: 2,
        visible_browser: false,
    }
}

fn place(index: usize) -> PlaceRef {
    PlaceRef {
        index,
        title: format!("Place {index}"),
        detail_url: format!("https://www.google.com/maps/place/{index}"),
    }
}
