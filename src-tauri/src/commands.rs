use std::path::{Path, PathBuf};
use std::process::Command;

use crate::db::{
    attach_quota_reservation_with_pool, create_job_with_pool,
    ensure_local_schema_upgrades_with_pool, job_last_cursor_with_pool, job_search_input_with_pool,
    quota_reservation_for_job_with_pool, resume_job_with_pool, transition_job_status_with_pool,
};
use crate::domain::{JobStatus, SearchInput, StageError};
use crate::environment::{run_startup_checks_with_probe, StartupReport, StdSystemProbe};
use crate::logging::StageEvent;
use crate::paths::AppPaths;
use crate::pipeline::resume::place_cursor;
use crate::pipeline::runner::{pipeline_stage_log_file, run_collection_job_with_quota_reservation};
use crate::quota::{CloudQuotaClient, QuotaClient, QuotaDecision, QuotaReservation};
use rust_xlsxwriter::{Color, Format, Workbook, XlsxError};
use serde::{Deserialize, Serialize};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobControlState {
    pub job_id: i64,
    pub status: String,
    pub last_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobProgressSnapshot {
    pub job_id: i64,
    pub status: String,
    pub target_count: i64,
    pub scraped_count: i64,
    pub last_cursor: Option<String>,
    pub error_summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct JobHistoryRow {
    pub job_id: i64,
    pub region: String,
    pub keyword: String,
    pub status: String,
    pub target_count: i64,
    pub scraped_count: i64,
    pub new_count: i64,
    pub existing_count: i64,
    pub last_cursor: Option<String>,
    pub error_summary: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
pub struct BusinessResultRow {
    pub id: i64,
    pub job_id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub website: Option<String>,
    pub source_url: String,
    pub scraped_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvExportResult {
    pub path: String,
    pub row_count: usize,
}

#[tauri::command]
pub fn open_export_parent_dir(path: String) -> Result<(), StageError> {
    let export_file = PathBuf::from(path);
    let parent = export_file.parent().ok_or_else(|| {
        StageError::Validation("export file parent directory is missing".to_string())
    })?;
    open_path(parent)
}

#[tauri::command]
pub fn select_export_path(
    default_file_name: String,
    extension: String,
) -> Result<Option<String>, StageError> {
    select_save_path(&default_file_name, &extension)
}

#[tauri::command]
pub fn reveal_export_file(path: String) -> Result<(), StageError> {
    let export_file = PathBuf::from(path)
        .canonicalize()
        .map_err(|error| StageError::Storage(error.to_string()))?;

    reveal_path(&export_file)
}

pub struct RunnerResumeContext {
    pub job: JobControlState,
    pub input: SearchInput,
    pub reservation: QuotaReservation,
}

#[tauri::command]
pub fn validate_search_input(input: SearchInput) -> Result<SearchInput, StageError> {
    input.validate()?;
    Ok(input)
}

#[tauri::command]
pub fn run_startup_checks() -> StartupReport {
    let paths = AppPaths::default_local();
    run_startup_checks_with_probe(&paths, &StdSystemProbe)
}

#[tauri::command]
pub async fn start_collection_job(input: SearchInput) -> Result<JobControlState, StageError> {
    let pool = open_local_pool().await?;
    let quota = CloudQuotaClient::from_env()?;
    let (job, reservation) =
        start_collection_job_with_quota_client(&pool, input.clone(), &quota).await?;
    spawn_collection_runner(job.job_id, input, quota, reservation);
    Ok(job)
}

pub async fn start_collection_job_with_quota_client(
    pool: &SqlitePool,
    input: SearchInput,
    quota: &impl QuotaClient,
) -> Result<(JobControlState, QuotaReservation), StageError> {
    input.validate()?;
    let reservation = quota.reserve(input.target_count).await?;
    let job = match start_collection_job_with_pool(pool, input).await {
        Ok(job) => job,
        Err(error) => {
            release_entire_reservation(quota, &reservation).await.ok();
            return Err(error);
        }
    };
    if let Err(error) = attach_quota_reservation_with_pool(pool, job.job_id, &reservation).await {
        release_entire_reservation(quota, &reservation).await.ok();
        return Err(error);
    }
    Ok((job, reservation))
}

pub async fn start_collection_job_with_pool(
    pool: &SqlitePool,
    input: SearchInput,
) -> Result<JobControlState, StageError> {
    let job_id = create_job_with_pool(pool, &input).await?;
    transition_job_status_with_pool(pool, job_id, JobStatus::Running, None, None).await?;
    job_control_state(pool, job_id, JobStatus::Running).await
}

#[tauri::command]
pub async fn pause_collection_job(
    job_id: i64,
    last_completed_place_index: Option<usize>,
) -> Result<JobControlState, StageError> {
    let pool = open_local_pool().await?;
    pause_collection_job_with_pool(&pool, job_id, last_completed_place_index).await
}

pub async fn pause_collection_job_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    last_completed_place_index: Option<usize>,
) -> Result<JobControlState, StageError> {
    let cursor = last_completed_place_index.map(place_cursor);
    transition_job_status_with_pool(
        pool,
        job_id,
        JobStatus::Paused,
        cursor,
        Some("user_paused".to_string()),
    )
    .await?;
    job_control_state(pool, job_id, JobStatus::Paused).await
}

#[tauri::command]
pub async fn resume_collection_job(
    job_id: i64,
    visible_browser: Option<bool>,
) -> Result<JobControlState, StageError> {
    let pool = open_local_pool().await?;
    let quota = CloudQuotaClient::from_env()?;
    let resumed =
        resume_collection_job_for_runner_with_pool(&pool, job_id, visible_browser.unwrap_or(false))
            .await?;
    spawn_collection_runner(
        resumed.job.job_id,
        resumed.input.clone(),
        quota,
        resumed.reservation.clone(),
    );
    Ok(resumed.job)
}

pub async fn resume_collection_job_with_pool(
    pool: &SqlitePool,
    job_id: i64,
) -> Result<JobControlState, StageError> {
    resume_job_with_pool(pool, job_id).await?;
    job_control_state(pool, job_id, JobStatus::Running).await
}

pub async fn resume_collection_job_for_runner_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    visible_browser: bool,
) -> Result<RunnerResumeContext, StageError> {
    let input = job_search_input_with_pool(pool, job_id, visible_browser).await?;
    let reservation = quota_reservation_for_job_with_pool(pool, job_id).await?;
    resume_job_with_pool(pool, job_id).await?;
    let job = job_control_state(pool, job_id, JobStatus::Running).await?;

    Ok(RunnerResumeContext {
        job,
        input,
        reservation,
    })
}

#[tauri::command]
pub async fn get_job_progress(job_id: i64) -> Result<JobProgressSnapshot, StageError> {
    let pool = open_local_pool().await?;
    get_job_progress_with_pool(&pool, job_id).await
}

pub async fn get_job_progress_with_pool(
    pool: &SqlitePool,
    job_id: i64,
) -> Result<JobProgressSnapshot, StageError> {
    let row: (String, i64, i64, Option<String>, Option<String>) = sqlx::query_as(
        r#"
SELECT status,
       COALESCE(target_count, 0),
       COALESCE(scraped_count, 0),
       last_cursor,
       error_summary
FROM jobs
WHERE id = ?
"#,
    )
    .bind(job_id)
    .fetch_one(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(JobProgressSnapshot {
        job_id,
        status: row.0,
        target_count: row.1,
        scraped_count: row.2,
        last_cursor: row.3,
        error_summary: row.4,
    })
}

#[tauri::command]
pub async fn list_job_history(limit: usize) -> Result<Vec<JobHistoryRow>, StageError> {
    let pool = open_local_pool().await?;
    list_job_history_with_pool(&pool, limit).await
}

pub async fn list_job_history_with_pool(
    pool: &SqlitePool,
    limit: usize,
) -> Result<Vec<JobHistoryRow>, StageError> {
    let limit = limit.clamp(1, 100) as i64;
    sqlx::query_as::<_, JobHistoryRow>(
        r#"
SELECT jobs.id AS job_id,
       jobs.region,
       jobs.keyword,
       jobs.status,
       COALESCE(jobs.target_count, 0) AS target_count,
       COALESCE(jobs.scraped_count, 0) AS scraped_count,
       COUNT(businesses.id) AS new_count,
       MAX(COALESCE(jobs.scraped_count, 0) - (
         SELECT COUNT(*) FROM businesses AS counted WHERE counted.job_id = jobs.id
       ), 0) AS existing_count,
       jobs.last_cursor,
       jobs.error_summary,
       jobs.created_at,
       jobs.updated_at
FROM jobs
LEFT JOIN businesses ON businesses.job_id = jobs.id
GROUP BY jobs.id
ORDER BY jobs.updated_at DESC, jobs.id DESC
LIMIT ?
"#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))
}

#[tauri::command]
pub fn list_recent_stage_events(job_id: i64, limit: usize) -> Result<Vec<StageEvent>, StageError> {
    let paths = AppPaths::default_local();
    list_recent_stage_events_from_file(&pipeline_stage_log_file(&paths), job_id, limit)
}

pub fn list_recent_stage_events_from_file(
    log_file: &Path,
    job_id: i64,
    limit: usize,
) -> Result<Vec<StageEvent>, StageError> {
    if limit == 0 || !log_file.exists() {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(log_file)
        .map_err(|error| StageError::Storage(error.to_string()))?;
    let mut events = content
        .lines()
        .filter_map(|line| serde_json::from_str::<StageEvent>(line).ok())
        .filter(|event| event.job_id == job_id)
        .collect::<Vec<_>>();
    events.reverse();
    events.truncate(limit);

    Ok(events)
}

#[tauri::command]
pub async fn list_business_results(
    job_id: i64,
    filter: Option<String>,
    sort_by: String,
    sort_dir: String,
    limit: usize,
) -> Result<Vec<BusinessResultRow>, StageError> {
    let pool = open_local_pool().await?;
    list_business_results_with_pool(&pool, job_id, filter, &sort_by, &sort_dir, limit).await
}

pub async fn list_business_results_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    filter: Option<String>,
    sort_by: &str,
    sort_dir: &str,
    limit: usize,
) -> Result<Vec<BusinessResultRow>, StageError> {
    let sort_column = business_sort_column(sort_by)?;
    let sort_direction = business_sort_direction(sort_dir)?;
    let limit = limit.clamp(1, 500) as i64;
    let filter = filter
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"));
    let mut sql = format!(
        r#"
SELECT id,
       job_id,
       name,
       phone,
       address,
       lat,
       lng,
       website,
       source_url,
       scraped_at
FROM businesses
WHERE job_id = ?
"#
    );

    if filter.is_some() {
        sql.push_str(
            r#"
  AND (
    name LIKE ?
    OR COALESCE(phone, '') LIKE ?
    OR COALESCE(address, '') LIKE ?
    OR COALESCE(website, '') LIKE ?
  )
"#,
        );
    }

    sql.push_str(&format!(
        "ORDER BY {sort_column} {sort_direction}, id ASC LIMIT ?"
    ));

    let mut query = sqlx::query_as::<_, BusinessResultRow>(&sql).bind(job_id);
    if let Some(pattern) = filter {
        query = query
            .bind(pattern.clone())
            .bind(pattern.clone())
            .bind(pattern.clone())
            .bind(pattern);
    }

    query
        .bind(limit)
        .fetch_all(pool)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))
}

#[tauri::command]
pub async fn export_business_results_csv(
    job_id: Option<i64>,
    filter: Option<String>,
    scope: String,
    path: String,
) -> Result<CsvExportResult, StageError> {
    let pool = open_local_pool().await?;
    export_business_results_csv_with_pool(&pool, Path::new(&path), job_id, filter, &scope).await
}

pub async fn export_business_results_csv_with_pool(
    pool: &SqlitePool,
    output_path: &Path,
    job_id: Option<i64>,
    filter: Option<String>,
    scope: &str,
) -> Result<CsvExportResult, StageError> {
    validate_export_path_extension(output_path, "csv")?;
    let rows = business_results_for_export_scope_with_pool(pool, job_id, filter, scope).await?;
    create_export_parent_dir(output_path)?;

    let mut content = String::from("\u{feff}");
    content.push_str("name,phone,address,lat,lng,website,source_url,scraped_at\n");
    for row in &rows {
        content.push_str(&csv_row(row));
        content.push('\n');
    }

    std::fs::write(output_path, content).map_err(|error| StageError::Storage(error.to_string()))?;

    Ok(CsvExportResult {
        path: display_path(output_path),
        row_count: rows.len(),
    })
}

#[tauri::command]
pub async fn export_business_results_xlsx(
    job_id: Option<i64>,
    filter: Option<String>,
    scope: String,
    path: String,
) -> Result<CsvExportResult, StageError> {
    let pool = open_local_pool().await?;
    export_business_results_xlsx_with_pool(&pool, Path::new(&path), job_id, filter, &scope).await
}

pub async fn export_business_results_xlsx_with_pool(
    pool: &SqlitePool,
    output_path: &Path,
    job_id: Option<i64>,
    filter: Option<String>,
    scope: &str,
) -> Result<CsvExportResult, StageError> {
    validate_export_path_extension(output_path, "xlsx")?;
    let rows = business_results_for_xlsx_scope_with_pool(pool, job_id, filter, scope).await?;
    create_export_parent_dir(output_path)?;

    write_business_results_xlsx(output_path, &rows)?;

    Ok(CsvExportResult {
        path: display_path(output_path),
        row_count: rows.len(),
    })
}

async fn business_results_for_export_with_pool(
    pool: &SqlitePool,
    job_id: i64,
    filter: Option<String>,
) -> Result<Vec<BusinessResultRow>, StageError> {
    let filter = filter
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"));
    let mut sql = String::from(
        r#"
SELECT id,
       job_id,
       name,
       phone,
       address,
       lat,
       lng,
       website,
       source_url,
       scraped_at
FROM businesses
WHERE job_id = ?
"#,
    );

    if filter.is_some() {
        sql.push_str(
            r#"
  AND (
    name LIKE ?
    OR COALESCE(phone, '') LIKE ?
    OR COALESCE(address, '') LIKE ?
    OR COALESCE(website, '') LIKE ?
  )
"#,
        );
    }

    sql.push_str("ORDER BY scraped_at DESC, id ASC");

    let mut query = sqlx::query_as::<_, BusinessResultRow>(&sql).bind(job_id);
    if let Some(pattern) = filter {
        query = query
            .bind(pattern.clone())
            .bind(pattern.clone())
            .bind(pattern.clone())
            .bind(pattern);
    }

    query
        .fetch_all(pool)
        .await
        .map_err(|error| StageError::Storage(error.to_string()))
}

async fn business_results_for_xlsx_scope_with_pool(
    pool: &SqlitePool,
    job_id: Option<i64>,
    filter: Option<String>,
    scope: &str,
) -> Result<Vec<BusinessResultRow>, StageError> {
    business_results_for_export_scope_with_pool(pool, job_id, filter, scope).await
}

async fn business_results_for_export_scope_with_pool(
    pool: &SqlitePool,
    job_id: Option<i64>,
    filter: Option<String>,
    scope: &str,
) -> Result<Vec<BusinessResultRow>, StageError> {
    match scope {
        "task" => {
            let job_id = job_id.ok_or_else(|| {
                StageError::Validation("job_id is required for task export".to_string())
            })?;
            business_results_for_export_with_pool(pool, job_id, None).await
        }
        "filter" => {
            let job_id = job_id.ok_or_else(|| {
                StageError::Validation("job_id is required for filtered export".to_string())
            })?;
            business_results_for_export_with_pool(pool, job_id, filter).await
        }
        "all" => business_results_for_all_jobs_with_pool(pool).await,
        other => Err(StageError::Validation(format!(
            "unsupported export scope: {other}"
        ))),
    }
}

async fn business_results_for_all_jobs_with_pool(
    pool: &SqlitePool,
) -> Result<Vec<BusinessResultRow>, StageError> {
    sqlx::query_as::<_, BusinessResultRow>(
        r#"
SELECT id,
       job_id,
       name,
       phone,
       address,
       lat,
       lng,
       website,
       source_url,
       scraped_at
FROM businesses
ORDER BY scraped_at DESC, id ASC
"#,
    )
    .fetch_all(pool)
    .await
    .map_err(|error| StageError::Storage(error.to_string()))
}

fn write_business_results_xlsx(path: &Path, rows: &[BusinessResultRow]) -> Result<(), StageError> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet
        .set_name("Businesses")
        .map_err(xlsx_to_storage_error)?;

    let header_format = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1F6FEB));
    let text_format = Format::new().set_text_wrap();
    let number_format = Format::new().set_num_format("0.000000");

    let headers = [
        "name",
        "phone",
        "address",
        "lat",
        "lng",
        "website",
        "source_url",
        "scraped_at",
    ];
    for (column, header) in headers.iter().enumerate() {
        worksheet
            .write_string_with_format(0, column as u16, *header, &header_format)
            .map_err(xlsx_to_storage_error)?;
    }

    let mut widths = headers.map(|header| header.len());
    for (row_index, row) in rows.iter().enumerate() {
        let excel_row = (row_index + 1) as u32;
        write_xlsx_string(
            worksheet,
            excel_row,
            0,
            Some(row.name.as_str()),
            &text_format,
        )?;
        write_xlsx_string(worksheet, excel_row, 1, row.phone.as_deref(), &text_format)?;
        write_xlsx_string(
            worksheet,
            excel_row,
            2,
            row.address.as_deref(),
            &text_format,
        )?;
        write_xlsx_number(worksheet, excel_row, 3, row.lat, &number_format)?;
        write_xlsx_number(worksheet, excel_row, 4, row.lng, &number_format)?;
        write_xlsx_string(
            worksheet,
            excel_row,
            5,
            row.website.as_deref(),
            &text_format,
        )?;
        write_xlsx_string(
            worksheet,
            excel_row,
            6,
            Some(row.source_url.as_str()),
            &text_format,
        )?;
        write_xlsx_string(
            worksheet,
            excel_row,
            7,
            row.scraped_at.as_deref(),
            &text_format,
        )?;

        let values = [
            Some(row.name.as_str()),
            row.phone.as_deref(),
            row.address.as_deref(),
            row.lat.as_ref().map(|_| "00.000000"),
            row.lng.as_ref().map(|_| "00.000000"),
            row.website.as_deref(),
            Some(row.source_url.as_str()),
            row.scraped_at.as_deref(),
        ];
        for (column, value) in values.iter().enumerate() {
            widths[column] = widths[column].max(value.map(str::len).unwrap_or(0));
        }
    }

    for (column, width) in widths.iter().enumerate() {
        let width = (*width as f64 + 2.0).clamp(10.0, 48.0);
        worksheet
            .set_column_width(column as u16, width)
            .map_err(xlsx_to_storage_error)?;
    }

    worksheet
        .set_freeze_panes(1, 0)
        .map_err(xlsx_to_storage_error)?;
    workbook.save(path).map_err(xlsx_to_storage_error)
}

