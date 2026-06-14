use bizfinder_core::commands::{
    export_business_results_csv_with_pool, export_business_results_xlsx_with_pool,
    get_job_progress_with_pool, list_business_results_with_pool, list_job_history_with_pool,
    list_recent_stage_events_from_file, pause_collection_job_with_pool,
    resume_collection_job_for_runner_with_pool, resume_collection_job_with_pool,
    start_collection_job_with_pool, start_collection_job_with_quota_client,
};
use bizfinder_core::domain::SearchInput;
use bizfinder_core::domain::StageError;
use bizfinder_core::logging::{append_stage_event, StageEvent, StageOutcome};
use bizfinder_core::quota::{QuotaClient, QuotaDecision, QuotaReservation};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::future::Future;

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
async fn start_collection_job_rejects_cloud_quota_failure_before_creating_job() {
    let pool = test_pool().await;
    let quota = FailingQuotaClient;

    let error = start_collection_job_with_quota_client(&pool, search_input(), &quota)
        .await
        .expect_err("quota failure");

    assert!(matches!(error, StageError::CloudQuota(_)));
    let job_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM jobs")
        .fetch_one(&pool)
        .await
        .expect("job count");
    assert_eq!(job_count.0, 0);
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
async fn resume_collection_job_rebuilds_runner_input_and_quota_reservation() {
    let pool = test_pool().await;
    let quota = RecordingQuotaClient::default();
    let (job, reservation) = start_collection_job_with_quota_client(&pool, search_input(), &quota)
        .await
        .expect("start with quota");
    pause_collection_job_with_pool(&pool, job.job_id, Some(2))
        .await
        .expect("pause job");

    let resumed = resume_collection_job_for_runner_with_pool(&pool, job.job_id, true)
        .await
        .expect("resume runner context");

    assert_eq!(resumed.job.status, "running");
    assert_eq!(resumed.input.region, "Barcelona");
    assert_eq!(resumed.input.keyword, "camisetas de futbol");
    assert_eq!(resumed.input.target_count, 25);
    assert!(resumed.input.visible_browser);
    assert_eq!(resumed.reservation.id, reservation.id);
    assert_eq!(
        resumed.reservation.reserved_count,
        reservation.reserved_count
    );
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

#[tokio::test]
async fn business_results_are_filtered_to_job_and_sorted() {
    let pool = test_pool().await;
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");
    let other_job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start other job");
    insert_business(
        &pool,
        job.job_id,
        "Bravo Store",
        Some("+34600000002"),
        Some("B Street"),
    )
    .await;
    insert_business(
        &pool,
        job.job_id,
        "Alpha Shop",
        Some("+34600000001"),
        Some("A Street"),
    )
    .await;
    insert_business(&pool, other_job.job_id, "Other Job", None, Some("O Street")).await;

    let rows = list_business_results_with_pool(&pool, job.job_id, None, "name", "asc", 50)
        .await
        .expect("business results");

    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "Alpha Shop");
    assert_eq!(rows[0].phone.as_deref(), Some("+34600000001"));
    assert_eq!(rows[1].name, "Bravo Store");
}

#[tokio::test]
async fn business_results_filter_searches_name_phone_and_address() {
    let pool = test_pool().await;
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");
    insert_business(
        &pool,
        job.job_id,
        "Alpha Shop",
        Some("+34600000001"),
        Some("A Street"),
    )
    .await;
    insert_business(
        &pool,
        job.job_id,
        "Bravo Store",
        Some("+34600000002"),
        Some("B Street"),
    )
    .await;

    let rows = list_business_results_with_pool(
        &pool,
        job.job_id,
        Some("0002".to_string()),
        "scraped_at",
        "desc",
        50,
    )
    .await
    .expect("filtered business results");

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Bravo Store");
}

#[tokio::test]
async fn csv_export_writes_utf8_bom_header_and_filtered_rows() {
    let pool = test_pool().await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");
    insert_business(
        &pool,
        job.job_id,
        "Alpha, 球衣店",
        Some("+34600000001"),
        Some("A \"Street\""),
    )
    .await;
    insert_business(
        &pool,
        job.job_id,
        "Bravo Store",
        Some("+34600000002"),
        Some("B Street"),
    )
    .await;

    let export_path = temp_dir.path().join("picked-filtered.csv");
    let exported = export_business_results_csv_with_pool(
        &pool,
        &export_path,
        Some(job.job_id),
        Some("球衣".to_string()),
        "filter",
    )
    .await
    .expect("export csv");
    let bytes = std::fs::read(&exported.path).expect("read csv");
    let content = String::from_utf8(bytes[3..].to_vec()).expect("utf8 csv");

    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    assert_eq!(exported.path, export_path.to_string_lossy());
    assert!(content.starts_with("name,phone,address,lat,lng,website,source_url,scraped_at\n"));
    assert!(content.contains("\"Alpha, 球衣店\",+34600000001,\"A \"\"Street\"\"\",,,,"));
    assert!(!content.contains("Bravo Store"));
}

#[tokio::test]
async fn csv_export_writes_files_for_task_filter_and_all_scopes() {
    let pool = test_pool().await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");
    let other_job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start other job");
    insert_business(
        &pool,
        job.job_id,
        "Alpha Shop",
        Some("+34600000001"),
        Some("A Street"),
    )
    .await;
    insert_business(
        &pool,
        job.job_id,
        "Bravo Store",
        Some("+34600000002"),
        Some("B Street"),
    )
    .await;
    insert_business(
        &pool,
        other_job.job_id,
        "Other Store",
        None,
        Some("O Street"),
    )
    .await;

    let filtered_path = temp_dir.path().join("manual-filtered.csv");
    let task_path = temp_dir.path().join("manual-task.csv");
    let all_path = temp_dir.path().join("manual-all.csv");
    let filtered = export_business_results_csv_with_pool(
        &pool,
        &filtered_path,
        Some(job.job_id),
        Some("Alpha".to_string()),
        "filter",
    )
    .await
    .expect("filtered csv");
    let task =
        export_business_results_csv_with_pool(&pool, &task_path, Some(job.job_id), None, "task")
            .await
            .expect("task csv");
    let all = export_business_results_csv_with_pool(&pool, &all_path, None, None, "all")
        .await
        .expect("all csv");

    assert_eq!(filtered.row_count, 1);
    assert_eq!(task.row_count, 2);
    assert_eq!(all.row_count, 3);
    assert_eq!(filtered.path, filtered_path.to_string_lossy());
    assert_eq!(task.path, task_path.to_string_lossy());
    assert_eq!(all.path, all_path.to_string_lossy());
}

#[tokio::test]
async fn xlsx_export_writes_workbook_for_task_filter_and_all_scopes() {
    let pool = test_pool().await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");
    let other_job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start other job");
    insert_business(
        &pool,
        job.job_id,
        "Alpha Shop",
        Some("+34600000001"),
        Some("A Street"),
    )
    .await;
    insert_business(
        &pool,
        job.job_id,
        "Bravo Store",
        Some("+34600000002"),
        Some("B Street"),
    )
    .await;
    insert_business(
        &pool,
        other_job.job_id,
        "Other Store",
        None,
        Some("O Street"),
    )
    .await;

    let filtered_path = temp_dir.path().join("manual-filtered.xlsx");
    let task_path = temp_dir.path().join("manual-task.xlsx");
    let all_path = temp_dir.path().join("manual-all.xlsx");
    let filtered = export_business_results_xlsx_with_pool(
        &pool,
        &filtered_path,
        Some(job.job_id),
        Some("Alpha".to_string()),
        "filter",
    )
    .await
    .expect("filtered xlsx");
    let task =
        export_business_results_xlsx_with_pool(&pool, &task_path, Some(job.job_id), None, "task")
            .await
            .expect("task xlsx");
    let all = export_business_results_xlsx_with_pool(&pool, &all_path, None, None, "all")
        .await
        .expect("all xlsx");

    assert_eq!(filtered.row_count, 1);
    assert_eq!(task.row_count, 2);
    assert_eq!(all.row_count, 3);
    for path in [filtered.path, task.path, all.path] {
        let bytes = std::fs::read(path).expect("read xlsx");
        assert!(bytes.starts_with(b"PK"));
        assert!(bytes.len() > 1_000);
    }
}

#[tokio::test]
async fn export_rejects_mismatched_file_extensions() {
    let pool = test_pool().await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start job");

    let csv_error = export_business_results_csv_with_pool(
        &pool,
        &temp_dir.path().join("wrong.xlsx"),
        Some(job.job_id),
        None,
        "task",
    )
    .await
    .expect_err("csv export should reject xlsx path");
    let xlsx_error = export_business_results_xlsx_with_pool(
        &pool,
        &temp_dir.path().join("wrong.csv"),
        Some(job.job_id),
        None,
        "task",
    )
    .await
    .expect_err("xlsx export should reject csv path");

    assert!(csv_error.to_string().contains(".csv"));
    assert!(xlsx_error.to_string().contains(".xlsx"));
}

#[tokio::test]
async fn job_history_reports_new_and_existing_counts_newest_first() {
    let pool = test_pool().await;
    let older_job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start older job");
    insert_business(
        &pool,
        older_job.job_id,
        "Older New",
        None,
        Some("Old Street"),
    )
    .await;
    sqlx::query("UPDATE jobs SET scraped_count = 3, updated_at = ? WHERE id = ?")
        .bind("2026-06-13T10:00:00Z")
        .bind(older_job.job_id)
        .execute(&pool)
        .await
        .expect("update older job");

    let newer_job = start_collection_job_with_pool(&pool, search_input())
        .await
        .expect("start newer job");
    insert_business(&pool, newer_job.job_id, "Newer A", None, Some("A Street")).await;
    insert_business(&pool, newer_job.job_id, "Newer B", None, Some("B Street")).await;
    sqlx::query("UPDATE jobs SET scraped_count = 5, status = 'done', updated_at = ? WHERE id = ?")
        .bind("2026-06-13T11:00:00Z")
        .bind(newer_job.job_id)
        .execute(&pool)
        .await
        .expect("update newer job");

    let history = list_job_history_with_pool(&pool, 20)
        .await
        .expect("job history");

    assert_eq!(history.len(), 2);
    assert_eq!(history[0].job_id, newer_job.job_id);
    assert_eq!(history[0].new_count, 2);
    assert_eq!(history[0].existing_count, 3);
    assert_eq!(history[0].status, "done");
    assert_eq!(history[1].job_id, older_job.job_id);
    assert_eq!(history[1].new_count, 1);
    assert_eq!(history[1].existing_count, 2);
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

async fn insert_business(
    pool: &SqlitePool,
    job_id: i64,
    name: &str,
    phone: Option<&str>,
    address: Option<&str>,
) {
    sqlx::query(
        r#"
INSERT INTO businesses (
  job_id, name, phone, phone_raw, address, source_url, scraped_at
) VALUES (?, ?, ?, ?, ?, ?, datetime('now'))
"#,
    )
    .bind(job_id)
    .bind(name)
    .bind(phone)
    .bind(phone)
    .bind(address)
    .bind(format!("https://example.test/{name}"))
    .execute(pool)
    .await
    .expect("insert business");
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

#[derive(Debug)]
struct FailingQuotaClient;

impl QuotaClient for FailingQuotaClient {
    fn reserve(
        &self,
        _target_count: u16,
    ) -> impl Future<Output = Result<QuotaReservation, StageError>> + Send {
        async { Err(StageError::CloudQuota("quota unavailable".to_string())) }
    }

    fn confirm(
        &self,
        _reservation_id: &str,
        _place_index: usize,
        _decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }

    fn release(
        &self,
        _reservation_id: &str,
        _place_index: usize,
        _decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }
}

#[derive(Debug, Default)]
struct RecordingQuotaClient;

impl QuotaClient for RecordingQuotaClient {
    fn reserve(
        &self,
        target_count: u16,
    ) -> impl Future<Output = Result<QuotaReservation, StageError>> + Send {
        async move {
            Ok(QuotaReservation {
                id: "reservation-for-resume".to_string(),
                reserved_count: target_count,
                remaining_balance: Some(42),
            })
        }
    }

    fn confirm(
        &self,
        _reservation_id: &str,
        _place_index: usize,
        _decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }

    fn release(
        &self,
        _reservation_id: &str,
        _place_index: usize,
        _decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }
}
