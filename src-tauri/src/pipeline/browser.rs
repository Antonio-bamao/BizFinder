use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use chromiumoxide::cdp::js_protocol::runtime::{
    ConsoleApiCalledType, EnableParams as RuntimeEnableParams, EventConsoleApiCalled,
    EventExceptionThrown, RemoteObject,
};
use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;

use crate::domain::StageError;
use crate::logging::{
    append_browser_diagnostic_event, BrowserDiagnosticEvent, BrowserDiagnosticLevel,
    BrowserDiagnosticSource,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserLaunchOptions {
    pub chrome_executable: PathBuf,
    pub profile_dir: PathBuf,
    pub visible: bool,
    pub navigation_timeout_secs: u64,
    pub diagnostics: Option<BrowserDiagnosticsConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserDiagnosticsConfig {
    pub log_file: PathBuf,
    pub job_id: i64,
    pub stage: String,
    pub place_index: Option<usize>,
}

pub trait PageLoader {
    fn load(
        &self,
        options: &BrowserLaunchOptions,
        url: &str,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

pub async fn load_page_with_driver(
    driver: &impl PageLoader,
    options: &BrowserLaunchOptions,
    url: &str,
) -> Result<(), StageError> {
    validate_navigation_url(url)?;
    fs::create_dir_all(&options.profile_dir).map_err(|error| {
        StageError::Navigation(format!(
            "failed to create browser profile directory {}: {error}",
            options.profile_dir.display()
        ))
    })?;

    driver
        .load(options, url)
        .await
        .map_err(|error| match error {
            StageError::Navigation(_) => error,
            other => StageError::Navigation(other.to_string()),
        })
}

fn validate_navigation_url(url: &str) -> Result<(), StageError> {
    if url.starts_with("https://") || url.starts_with("http://") {
        return Ok(());
    }

    Err(StageError::Navigation(format!(
        "refusing to navigate to non-http URL: {url}"
    )))
}

pub struct ChromiumoxidePageLoader;

impl PageLoader for ChromiumoxidePageLoader {
    fn load(
        &self,
        options: &BrowserLaunchOptions,
        url: &str,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async move {
            let mut config = BrowserConfig::builder()
                .chrome_executable(&options.chrome_executable)
                .user_data_dir(&options.profile_dir)
                .request_timeout(Duration::from_secs(options.navigation_timeout_secs));

            if options.visible {
                config = config.with_head();
            }

            let (mut browser, mut handler) = Browser::launch(
                config
                    .build()
                    .map_err(|error| StageError::Navigation(error.to_string()))?,
            )
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;

            let handler_task = tokio::spawn(async move {
                while let Some(event) = handler.next().await {
                    if let Err(error) = event {
                        tracing::warn!(
                            error = error.to_string().as_str(),
                            "browser handler skipped CDP event"
                        );
                    }
                }
            });

            let page = browser
                .new_page("about:blank")
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;
            let diagnostic_tasks =
                subscribe_browser_diagnostics(&page, options.diagnostics.clone())
                    .await
                    .map_err(|error| StageError::Navigation(error.to_string()))?;
            page.goto(url)
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;

            browser
                .close()
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;
            for task in diagnostic_tasks {
                task.abort();
            }
            handler_task.abort();

            Ok(())
        }
    }
}

async fn subscribe_browser_diagnostics(
    page: &chromiumoxide::Page,
    diagnostics: Option<BrowserDiagnosticsConfig>,
) -> Result<Vec<JoinHandle<()>>, chromiumoxide::error::CdpError> {
    let Some(diagnostics) = diagnostics else {
        return Ok(Vec::new());
    };

    let mut console_events = page.event_listener::<EventConsoleApiCalled>().await?;
    let mut exception_events = page.event_listener::<EventExceptionThrown>().await?;
    page.execute(RuntimeEnableParams::default()).await?;

    let console_config = diagnostics.clone();
    let console_task = tokio::spawn(async move {
        while let Some(event) = console_events.next().await {
            let diagnostic = console_diagnostic_event(&console_config, &event);
            if let Err(error) =
                append_browser_diagnostic_event(&console_config.log_file, &diagnostic)
            {
                tracing::warn!(
                    error = error.to_string().as_str(),
                    "failed to append browser console diagnostic"
                );
            }
        }
    });

    let exception_task = tokio::spawn(async move {
        while let Some(event) = exception_events.next().await {
            let diagnostic = exception_diagnostic_event(&diagnostics, &event);
            if let Err(error) = append_browser_diagnostic_event(&diagnostics.log_file, &diagnostic)
            {
                tracing::warn!(
                    error = error.to_string().as_str(),
                    "failed to append browser page-error diagnostic"
                );
            }
        }
    });

    Ok(vec![console_task, exception_task])
}

fn console_diagnostic_event(
    config: &BrowserDiagnosticsConfig,
    event: &EventConsoleApiCalled,
) -> BrowserDiagnosticEvent {
    BrowserDiagnosticEvent {
        job_id: config.job_id,
        stage: config.stage.clone(),
        place_index: config.place_index,
        source: BrowserDiagnosticSource::Console,
        level: console_level(&event.r#type),
        message: console_message(&event.args),
        url: None,
        line_number: None,
        column_number: None,
    }
}

fn exception_diagnostic_event(
    config: &BrowserDiagnosticsConfig,
    event: &EventExceptionThrown,
) -> BrowserDiagnosticEvent {
    let details = &event.exception_details;
    let message = details
        .exception
        .as_ref()
        .map(remote_object_message)
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| details.text.clone());

    BrowserDiagnosticEvent {
        job_id: config.job_id,
        stage: config.stage.clone(),
        place_index: config.place_index,
        source: BrowserDiagnosticSource::PageError,
        level: BrowserDiagnosticLevel::Error,
        message,
        url: details.url.clone(),
        line_number: Some(details.line_number),
        column_number: Some(details.column_number),
    }
}

fn console_level(kind: &ConsoleApiCalledType) -> BrowserDiagnosticLevel {
    match kind {
        ConsoleApiCalledType::Debug => BrowserDiagnosticLevel::Debug,
        ConsoleApiCalledType::Info => BrowserDiagnosticLevel::Info,
        ConsoleApiCalledType::Warning => BrowserDiagnosticLevel::Warning,
        ConsoleApiCalledType::Error | ConsoleApiCalledType::Assert => BrowserDiagnosticLevel::Error,
        _ => BrowserDiagnosticLevel::Info,
    }
}

fn console_message(args: &[RemoteObject]) -> String {
    args.iter()
        .map(remote_object_message)
        .collect::<Vec<_>>()
        .join(" ")
}

fn remote_object_message(object: &RemoteObject) -> String {
    if let Some(value) = &object.value {
        return value
            .as_str()
            .map(ToString::to_string)
            .unwrap_or_else(|| value.to_string());
    }

    if let Some(description) = &object.description {
        return description.clone();
    }

    if let Some(unserializable) = &object.unserializable_value {
        return unserializable.as_ref().to_string();
    }

    object.r#type.as_ref().to_string()
}
