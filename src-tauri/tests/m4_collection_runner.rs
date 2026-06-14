use std::future::Future;
use std::sync::{Arc, Mutex};

use bizfinder_core::db::create_job_with_pool;
use bizfinder_core::domain::{Business, PlaceRef, SearchInput, StageError};
use bizfinder_core::pipeline::runner::{
    run_collection_job_with_persistent_pipeline, run_collection_job_with_pipeline,
    run_collection_job_with_pipeline_and_quota,
    run_collection_job_with_pipeline_and_quota_reservation, CollectionPipeline,
    PersistentCollectionPipeline,
};
use bizfinder_core::quota::{QuotaClient, QuotaDecision, QuotaReservation};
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

#[tokio::test]
async fn collection_runner_skips_detail_timeout_and_saves_later_place() {
    assert_runner_skips_detail_failure_and_saves_later_place(
        FakePipeline::open_detail_failure(DetailFailure::Timeout),
        "detail panel",
    )
    .await;
}

#[tokio::test]
async fn collection_runner_skips_detail_selector_missing_and_saves_later_place() {
    assert_runner_skips_detail_failure_and_saves_later_place(
        FakePipeline::open_detail_failure(DetailFailure::SelectorMissing),
        "detail phone",
    )
    .await;
}

#[tokio::test]
async fn collection_runner_skips_detail_parse_and_saves_later_place() {
    assert_runner_skips_detail_failure_and_saves_later_place(
        FakePipeline::open_detail_failure(DetailFailure::Parse),
        "invalid detail json",
    )
    .await;
}

#[tokio::test]
async fn collection_runner_skips_missing_result_navigation_and_saves_later_place() {
    assert_runner_skips_detail_failure_and_saves_later_place(
        FakePipeline::open_detail_failure(DetailFailure::MissingResultNavigation),
        "result item at index 0 was not found",
    )
    .await;
}

