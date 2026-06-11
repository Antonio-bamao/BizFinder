use bizfinder_core::db::{
    create_job_with_pool, job_last_cursor_with_pool, job_status_with_pool,
    pause_job_for_captcha_with_pool, resume_job_with_pool,
};
use bizfinder_core::domain::{JobStatus, PlaceRef, SearchInput};
use bizfinder_core::pipeline::resume::{
    detect_captcha_challenge, place_cursor, places_after_last_cursor,
};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

#[test]
fn detects_google_captcha_from_url_and_page_text() {
    assert!(detect_captcha_challenge(
        "https://www.google.com/sorry/index?continue=https%3A%2F%2Fwww.google.com%2Fmaps",
        ""
    ));
    assert!(detect_captcha_challenge(
        "https://www.google.com/maps/search/Barcelona",
        "About this page Our systems have detected unusual traffic from your computer network"
    ));
    assert!(!detect_captcha_challenge(
        "https://www.google.com/maps/search/Barcelona",
        "Azul Football Shirts"
    ));
}

#[test]
fn resume_places_skip_everything_up_to_last_completed_cursor() {
    let places = vec![place(0), place(1), place(2), place(3)];

    let remaining =
        places_after_last_cursor(&places, Some(place_cursor(1).as_str())).expect("resume places");

    assert_eq!(
        remaining
            .iter()
            .map(|place| place.index)
            .collect::<Vec<_>>(),
        vec![2, 3]
    );
}

#[test]
fn resume_places_keep_all_places_without_cursor() {
    let places = vec![place(0), place(1)];

    let remaining = places_after_last_cursor(&places, None).expect("resume places");

    assert_eq!(remaining, places);
}

#[tokio::test]
async fn captcha_pause_records_cursor_and_resume_returns_to_running() {
    let pool = test_pool().await;
    let job_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create job");

    resume_job_with_pool(&pool, job_id)
        .await
        .expect("start job");
    pause_job_for_captcha_with_pool(&pool, job_id, Some(1))
        .await
        .expect("pause for captcha");

    let paused: (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT status, last_cursor, error_summary FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("paused row");

    assert_eq!(paused.0, "paused");
    assert_eq!(paused.1.as_deref(), Some("place_index:1"));
    assert_eq!(
        paused.2.as_deref(),
        Some("captcha_detected: user verification required")
    );

    resume_job_with_pool(&pool, job_id)
        .await
        .expect("resume job");

    assert_eq!(
        job_status_with_pool(&pool, job_id).await.expect("status"),
        JobStatus::Running
    );
}

#[tokio::test]
async fn stored_last_cursor_filters_places_after_process_restart() {
    let pool = test_pool().await;
    let job_id = create_job_with_pool(&pool, &search_input())
        .await
        .expect("create job");
    let places = vec![place(0), place(1), place(2), place(3)];

    resume_job_with_pool(&pool, job_id)
        .await
        .expect("start job");
    pause_job_for_captcha_with_pool(&pool, job_id, Some(2))
        .await
        .expect("pause for captcha");

    let persisted_cursor = job_last_cursor_with_pool(&pool, job_id)
        .await
        .expect("last cursor");
    let remaining =
        places_after_last_cursor(&places, persisted_cursor.as_deref()).expect("remaining places");

    assert_eq!(
        remaining
            .iter()
            .map(|place| place.index)
            .collect::<Vec<_>>(),
        vec![3]
    );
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

fn place(index: usize) -> PlaceRef {
    PlaceRef {
        index,
        title: format!("Place {index}"),
        detail_url: format!("https://www.google.com/maps/place/{index}"),
    }
}