fn write_xlsx_string(
    worksheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    column: u16,
    value: Option<&str>,
    format: &Format,
) -> Result<(), StageError> {
    if let Some(value) = value {
        worksheet
            .write_string_with_format(row, column, value, format)
            .map_err(xlsx_to_storage_error)?;
    }

    Ok(())
}

fn write_xlsx_number(
    worksheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    column: u16,
    value: Option<f64>,
    format: &Format,
) -> Result<(), StageError> {
    if let Some(value) = value {
        worksheet
            .write_number_with_format(row, column, value, format)
            .map_err(xlsx_to_storage_error)?;
    }

    Ok(())
}

fn xlsx_to_storage_error(error: XlsxError) -> StageError {
    StageError::Storage(error.to_string())
}

fn csv_row(row: &BusinessResultRow) -> String {
    [
        csv_field(Some(row.name.as_str())),
        csv_field(row.phone.as_deref()),
        csv_field(row.address.as_deref()),
        csv_field(row.lat.map(|value| value.to_string()).as_deref()),
        csv_field(row.lng.map(|value| value.to_string()).as_deref()),
        csv_field(row.website.as_deref()),
        csv_field(Some(row.source_url.as_str())),
        csv_field(row.scraped_at.as_deref()),
    ]
    .join(",")
}