async fn assert_runner_skips_detail_failure_and_saves_later_place(
    pipeline: FakePipeline,
    expected_error: &str,
) {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");

    run_collection_job_with_pipeline(&pool, &log_file, job_id, &input, &pipeline)
        .await
        .expect("runner skips failed place and completes");

    let row: (String, i64, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT status, scraped_count, last_cursor, error_summary FROM jobs WHERE id = ?",
    )
    .bind(job_id)
    .fetch_one(&pool)
    .await
    .expect("job row");
    assert_eq!(row.0, "done");
    assert_eq!(row.1, 1);
    assert_eq!(row.2.as_deref(), Some("place_index:1"));
    assert_eq!(row.3, None);

    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM businesses WHERE job_id = ? ORDER BY id")
            .bind(job_id)
            .fetch_all(&pool)
            .await
            .expect("business rows");
    assert_eq!(rows, vec![("Business 1".to_string(),)]);

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"open_detail""#));
    assert!(log_content.contains(r#""outcome":"error""#));
    assert!(log_content.contains(expected_error));
    assert!(log_content.contains(r#""stage":"save_business""#));
    assert!(log_content.contains(r#""place_index":1"#));
}

#[tokio::test]
async fn collection_runner_keeps_browser_navigation_failure_fatal() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::browser_navigation_failure();

    let error = run_collection_job_with_pipeline(&pool, &log_file, job_id, &input, &pipeline)
        .await
        .expect_err("browser navigation failure must fail the job");

    assert_eq!(error.kind(), "navigation");
    assert!(error.to_string().contains("cdp disconnected"));

    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "failed");
    assert!(row
        .1
        .as_deref()
        .is_some_and(|summary| summary.contains("cdp disconnected")));

    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM businesses WHERE job_id = ? ORDER BY id")
            .bind(job_id)
            .fetch_all(&pool)
            .await
            .expect("business rows");
    assert!(rows.is_empty());
}

#[tokio::test]
async fn collection_runner_persists_network_failure_and_releases_quota() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::network_failure();
    let quota = RecordingQuotaClient::default();

    let error = run_collection_job_with_pipeline_and_quota(
        &pool, &log_file, job_id, &input, &pipeline, &quota,
    )
    .await
    .expect_err("network failure must fail the job");

    assert_eq!(error.kind(), "navigation");
    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "failed");
    assert!(row
        .1
        .as_deref()
        .is_some_and(|summary| summary.contains("navigation:")));
    assert!(row
        .1
        .as_deref()
        .is_some_and(|summary| summary.contains("ERR_INTERNET_DISCONNECTED")));
    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "release:reservation-1:0:stage_failed",
            "release:reservation-1:1:stage_failed",
        ]
    );

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"load_page""#));
    assert!(log_content.contains(r#""outcome":"error""#));
    assert!(log_content.contains("ERR_INTERNET_DISCONNECTED"));
}

#[tokio::test]
async fn collection_runner_persists_proxy_failure_and_releases_quota() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::proxy_failure();
    let quota = RecordingQuotaClient::default();

    let error = run_collection_job_with_pipeline_and_quota(
        &pool, &log_file, job_id, &input, &pipeline, &quota,
    )
    .await
    .expect_err("proxy failure must fail the job");

    assert_eq!(error.kind(), "navigation");
    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "failed");
    assert!(row
        .1
        .as_deref()
        .is_some_and(|summary| summary.contains("navigation:")));
    assert!(row
        .1
        .as_deref()
        .is_some_and(|summary| summary.contains("ERR_PROXY_CONNECTION_FAILED")));
    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "release:reservation-1:0:stage_failed",
            "release:reservation-1:1:stage_failed",
        ]
    );

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"load_page""#));
    assert!(log_content.contains(r#""outcome":"error""#));
    assert!(log_content.contains("ERR_PROXY_CONNECTION_FAILED"));
}

#[tokio::test]
async fn collection_runner_pauses_on_captcha_and_preserves_cursor() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    sqlx::query("UPDATE jobs SET last_cursor = 'place_index:0' WHERE id = ?")
        .bind(job_id)
        .execute(&pool)
        .await
        .expect("seed cursor");
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::captcha_failure();
    let quota = RecordingQuotaClient::default();

    let error = run_collection_job_with_pipeline_and_quota(
        &pool, &log_file, job_id, &input, &pipeline, &quota,
    )
    .await
    .expect_err("captcha must pause the job");

    assert_eq!(error.kind(), "captcha_detected");
    let row: (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT status, last_cursor, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "paused");
    assert_eq!(row.1.as_deref(), Some("place_index:0"));
    assert_eq!(
        row.2.as_deref(),
        Some("captcha_detected: user verification required")
    );
    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "release:reservation-1:0:stage_failed",
            "release:reservation-1:1:stage_failed",
        ]
    );

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"load_page""#));
    assert!(log_content.contains(r#""outcome":"error""#));
    assert!(log_content.contains("captcha detected"));
}

#[tokio::test]
async fn collection_runner_confirms_only_inserted_businesses_with_phone_and_releases_the_rest() {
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
    let duplicate = business_with_phone("Business 1", "Address 1", "+34600000001");
    sqlx::query(
        r#"
INSERT INTO businesses (
  job_id, name, phone, address, source_url, scraped_at
) VALUES (?, ?, ?, ?, ?, datetime('now'))
"#,
    )
    .bind(job_id)
    .bind(&duplicate.name)
    .bind(&duplicate.phone)
    .bind(&duplicate.address)
    .bind(&duplicate.source_url)
    .execute(&pool)
    .await
    .expect("insert duplicate");
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::mixed_phone_results();
    let quota = RecordingQuotaClient::default();

    run_collection_job_with_pipeline_and_quota(&pool, &log_file, job_id, &input, &pipeline, &quota)
        .await
        .expect("run job");

    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "confirm:reservation-1:0:confirmed_phone",
            "release:reservation-1:1:duplicate_or_empty_phone"
        ]
    );
}

#[tokio::test]
async fn collection_runner_normalizes_whitespace_phone_to_null_and_releases_quota() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::whitespace_phone_result();
    let quota = RecordingQuotaClient::default();

    run_collection_job_with_pipeline_and_quota(&pool, &log_file, job_id, &input, &pipeline, &quota)
        .await
        .expect("run job");

    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "release:reservation-1:0:duplicate_or_empty_phone",
            "release:reservation-1:1:stage_failed",
        ]
    );

    let stored_phone: (Option<String>,) =
        sqlx::query_as("SELECT phone FROM businesses WHERE job_id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("stored phone");
    assert_eq!(stored_phone.0, None);
}

