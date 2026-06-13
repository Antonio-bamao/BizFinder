use std::future::Future;
use std::sync::{Arc, Mutex};

use bizfinder_core::db::create_job_with_pool;
use bizfinder_core::domain::{Business, PlaceRef, SearchInput, StageError};
use bizfinder_core::pipeline::runner::{
    run_collection_job_with_persistent_pipeline, run_collection_job_with_pipeline,
    run_collection_job_with_pipeline_and_quota, CollectionPipeline, PersistentCollectionPipeline,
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
async fn collection_runner_releases_reserved_item_when_open_detail_fails() {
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
    let pipeline = FakePipeline::open_detail_failure();
    let quota = RecordingQuotaClient::default();

    let error = run_collection_job_with_pipeline_and_quota(
        &pool, &log_file, job_id, &input, &pipeline, &quota,
    )
    .await
    .expect_err("runner fails");

    assert!(matches!(error, StageError::Timeout(_)));
    assert_eq!(
        quota.events(),
        ["reserve:2", "release:reservation-1:0:stage_failed"]
    );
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
    fail_scroll: bool,
    fail_open_index: Option<usize>,
    with_phone: bool,
}

impl FakePipeline {
    fn success() -> Self {
        Self {
            fail_scroll: false,
            fail_open_index: None,
            with_phone: false,
        }
    }

    fn scroll_failure() -> Self {
        Self {
            fail_scroll: true,
            fail_open_index: None,
            with_phone: false,
        }
    }

    fn mixed_phone_results() -> Self {
        Self {
            fail_scroll: false,
            fail_open_index: None,
            with_phone: true,
        }
    }

    fn open_detail_failure() -> Self {
        Self {
            fail_scroll: false,
            fail_open_index: Some(0),
            with_phone: true,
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

    fn open_detail(&self, place: &PlaceRef) -> impl Future<Output = Result<(), StageError>> + Send {
        let should_fail = self.fail_open_index == Some(place.index);
        async move {
            if should_fail {
                Err(StageError::Timeout("detail panel".to_string()))
            } else {
                Ok(())
            }
        }
    }

    fn extract_detail(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<Business, StageError>> + Send {
        let place = place.clone();
        let with_phone = self.with_phone;
        async move {
            let mut business = Business::from_scraped(
                format!("Business {}", place.index),
                place.detail_url.clone(),
            )?;
            business.address = Some(format!("Address {}", place.index));
            if with_phone && place.index == 0 {
                business.phone = Some("+34600000000".to_string());
            }
            Ok(business)
        }
    }
}

#[derive(Debug, Default)]
struct RecordingQuotaClient {
    events: Arc<Mutex<Vec<String>>>,
}

impl RecordingQuotaClient {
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
        async move {
            events.lock().expect("events").push(format!(
                "confirm:{reservation_id}:{place_index}:{}",
                decision.as_str()
            ));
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
