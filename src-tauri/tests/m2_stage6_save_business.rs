use bizfinder_core::db::upsert_business_with_pool;
use bizfinder_core::domain::{Business, StageError, UpsertOutcome};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

#[tokio::test]
async fn upsert_business_inserts_single_business_for_job() {
    let pool = test_pool().await;
    let job_id = insert_job(&pool).await;
    let business = business("Azul Football Shirts", Some("Carrer de Mallorca 1"));

    let outcome = upsert_business_with_pool(&pool, job_id, &business)
        .await
        .expect("upsert business");

    assert!(matches!(outcome, UpsertOutcome::Inserted));

    let row: (i64, String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT job_id, name, phone, address FROM businesses WHERE name = ?")
            .bind("Azul Football Shirts")
            .fetch_one(&pool)
            .await
            .expect("business row");

    assert_eq!(row.0, job_id);
    assert_eq!(row.1, "Azul Football Shirts");
    assert_eq!(row.2.as_deref(), Some("+34 900 123 456"));
    assert_eq!(row.3.as_deref(), Some("Carrer de Mallorca 1"));
}

#[tokio::test]
async fn upsert_business_ignores_existing_name_address_pair_as_duplicate() {
    let pool = test_pool().await;
    let job_id = insert_job(&pool).await;
    let mut business = business("Azul Football Shirts", Some("Carrer de Mallorca 1"));

    let first = upsert_business_with_pool(&pool, job_id, &business)
        .await
        .expect("first upsert");
    business.phone = Some("+34 900 999 000".to_string());
    business.website = Some("https://updated.example".to_string());

    let second = upsert_business_with_pool(&pool, job_id, &business)
        .await
        .expect("second upsert");

    assert!(matches!(first, UpsertOutcome::Inserted));
    assert!(matches!(second, UpsertOutcome::Duplicate));

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM businesses")
        .fetch_one(&pool)
        .await
        .expect("business count");
    let row: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT phone, website FROM businesses WHERE name = ?")
            .bind("Azul Football Shirts")
            .fetch_one(&pool)
            .await
            .expect("business row");

    assert_eq!(count.0, 1);
    assert_eq!(row.0.as_deref(), Some("+34 900 123 456"));
    assert_eq!(row.1.as_deref(), Some("https://azul.example"));
}

#[tokio::test]
async fn upsert_business_deduplicates_missing_address_across_jobs() {
    let pool = test_pool().await;
    let first_job_id = insert_job(&pool).await;
    let second_job_id = insert_job(&pool).await;
    let business = business("Addressless Football Shop", None);

    let first = upsert_business_with_pool(&pool, first_job_id, &business)
        .await
        .expect("first upsert");
    let second = upsert_business_with_pool(&pool, second_job_id, &business)
        .await
        .expect("second upsert");

    assert!(matches!(first, UpsertOutcome::Inserted));
    assert!(matches!(second, UpsertOutcome::Duplicate));

    let rows: Vec<(i64,)> =
        sqlx::query_as("SELECT job_id FROM businesses WHERE name = ? ORDER BY id")
            .bind("Addressless Football Shop")
            .fetch_all(&pool)
            .await
            .expect("business rows");
    assert_eq!(rows, vec![(first_job_id,)]);
}

#[tokio::test]
async fn upsert_business_maps_storage_errors() {
    let pool = test_pool().await;
    let business = business("Orphan Business", Some("Missing Job Street"));

    let error = upsert_business_with_pool(&pool, -1, &business)
        .await
        .expect_err("foreign key should fail");

    assert!(matches!(error, StageError::Storage(_)));
    assert_eq!(error.kind(), "storage");
}

async fn test_pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite pool");

    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await
        .expect("enable foreign keys");
    sqlx::query(include_str!("../migrations/0001_local_schema.sql"))
        .execute(&pool)
        .await
        .expect("run schema");

    pool
}

async fn insert_job(pool: &SqlitePool) -> i64 {
    let result = sqlx::query(
        r#"
INSERT INTO jobs (region, keyword, status, target_count, created_at, updated_at)
VALUES ('Barcelona', 'camisetas de futbol', 'running', 1, '2026-06-11T00:00:00Z', '2026-06-11T00:00:00Z')
"#,
    )
    .execute(pool)
    .await
    .expect("insert job");

    result.last_insert_rowid()
}

fn business(name: &str, address: Option<&str>) -> Business {
    let mut business =
        Business::from_scraped(name, "https://www.google.com/maps/place/azul").expect("business");
    business.phone = Some("+34 900 123 456".to_string());
    business.phone_raw = Some("+34 900 123 456".to_string());
    business.address = address.map(str::to_string);
    business.website = Some("https://azul.example".to_string());
    business
}
