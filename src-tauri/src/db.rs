use crate::domain::{Business, StageError, UpsertOutcome};
use crate::paths::AppPaths;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};

pub async fn upsert_business(
    job_id: i64,
    business: &Business,
) -> Result<UpsertOutcome, StageError> {
    let paths = AppPaths::default_local();
    std::fs::create_dir_all(&paths.data_dir)
        .map_err(|error| StageError::Storage(error.to_string()))?;

    let connect_options = SqliteConnectOptions::new()
        .filename(&paths.sqlite_path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(connect_options)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))?;

    sqlx::query(include_str!("../migrations/0001_local_schema.sql"))
        .execute(&pool)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))?;

    upsert_business_with_pool(&pool, job_id, business).await
}

pub async fn upsert_business_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    business: &Business,
) -> Result<UpsertOutcome, StageError> {
    let existing_id =
        find_existing_business_id(pool, &business.name, business.address.as_deref()).await?;

    if let Some(id) = existing_id {
        update_business(pool, id, job_id, business).await?;
        return Ok(UpsertOutcome::Updated);
    }

    insert_business(pool, job_id, business).await?;
    Ok(UpsertOutcome::Inserted)
}

async fn find_existing_business_id(
    pool: &SqlitePool,
    name: &str,
    address: Option<&str>,
) -> Result<Option<i64>, StageError> {
    let row: Option<(i64,)> = match address {
        Some(address) => {
            sqlx::query_as("SELECT id FROM businesses WHERE name = ? AND address = ? LIMIT 1")
                .bind(name)
                .bind(address)
                .fetch_optional(pool)
                .await
        }
        None => {
            sqlx::query_as("SELECT id FROM businesses WHERE name = ? AND address IS NULL LIMIT 1")
                .bind(name)
                .fetch_optional(pool)
                .await
        }
    }
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(row.map(|(id,)| id))
}

async fn insert_business(
    pool: &SqlitePool,
    job_id: i64,
    business: &Business,
) -> Result<(), StageError> {
    sqlx::query(
        r#"
INSERT INTO businesses (
  job_id, name, phone, phone_raw, address, lat, lng, website, social, source_url, scraped_at
) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, datetime('now'))
"#,
    )
    .bind(job_id)
    .bind(&business.name)
    .bind(&business.phone)
    .bind(&business.phone_raw)
    .bind(&business.address)
    .bind(business.lat)
    .bind(business.lng)
    .bind(&business.website)
    .bind(&business.social)
    .bind(&business.source_url)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(())
}

async fn update_business(
    pool: &SqlitePool,
    id: i64,
    job_id: i64,
    business: &Business,
) -> Result<(), StageError> {
    sqlx::query(
        r#"
UPDATE businesses
SET job_id = ?,
    phone = ?,
    phone_raw = ?,
    lat = ?,
    lng = ?,
    website = ?,
    social = ?,
    source_url = ?,
    scraped_at = datetime('now')
WHERE id = ?
"#,
    )
    .bind(job_id)
    .bind(&business.phone)
    .bind(&business.phone_raw)
    .bind(business.lat)
    .bind(business.lng)
    .bind(&business.website)
    .bind(&business.social)
    .bind(&business.source_url)
    .bind(id)
    .execute(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(())
}
