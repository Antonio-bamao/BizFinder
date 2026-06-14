use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use chromiumoxide::cdp::js_protocol::runtime::{
    ConsoleApiCalledType, EnableParams as RuntimeEnableParams, EventConsoleApiCalled,
    EventExceptionThrown, RemoteObject,
};
use chromiumoxide::{Browser, BrowserConfig, Page};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;

use crate::domain::StageError;
use crate::logging::{
    append_browser_diagnostic_event, BrowserDiagnosticEvent, BrowserDiagnosticLevel,
    BrowserDiagnosticSource,
};
use crate::pipeline::resume::detect_captcha_challenge;
use crate::pipeline::selectors::GOOGLE_MAPS_SELECTORS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserLaunchOptions {
    pub chrome_executable: PathBuf,
    pub profile_dir: PathBuf,
    pub visible: bool,
    pub navigation_timeout_secs: u64,
    pub diagnostics: Option<BrowserDiagnosticsConfig>,
    pub stealth: Option<BrowserStealthOptions>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserStealthOptions {
    pub user_agent: Option<String>,
    pub disable_automation_controlled: bool,
    pub proxy_server: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserDiagnosticsConfig {
    pub log_file: PathBuf,
    pub job_id: i64,
    pub stage: String,
    pub place_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationOutcome {
    pub final_url: String,
    handled_interruptions: Vec<NavigationInterruptionKind>,
}

impl NavigationOutcome {
    pub fn loaded(final_url: impl Into<String>) -> Self {
        Self {
            final_url: final_url.into(),
            handled_interruptions: Vec::new(),
        }
    }

    pub fn handled_interruption(
        final_url: impl Into<String>,
        kind: NavigationInterruptionKind,
    ) -> Self {
        Self {
            final_url: final_url.into(),
            handled_interruptions: vec![kind],
        }
    }

    fn has_handled(&self, kind: NavigationInterruptionKind) -> bool {
        self.handled_interruptions.contains(&kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationInterruptionKind {
    GoogleConsent,
    GoogleRegionalRedirect,
}

impl NavigationInterruptionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GoogleConsent => "google_consent",
            Self::GoogleRegionalRedirect => "google_regional_redirect",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationInterruption {
    pub kind: NavigationInterruptionKind,
    pub final_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationRetryOptions {
    pub max_attempts: usize,
    pub initial_backoff: Duration,
}

impl NavigationRetryOptions {
    pub fn no_retry() -> Self {
        Self {
            max_attempts: 1,
            initial_backoff: Duration::from_millis(0),
        }
    }

    fn attempts(self) -> usize {
        self.max_attempts.max(1)
    }

    fn delay_for_failure(self, failed_attempt: usize) -> Duration {
        let multiplier = 1_u32
            .checked_shl(failed_attempt.saturating_sub(1) as u32)
            .unwrap_or(u32::MAX);
        self.initial_backoff.saturating_mul(multiplier)
    }
}

impl Default for NavigationRetryOptions {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(500),
        }
    }
}

pub trait NavigationRetryDelayer {
    fn wait_before_retry(
        &self,
        attempt: usize,
        delay: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TokioNavigationRetryDelayer;

impl NavigationRetryDelayer for TokioNavigationRetryDelayer {
    fn wait_before_retry(
        &self,
        _attempt: usize,
        delay: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async move {
            tokio::time::sleep(delay).await;
            Ok(())
        }
    }
}

pub trait PageLoader {
    fn load(
        &self,
        options: &BrowserLaunchOptions,
        url: &str,
    ) -> impl Future<Output = Result<NavigationOutcome, StageError>> + Send;

    fn resolve_interruption(
        &self,
        options: &BrowserLaunchOptions,
        requested_url: &str,
        interruption: NavigationInterruption,
    ) -> impl Future<Output = Result<NavigationOutcome, StageError>> + Send;
}

pub trait BrowserDriver: PageLoader {
    fn driver_name(&self) -> &'static str;
}

pub fn browser_launch_args(options: &BrowserLaunchOptions) -> Result<Vec<String>, StageError> {
    let Some(stealth) = &options.stealth else {
        return Ok(Vec::new());
    };

    let mut args = Vec::new();

    if let Some(user_agent) = optional_non_empty("user_agent", stealth.user_agent.as_deref())? {
        args.push(format!("--user-agent={user_agent}"));
    }

    if stealth.disable_automation_controlled {
        args.push("--disable-blink-features=AutomationControlled".to_string());
    }

    if let Some(proxy_server) = optional_non_empty("proxy_server", stealth.proxy_server.as_deref())?
    {
        args.push(format!("--proxy-server={proxy_server}"));
    }

    Ok(args)
}

pub async fn load_page_with_driver(
    driver: &impl BrowserDriver,
    options: &BrowserLaunchOptions,
    url: &str,
) -> Result<(), StageError> {
    load_page_with_retry_and_driver(
        driver,
        options,
        url,
        NavigationRetryOptions::default(),
        &TokioNavigationRetryDelayer,
    )
    .await
}

pub async fn load_page_with_retry_and_driver(
    driver: &impl BrowserDriver,
    options: &BrowserLaunchOptions,
    url: &str,
    retry_options: NavigationRetryOptions,
    delayer: &impl NavigationRetryDelayer,
) -> Result<(), StageError> {
    validate_navigation_url(url)?;
    let _ = browser_launch_args(options)?;
    fs::create_dir_all(&options.profile_dir).map_err(|error| {
        StageError::Navigation(format!(
            "failed to create browser profile directory {}: {error}",
            options.profile_dir.display()
        ))
    })?;

    let attempts = retry_options.attempts();

    for attempt in 1..=attempts {
        match driver.load(options, url).await {
            Ok(outcome) => return resolve_navigation_outcome(driver, options, url, outcome).await,
            Err(error) => {
                let retryable = is_retryable_navigation_error(&error);
                let mapped = map_navigation_error(error);

                if !retryable || attempt == attempts {
                    return Err(mapped);
                }

                delayer
                    .wait_before_retry(attempt, retry_options.delay_for_failure(attempt))
                    .await?;
            }
        }
    }

    Ok(())
}

async fn resolve_navigation_outcome(
    driver: &impl BrowserDriver,
    options: &BrowserLaunchOptions,
    requested_url: &str,
    mut outcome: NavigationOutcome,
) -> Result<(), StageError> {
    for _ in 0..2 {
        match classify_navigation_outcome(requested_url, &outcome)? {
            NavigationClassification::Ready => return Ok(()),
            NavigationClassification::Interrupted(interruption) => {
                outcome = driver
                    .resolve_interruption(options, requested_url, interruption)
                    .await?;
            }
        }
    }

    Err(StageError::ManualInterventionRequired(
        "navigation remained interrupted after automatic handling".to_string(),
    ))
}

fn optional_non_empty<'a>(
    name: &str,
    value: Option<&'a str>,
) -> Result<Option<&'a str>, StageError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(StageError::Navigation(format!(
            "browser stealth option {name} cannot be empty"
        )));
    }

    Ok(Some(trimmed))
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

pub struct ChromiumoxideMapsSession {
    browser: Browser,
    handler_task: JoinHandle<()>,
    diagnostic_tasks: Vec<JoinHandle<()>>,
    page: Page,
}

impl ChromiumoxidePageLoader {
    fn browser_config(
        options: &BrowserLaunchOptions,
    ) -> Result<chromiumoxide::browser::BrowserConfigBuilder, StageError> {
        let mut config = BrowserConfig::builder()
            .chrome_executable(&options.chrome_executable)
            .user_data_dir(&options.profile_dir)
            .request_timeout(Duration::from_secs(options.navigation_timeout_secs))
            .args(browser_launch_args(options)?);

        if options.visible {
            config = config.with_head();
        }

        Ok(config)
    }

    async fn resolve_google_consent(
        &self,
        options: &BrowserLaunchOptions,
        requested_url: &str,
        consent_url: &str,
    ) -> Result<NavigationOutcome, StageError> {
        let config = Self::browser_config(options)?;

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

        page.goto(consent_url)
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;
        let _ = page
            .evaluate_expression(CONSENT_ACCEPT_SCRIPT)
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;
        tokio::time::sleep(Duration::from_millis(500)).await;

        page.goto(requested_url)
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;
        let final_url: String = page
            .evaluate_expression("window.location.href")
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?
            .into_value()
            .map_err(|error| StageError::Navigation(error.to_string()))?;

        browser
            .close()
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;
        handler_task.abort();

        let outcome = NavigationOutcome::handled_interruption(
            final_url,
            NavigationInterruptionKind::GoogleConsent,
        );
        if outcome
            .final_url
            .to_ascii_lowercase()
            .contains("consent.google.")
        {
            return Err(StageError::ManualInterventionRequired(format!(
                "google_consent: automatic consent handling failed final_url={}",
                outcome.final_url
            )));
        }

        Ok(outcome)
    }
}

impl ChromiumoxideMapsSession {
    pub async fn open(options: BrowserLaunchOptions, url: &str) -> Result<Self, StageError> {
        validate_navigation_url(url)?;
        fs::create_dir_all(&options.profile_dir).map_err(|error| {
            StageError::Navigation(format!(
                "failed to create browser profile directory {}: {error}",
                options.profile_dir.display()
            ))
        })?;
        let config = ChromiumoxidePageLoader::browser_config(&options)?;

        let (browser, mut handler) = Browser::launch(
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
        let diagnostic_tasks = subscribe_browser_diagnostics(&page, options.diagnostics.clone())
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;

        navigate_session_page(&page, url, options.navigation_timeout_secs).await?;

        Ok(Self {
            browser,
            handler_task,
            diagnostic_tasks,
            page,
        })
    }

    pub fn page(&self) -> Page {
        self.page.clone()
    }

    pub async fn close(mut self) -> Result<(), StageError> {
        self.browser
            .close()
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?;
        for task in self.diagnostic_tasks {
            task.abort();
        }
        self.handler_task.abort();
        Ok(())
    }
}

async fn navigate_session_page(
    page: &Page,
    requested_url: &str,
    ready_timeout_secs: u64,
) -> Result<(), StageError> {
    page.goto(requested_url)
        .await
        .map_err(|error| StageError::Navigation(error.to_string()))?;
    let mut final_url = page_location(page).await?;

    for _ in 0..2 {
        match classify_navigation_outcome(
            requested_url,
            &NavigationOutcome::loaded(final_url.clone()),
        )? {
            NavigationClassification::Ready => {
                return wait_for_results_feed(page, ready_timeout_secs).await;
            }
            NavigationClassification::Interrupted(interruption) => match interruption.kind {
                NavigationInterruptionKind::GoogleConsent => {
                    let _ = page
                        .evaluate_expression(CONSENT_ACCEPT_SCRIPT)
                        .await
                        .map_err(|error| StageError::Navigation(error.to_string()))?;
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    page.goto(requested_url)
                        .await
                        .map_err(|error| StageError::Navigation(error.to_string()))?;
                    final_url = page_location(page).await?;
                }
                NavigationInterruptionKind::GoogleRegionalRedirect => {
                    return wait_for_results_feed(page, ready_timeout_secs).await;
                }
            },
        }
    }

    Err(StageError::ManualInterventionRequired(
        "navigation remained interrupted after automatic handling".to_string(),
    ))
}

async fn wait_for_results_feed(page: &Page, timeout_secs: u64) -> Result<(), StageError> {
    let deadline = std::time::Instant::now() + Duration::from_secs(timeout_secs.max(1));
    let feed_selector = js_string(GOOGLE_MAPS_SELECTORS.results_feed.css)?;

    loop {
        let expression = format!(
            r#"
(() => Boolean(document.querySelector({feed_selector})))()
"#
        );
        let has_feed: bool = page
            .evaluate_expression(expression)
            .await
            .map_err(|error| StageError::Navigation(error.to_string()))?
            .into_value()
            .map_err(|error| StageError::Parse(error.to_string()))?;

        if has_feed {
            return Ok(());
        }

        let url = page_location(page).await.unwrap_or_default();
        let body_text = page_body_text(page).await.unwrap_or_default();
        if detect_captcha_challenge(&url, &body_text) {
            return Err(StageError::CaptchaDetected);
        }

        if std::time::Instant::now() >= deadline {
            return Err(StageError::SelectorMissing(
                GOOGLE_MAPS_SELECTORS.results_feed.css.to_string(),
            ));
        }

        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn page_location(page: &Page) -> Result<String, StageError> {
    page.evaluate_expression("window.location.href")
        .await
        .map_err(|error| StageError::Navigation(error.to_string()))?
        .into_value()
        .map_err(|error| StageError::Navigation(error.to_string()))
}

async fn page_body_text(page: &Page) -> Result<String, StageError> {
    page.evaluate_expression("document.body?.innerText || ''")
        .await
        .map_err(|error| StageError::Navigation(error.to_string()))?
        .into_value()
        .map_err(|error| StageError::Navigation(error.to_string()))
}

fn js_string(value: &str) -> Result<String, StageError> {
    serde_json::to_string(value).map_err(|error| StageError::Parse(error.to_string()))
}

impl PageLoader for ChromiumoxidePageLoader {
    fn load(
        &self,
        options: &BrowserLaunchOptions,
        url: &str,
    ) -> impl Future<Output = Result<NavigationOutcome, StageError>> + Send {
        async move {
            let config = Self::browser_config(options)?;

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
            let final_url: String = page
                .evaluate_expression("window.location.href")
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?
                .into_value()
                .map_err(|error| StageError::Navigation(error.to_string()))?;

            browser
                .close()
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;
            for task in diagnostic_tasks {
                task.abort();
            }
            handler_task.abort();

            Ok(NavigationOutcome::loaded(final_url))
        }
    }

    fn resolve_interruption(
        &self,
        options: &BrowserLaunchOptions,
        requested_url: &str,
        interruption: NavigationInterruption,
    ) -> impl Future<Output = Result<NavigationOutcome, StageError>> + Send {
        async move {
            match interruption.kind {
                NavigationInterruptionKind::GoogleConsent => {
                    self.resolve_google_consent(options, requested_url, &interruption.final_url)
                        .await
                }
                NavigationInterruptionKind::GoogleRegionalRedirect => {
                    Ok(NavigationOutcome::handled_interruption(
                        interruption.final_url,
                        NavigationInterruptionKind::GoogleRegionalRedirect,
                    ))
                }
            }
        }
    }
}

impl BrowserDriver for ChromiumoxidePageLoader {
    fn driver_name(&self) -> &'static str {
        "chromiumoxide"
    }
}

fn is_retryable_navigation_error(error: &StageError) -> bool {
    matches!(error, StageError::Navigation(_) | StageError::Timeout(_))
}

fn map_navigation_error(error: StageError) -> StageError {
    match error {
        StageError::Navigation(_) | StageError::Timeout(_) => error,
        other => StageError::Navigation(other.to_string()),
    }
}

enum NavigationClassification {
    Ready,
    Interrupted(NavigationInterruption),
}

fn classify_navigation_outcome(
    requested_url: &str,
    outcome: &NavigationOutcome,
) -> Result<NavigationClassification, StageError> {
    let final_url = outcome.final_url.as_str();
    let final_lower = final_url.to_ascii_lowercase();
    if detect_captcha_challenge(final_url, "") {
        return Err(StageError::CaptchaDetected);
    }

    if final_lower.contains("consent.google.") {
        if outcome.has_handled(NavigationInterruptionKind::GoogleConsent) {
            return Err(StageError::ManualInterventionRequired(format!(
                "google_consent: automatic handling did not leave consent page final_url={final_url}"
            )));
        }

        return Ok(NavigationClassification::Interrupted(
            NavigationInterruption {
                kind: NavigationInterruptionKind::GoogleConsent,
                final_url: final_url.to_string(),
            },
        ));
    }

    let requested_host = http_host(requested_url).unwrap_or_default();
    let final_host = http_host(final_url).unwrap_or_default();
    if is_google_maps_url(final_url)
        && is_google_host(requested_host)
        && is_google_host(final_host)
        && !same_google_region(requested_host, final_host)
    {
        if outcome.has_handled(NavigationInterruptionKind::GoogleRegionalRedirect) {
            return Ok(NavigationClassification::Ready);
        }

        return Ok(NavigationClassification::Interrupted(
            NavigationInterruption {
                kind: NavigationInterruptionKind::GoogleRegionalRedirect,
                final_url: final_url.to_string(),
            },
        ));
    }

    Ok(NavigationClassification::Ready)
}

fn is_google_maps_url(url: &str) -> bool {
    url.to_ascii_lowercase().contains("/maps")
}

fn is_google_host(host: &str) -> bool {
    host == "google.com" || host == "www.google.com" || host.starts_with("www.google.")
}

fn same_google_region(left: &str, right: &str) -> bool {
    normalize_google_host(left) == normalize_google_host(right)
}

fn normalize_google_host(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

fn http_host(url: &str) -> Option<&str> {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

const CONSENT_ACCEPT_SCRIPT: &str = r#"
(() => {
  const labels = [
    "accept all",
    "i agree",
    "agree",
    "accept",
    "aceptar todo",
    "acepto",
    "aceptar",
    "tout accepter",
    "j'accepte",
    "alle akzeptieren",
    "ich stimme zu",
    "同意",
    "接受"
  ];
  const textOf = (element) => (
    element.innerText ||
    element.value ||
    element.getAttribute("aria-label") ||
    element.textContent ||
    ""
  ).trim().toLocaleLowerCase();
  const controls = Array.from(document.querySelectorAll("button, input[type='submit']"));
  const target = controls.find((control) => labels.some((label) => textOf(control).includes(label)));

  if (target) {
    target.click();
    return "clicked";
  }

  document.cookie = "CONSENT=YES+cb.20210328-17-p0.en+FX+410; path=/; max-age=31536000; SameSite=None; Secure";
  return "cookie_written";
})()
"#;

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