#[tokio::test]
async fn collection_runner_releases_failed_place_and_continues_with_quota() {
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
    let pipeline = FakePipeline::open_detail_failure(DetailFailure::Timeout);
    let quota = RecordingQuotaClient::default();

    run_collection_job_with_pipeline_and_quota(&pool, &log_file, job_id, &input, &pipeline, &quota)
        .await
        .expect("runner skips failed place and completes");

    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "release:reservation-1:0:stage_failed",
            "release:reservation-1:1:duplicate_or_empty_phone"
        ]
    );

    let row: (String, i64, Option<String>) =
        sqlx::query_as("SELECT status, scraped_count, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "done");
    assert_eq!(row.1, 1);
    assert_eq!(row.2.as_deref(), Some("place_index:1"));

    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM businesses WHERE job_id = ? ORDER BY id")
            .bind(job_id)
            .fetch_all(&pool)
            .await
            .expect("business rows");
    assert_eq!(rows, vec![("Business 1".to_string(),)]);
}

#[tokio::test]
async fn collection_runner_releases_unprocessed_quota_when_scroll_fails() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::scroll_failure();
    let quota = RecordingQuotaClient::default();

    let error = run_collection_job_with_pipeline_and_quota(
        &pool, &log_file, job_id, &input, &pipeline, &quota,
    )
    .await
    .expect_err("runner fails");

    assert!(matches!(error, StageError::SelectorMissing(_)));
    assert_eq!(error.kind(), "selector_missing");
    assert_eq!(
        quota.events(),
        [
            "reserve:2",
            "release:reservation-1:0:stage_failed",
            "release:reservation-1:1:stage_failed"
        ]
    );

    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "failed");
    assert!(row
        .1
        .as_deref()
        .is_some_and(|summary| summary.contains("results feed")));

    let log_content = std::fs::read_to_string(log_file).expect("read log");
    assert!(log_content.contains(r#""stage":"scroll_results""#));
    assert!(log_content.contains(r#""outcome":"error""#));
    assert!(log_content.contains("results feed"));
}

#[tokio::test]
async fn collection_runner_stops_when_job_is_paused_between_places() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::mixed_phone_results();
    let quota = RecordingQuotaClient::pauses_after_confirm(pool.clone(), job_id);

    run_collection_job_with_pipeline_and_quota(&pool, &log_file, job_id, &input, &pipeline, &quota)
        .await
        .expect("paused runner exits cleanly");

    let row: (String, i64, Option<String>) =
        sqlx::query_as("SELECT status, scraped_count, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "paused");
    assert_eq!(row.1, 1);
    assert_eq!(row.2.as_deref(), Some("place_index:0"));
    assert_eq!(
        quota.events(),
        ["reserve:2", "confirm:reservation-1:0:confirmed_phone"]
    );
}

#[tokio::test]
async fn collection_runner_skips_places_before_last_cursor_on_resume() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    sqlx::query("UPDATE jobs SET last_cursor = ? WHERE id = ?")
        .bind("place_index:0")
        .bind(job_id)
        .execute(&pool)
        .await
        .expect("set cursor");
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::mixed_phone_results();
    let quota = RecordingQuotaClient::default();
    let reservation = QuotaReservation {
        id: "reservation-1".to_string(),
        reserved_count: input.target_count,
        remaining_balance: Some(98),
    };

    run_collection_job_with_pipeline_and_quota_reservation(
        &pool,
        &log_file,
        job_id,
        &input,
        &pipeline,
        &quota,
        &reservation,
    )
    .await
    .expect("resume runner");

    assert_eq!(
        quota.events(),
        ["release:reservation-1:1:duplicate_or_empty_phone"]
    );
    let business_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM businesses WHERE job_id = ?")
        .bind(job_id)
        .fetch_one(&pool)
        .await
        .expect("business count");
    assert_eq!(business_count.0, 1);
}

#[tokio::test]
async fn collection_runner_resumes_after_restart_without_reprocessing_completed_place() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let first_log_file = temp_dir.path().join("pipeline-first.jsonl");
    let pipeline = FakePipeline::mixed_phone_results();
    let first_quota = RecordingQuotaClient::pauses_after_confirm(pool.clone(), job_id);

    run_collection_job_with_pipeline_and_quota(
        &pool,
        &first_log_file,
        job_id,
        &input,
        &pipeline,
        &first_quota,
    )
    .await
    .expect("first run pauses cleanly");

    let paused: (String, i64, Option<String>) =
        sqlx::query_as("SELECT status, scraped_count, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("paused job");
    assert_eq!(paused.0, "paused");
    assert_eq!(paused.1, 1);
    assert_eq!(paused.2.as_deref(), Some("place_index:0"));

    sqlx::query("UPDATE jobs SET status = 'running' WHERE id = ?")
        .bind(job_id)
        .execute(&pool)
        .await
        .expect("simulate resume after process restart");

    let second_log_file = temp_dir.path().join("pipeline-second.jsonl");
    let second_quota = RecordingQuotaClient::default();
    let reservation = QuotaReservation {
        id: "reservation-1".to_string(),
        reserved_count: input.target_count,
        remaining_balance: Some(98),
    };

    run_collection_job_with_pipeline_and_quota_reservation(
        &pool,
        &second_log_file,
        job_id,
        &input,
        &pipeline,
        &second_quota,
        &reservation,
    )
    .await
    .expect("second run resumes from persisted cursor");

    assert_eq!(
        second_quota.events(),
        ["release:reservation-1:1:duplicate_or_empty_phone"]
    );

    let completed: (String, i64, Option<String>) =
        sqlx::query_as("SELECT status, scraped_count, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("completed job");
    assert_eq!(completed.0, "done");
    assert_eq!(completed.1, 2);
    assert_eq!(completed.2.as_deref(), Some("place_index:1"));

    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM businesses WHERE job_id = ? ORDER BY id")
            .bind(job_id)
            .fetch_all(&pool)
            .await
            .expect("business rows");
    assert_eq!(
        rows,
        vec![("Business 0".to_string(),), ("Business 1".to_string(),),]
    );
}

#[tokio::test]
async fn collection_runner_records_pending_confirm_when_confirm_fails() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::one_phone_result();
    let quota = RecordingQuotaClient::fails_confirm();

    let error = run_collection_job_with_pipeline_and_quota(
        &pool, &log_file, job_id, &input, &pipeline, &quota,
    )
    .await
    .expect_err("confirm fails");

    assert!(matches!(error, StageError::CloudQuota(_)));
    let decision: (String, String, Option<String>) = sqlx::query_as(
        "SELECT decision, status, error FROM quota_decisions WHERE job_id = ? AND place_index = 0",
    )
    .bind(job_id)
    .fetch_one(&pool)
    .await
    .expect("quota decision");
    assert_eq!(decision.0, "confirmed_phone");
    assert_eq!(decision.1, "pending");
    assert!(decision
        .2
        .as_deref()
        .unwrap_or_default()
        .contains("confirm failed"));
}

#[tokio::test]
async fn persistent_collection_runner_reuses_one_session_for_all_browser_stages() {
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
    let pipeline = FakePersistentPipeline::default();
    let calls = pipeline.calls.clone();

    run_collection_job_with_persistent_pipeline(&pool, &log_file, job_id, &input, &pipeline)
        .await
        .expect("run persistent job");

    assert_eq!(
        calls.lock().expect("calls").as_slice(),
        [
            "build_search_url",
            "open_session:false",
            "scroll_results:session-1",
            "open_detail:session-1:0",
            "extract_detail:session-1:0",
            "open_detail:session-1:1",
            "extract_detail:session-1:1",
            "close_session:session-1",
        ]
    );
}

#[derive(Debug)]
struct FakePipeline {
    load_failure: Option<InjectedFailure>,
    fail_scroll: bool,
    detail_failure: Option<(usize, DetailFailure)>,
    with_phone: bool,
    whitespace_phone: bool,
    one_place: bool,
}

#[derive(Debug, Clone, Copy)]
enum InjectedFailure {
    Network,
    Proxy,
    Captcha,
}

#[derive(Debug, Clone, Copy)]
enum DetailFailure {
    Timeout,
    SelectorMissing,
    Parse,
    MissingResultNavigation,
    BrowserNavigation,
}

impl FakePipeline {
    fn success() -> Self {
        Self {
            load_failure: None,
            fail_scroll: false,
            detail_failure: None,
            with_phone: false,
            whitespace_phone: false,
            one_place: false,
        }
    }

    fn scroll_failure() -> Self {
        Self {
            load_failure: None,
            fail_scroll: true,
            detail_failure: None,
            with_phone: false,
            whitespace_phone: false,
            one_place: false,
        }
    }

    fn mixed_phone_results() -> Self {
        Self {
            load_failure: None,
            fail_scroll: false,
            detail_failure: None,
            with_phone: true,
            whitespace_phone: false,
            one_place: false,
        }
    }

    fn open_detail_failure(failure: DetailFailure) -> Self {
        Self {
            load_failure: None,
            fail_scroll: false,
            detail_failure: Some((0, failure)),
            with_phone: true,
            whitespace_phone: false,
            one_place: false,
        }
    }

    fn browser_navigation_failure() -> Self {
        Self {
            load_failure: None,
            fail_scroll: false,
            detail_failure: Some((0, DetailFailure::BrowserNavigation)),
            with_phone: true,
            whitespace_phone: false,
            one_place: false,
        }
    }

    fn one_phone_result() -> Self {
        Self {
            load_failure: None,
            fail_scroll: false,
            detail_failure: None,
            with_phone: true,
            whitespace_phone: false,
            one_place: true,
        }
    }

    fn whitespace_phone_result() -> Self {
        Self {
            load_failure: None,
            fail_scroll: false,
            detail_failure: None,
            with_phone: false,
            whitespace_phone: true,
            one_place: true,
        }
    }

    fn network_failure() -> Self {
        Self {
            load_failure: Some(InjectedFailure::Network),
            ..Self::success()
        }
    }

    fn proxy_failure() -> Self {
        Self {
            load_failure: Some(InjectedFailure::Proxy),
            ..Self::success()
        }
    }

    fn captcha_failure() -> Self {
        Self {
            load_failure: Some(InjectedFailure::Captcha),
            ..Self::success()
        }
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
        let load_failure = self.load_failure;
        async move {
            match load_failure {
                Some(InjectedFailure::Network) => Err(StageError::Navigation(
                    "net::ERR_INTERNET_DISCONNECTED".to_string(),
                )),
                Some(InjectedFailure::Proxy) => Err(StageError::Navigation(
                    "net::ERR_PROXY_CONNECTION_FAILED".to_string(),
                )),
                Some(InjectedFailure::Captcha) => Err(StageError::CaptchaDetected),
                None => Ok(()),
            }
        }
    }

    fn scroll_results(
        &self,
        _target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send {
        let fail_scroll = self.fail_scroll;
        let one_place = self.one_place;
        async move {
            if fail_scroll {
                Err(StageError::SelectorMissing("results feed".to_string()))
            } else if one_place {
                Ok(vec![place(0)])
            } else {
                Ok(vec![place(0), place(1)])
            }
        }
    }

    fn open_detail(&self, place: &PlaceRef) -> impl Future<Output = Result<(), StageError>> + Send {
        let failure = self
            .detail_failure
            .filter(|(index, _)| *index == place.index)
            .map(|(_, failure)| failure);
        async move {
            match failure {
                Some(DetailFailure::Timeout) => {
                    Err(StageError::Timeout("detail panel".to_string()))
                }
                Some(DetailFailure::SelectorMissing) => {
                    Err(StageError::SelectorMissing("detail phone".to_string()))
                }
                Some(DetailFailure::Parse) => {
                    Err(StageError::Parse("invalid detail json".to_string()))
                }
                Some(DetailFailure::MissingResultNavigation) => Err(StageError::Navigation(
                    "result item at index 0 was not found".to_string(),
                )),
                Some(DetailFailure::BrowserNavigation) => {
                    Err(StageError::Navigation("cdp disconnected".to_string()))
                }
                None => Ok(()),
            }
        }
    }

    fn extract_detail(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send {
        let place = place.clone();
        let with_phone = self.with_phone;
        let whitespace_phone = self.whitespace_phone;
        async move {
            let mut business = Business::from_scraped(
                format!("Business {}", place.index),
                place.detail_url.clone(),
            )?;
            business.address = Some(format!("Address {}", place.index));
            if whitespace_phone && place.index == 0 {
                business.phone = Some("   ".to_string());
            } else if with_phone && place.index == 0 {
                business.phone = Some("+34600000000".to_string());
            }
            Ok(business)
        }
    }
}

#[derive(Debug, Default)]
struct RecordingQuotaClient {
    events: Arc<Mutex<Vec<String>>>,
    pause_after_confirm: Option<(SqlitePool, i64)>,
    fail_confirm: bool,
}

impl RecordingQuotaClient {
    fn pauses_after_confirm(pool: SqlitePool, job_id: i64) -> Self {
        Self {
            events: Arc::default(),
            pause_after_confirm: Some((pool, job_id)),
            fail_confirm: false,
        }
    }

    fn fails_confirm() -> Self {
        Self {
            events: Arc::default(),
            pause_after_confirm: None,
            fail_confirm: true,
        }
    }

    fn events(&self) -> Vec<String> {
        self.events.lock().expect("events").clone()
    }
}

impl QuotaClient for RecordingQuotaClient {
    fn reserve(
        &self,
        target_count: u16,
    ) -> impl Future<Output = Result<QuotaReservation, StageError>> + Send {
        let events = self.events.clone();
        async move {
            events
                .lock()
                .expect("events")
                .push(format!("reserve:{target_count}"));
            Ok(QuotaReservation {
                id: "reservation-1".to_string(),
                reserved_count: target_count,
                remaining_balance: Some(98),
            })
        }
    }

    fn confirm(
        &self,
        reservation_id: &str,
        place_index: usize,
        decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let events = self.events.clone();
        let reservation_id = reservation_id.to_string();
        let pause_after_confirm = self.pause_after_confirm.clone();
        let fail_confirm = self.fail_confirm;
        async move {
            events.lock().expect("events").push(format!(
                "confirm:{reservation_id}:{place_index}:{}",
                decision.as_str()
            ));
            if fail_confirm {
                return Err(StageError::CloudQuota("confirm failed".to_string()));
            }
            if let Some((pool, job_id)) = pause_after_confirm {
                sqlx::query("UPDATE jobs SET status = 'paused' WHERE id = ?")
                    .bind(job_id)
                    .execute(&pool)
                    .await
                    .expect("pause job");
            }
            Ok(())
        }
    }

    fn release(
        &self,
        reservation_id: &str,
        place_index: usize,
        decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let events = self.events.clone();
        let reservation_id = reservation_id.to_string();
        async move {
            events.lock().expect("events").push(format!(
                "release:{reservation_id}:{place_index}:{}",
                decision.as_str()
            ));
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FakeSession {
    id: String,
}

#[derive(Debug, Default)]
struct FakePersistentPipeline {
    calls: Arc<Mutex<Vec<String>>>,
}

impl PersistentCollectionPipeline for FakePersistentPipeline {
    type Session = FakeSession;

    fn build_search_url(
        &self,
        _input: &SearchInput,
    ) -> impl Future<Output = Result<String, StageError>> + Send {
        let calls = self.calls.clone();
        async move {
            calls
                .lock()
                .expect("calls")
                .push("build_search_url".to_string());
            Ok("https://www.google.com/maps/search/test".to_string())
        }
    }

    fn open_session(
        &self,
        _url: &str,
        visible: bool,
    ) -> impl Future<Output = Result<Self::Session, StageError>> + Send {
        let calls = self.calls.clone();
        async move {
            calls
                .lock()
                .expect("calls")
                .push(format!("open_session:{visible}"));
            Ok(FakeSession {
                id: "session-1".to_string(),
            })
        }
    }

    fn scroll_results(
        &self,
        session: &Self::Session,
        _target_count: usize,
    ) -> impl Future<Output = Result<Vec<PlaceRef>, StageError>> + Send {
        let calls = self.calls.clone();
        let session_id = session.id.clone();
        async move {
            calls
                .lock()
                .expect("calls")
                .push(format!("scroll_results:{session_id}"));
            Ok(vec![place(0), place(1)])
        }
    }

    fn open_detail(
        &self,
        session: &Self::Session,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let calls = self.calls.clone();
        let session_id = session.id.clone();
        let place_index = place.index;
        async move {
            calls
                .lock()
                .expect("calls")
                .push(format!("open_detail:{session_id}:{place_index}"));
            Ok(())
        }
    }

    fn extract_detail(
        &self,
        session: &Self::Session,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send {
        let calls = self.calls.clone();
        let session_id = session.id.clone();
        let place = place.clone();
        async move {
            calls
                .lock()
                .expect("calls")
                .push(format!("extract_detail:{session_id}:{}", place.index));
            let mut business = Business::from_scraped(
                format!("Persistent Business {}", place.index),
                place.detail_url.clone(),
            )?;
            business.address = Some(format!("Persistent Address {}", place.index));
            Ok(business)
        }
    }

    fn close_session(
        &self,
        session: Self::Session,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let calls = self.calls.clone();
        async move {
            calls
                .lock()
                .expect("calls")
                .push(format!("close_session:{}", session.id));
            Ok(())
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

async fn running_job(pool: &SqlitePool, input: &SearchInput) -> i64 {
    let job_id = create_job_with_pool(pool, input).await.expect("create job");
    sqlx::query("UPDATE jobs SET status = 'running' WHERE id = ?")
        .bind(job_id)
        .execute(pool)
        .await
        .expect("start job");
    job_id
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

fn business_with_phone(name: &str, address: &str, phone: &str) -> Business {
    let mut business =
        Business::from_scraped(name, format!("https://example.test/{name}")).expect("business");
    business.address = Some(address.to_string());
    business.phone = Some(phone.to_string());
    business
}