fn csv_field(value: Option<&str>) -> String {
    let Some(value) = value else {
        return String::new();
    };

    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn validate_export_path_extension(path: &Path, extension: &str) -> Result<(), StageError> {
    let actual = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();

    if actual.eq_ignore_ascii_case(extension) {
        return Ok(());
    }

    Err(StageError::Validation(format!(
        "export path must end with .{extension}"
    )))
}

fn create_export_parent_dir(path: &Path) -> Result<(), StageError> {
    let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return Ok(());
    };

    std::fs::create_dir_all(parent).map_err(|error| StageError::Storage(error.to_string()))
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

#[cfg(target_os = "windows")]
fn select_save_path(
    default_file_name: &str,
    extension: &str,
) -> Result<Option<String>, StageError> {
    let extension = extension.trim_start_matches('.');
    if !matches!(extension, "csv" | "xlsx") {
        return Err(StageError::Validation(format!(
            "unsupported export extension: {extension}"
        )));
    }

    let filter_label = match extension {
        "csv" => "CSV files (*.csv)|*.csv|All files (*.*)|*.*",
        "xlsx" => "Excel files (*.xlsx)|*.xlsx|All files (*.*)|*.*",
        _ => unreachable!(),
    };
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
Add-Type -AssemblyName System.Windows.Forms; \
$dialog = New-Object System.Windows.Forms.SaveFileDialog; \
$dialog.FileName = {}; \
$dialog.DefaultExt = {}; \
$dialog.Filter = {}; \
$dialog.AddExtension = $true; \
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $dialog.FileName }}",
        powershell_string(default_file_name),
        powershell_string(extension),
        powershell_string(filter_label)
    );

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
        .map_err(|error| StageError::Storage(error.to_string()))?;

    if !output.status.success() {
        return Err(StageError::Storage(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok((!path.is_empty()).then_some(path))
}

#[cfg(not(target_os = "windows"))]
fn select_save_path(
    _default_file_name: &str,
    _extension: &str,
) -> Result<Option<String>, StageError> {
    Err(StageError::NotImplemented(
        "save dialog is only implemented on Windows in this build".to_string(),
    ))
}

#[cfg(target_os = "windows")]
fn powershell_string(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(target_os = "windows")]
fn open_path(path: &Path) -> Result<(), StageError> {
    Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map_err(|error| StageError::Storage(error.to_string()))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn reveal_path(path: &Path) -> Result<(), StageError> {
    Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .spawn()
        .map_err(|error| StageError::Storage(error.to_string()))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn open_path(path: &Path) -> Result<(), StageError> {
    Command::new("open")
        .arg(path)
        .spawn()
        .map_err(|error| StageError::Storage(error.to_string()))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn reveal_path(path: &Path) -> Result<(), StageError> {
    Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map_err(|error| StageError::Storage(error.to_string()))?;
    Ok(())
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn open_path(path: &Path) -> Result<(), StageError> {
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|error| StageError::Storage(error.to_string()))?;
    Ok(())
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn reveal_path(path: &Path) -> Result<(), StageError> {
    let target = path.parent().unwrap_or(path);
    open_path(target)
}

async fn release_entire_reservation(
    quota: &impl QuotaClient,
    reservation: &QuotaReservation,
) -> Result<(), StageError> {
    for place_index in 0..usize::from(reservation.reserved_count) {
        quota
            .release(&reservation.id, place_index, QuotaDecision::StageFailed)
            .await?;
    }

    Ok(())
}

fn business_sort_column(sort_by: &str) -> Result<&'static str, StageError> {
    match sort_by {
        "name" => Ok("name"),
        "phone" => Ok("phone"),
        "address" => Ok("address"),
        "scraped_at" => Ok("scraped_at"),
        _ => Err(StageError::Validation(format!(
            "unsupported business result sort field: {sort_by}"
        ))),
    }
}

fn business_sort_direction(sort_dir: &str) -> Result<&'static str, StageError> {
    match sort_dir {
        "asc" => Ok("ASC"),
        "desc" => Ok("DESC"),
        _ => Err(StageError::Validation(format!(
            "unsupported business result sort direction: {sort_dir}"
        ))),
    }
}

async fn job_control_state(
    pool: &SqlitePool,
    job_id: i64,
    status: JobStatus,
) -> Result<JobControlState, StageError> {
    Ok(JobControlState {
        job_id,
        status: status.as_str().to_string(),
        last_cursor: job_last_cursor_with_pool(pool, job_id).await?,
    })
}

async fn open_local_pool() -> Result<SqlitePool, StageError> {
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
    ensure_local_schema_upgrades_with_pool(&pool).await?;

    Ok(pool)
}

fn spawn_collection_runner(
    job_id: i64,
    input: SearchInput,
    quota: CloudQuotaClient,
    reservation: QuotaReservation,
) {
    tauri::async_runtime::spawn(async move {
        let paths = AppPaths::default_local();
        let pool = match open_local_pool().await {
            Ok(pool) => pool,
            Err(error) => {
                let error_message = error.to_string();
                tracing::error!(
                    job_id,
                    error = error_message.as_str(),
                    "failed to open local pool for collection runner"
                );
                return;
            }
        };
        let log_file = pipeline_stage_log_file(&paths);

        if let Err(error) = run_collection_job_with_quota_reservation(
            &pool,
            &log_file,
            job_id,
            &input,
            &quota,
            &reservation,
        )
        .await
        {
            let error_message = error.to_string();
            tracing::warn!(
                job_id,
                error = error_message.as_str(),
                "collection runner stopped with error"
            );
        }
    });
}
