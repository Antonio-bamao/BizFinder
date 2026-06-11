use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::Once;

use serde::{Deserialize, Serialize};

static INIT: Once = Once::new();

pub fn init() {
    INIT.call_once(|| {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "bizfinder=info".into()),
            )
            .init();
    });
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageOutcome {
    Started,
    Success,
    Error,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StageEvent {
    pub job_id: i64,
    pub stage: String,
    pub place_index: Option<usize>,
    pub outcome: StageOutcome,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BrowserDiagnosticSource {
    Console,
    PageError,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BrowserDiagnosticLevel {
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserDiagnosticEvent {
    pub job_id: i64,
    pub stage: String,
    pub place_index: Option<usize>,
    pub source: BrowserDiagnosticSource,
    pub level: BrowserDiagnosticLevel,
    pub message: String,
    pub url: Option<String>,
    pub line_number: Option<i64>,
    pub column_number: Option<i64>,
}

pub fn append_stage_event(log_file: &Path, event: &StageEvent) -> io::Result<()> {
    if let Some(parent) = log_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)?;
    let line = serde_json::to_string(event)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

    writeln!(file, "{line}")?;
    tracing::info!(
        job_id = event.job_id,
        stage = event.stage.as_str(),
        place_index = event.place_index,
        outcome = ?event.outcome,
        error = event.error.as_deref(),
        "pipeline stage event"
    );

    Ok(())
}

pub fn append_browser_diagnostic_event(
    log_file: &Path,
    event: &BrowserDiagnosticEvent,
) -> io::Result<()> {
    if let Some(parent) = log_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)?;
    let line = serde_json::to_string(event)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

    writeln!(file, "{line}")?;
    tracing::warn!(
        job_id = event.job_id,
        stage = event.stage.as_str(),
        place_index = event.place_index,
        source = ?event.source,
        level = ?event.level,
        message = event.message.as_str(),
        url = event.url.as_deref(),
        line_number = event.line_number,
        column_number = event.column_number,
        "browser diagnostic event"
    );

    Ok(())
}
