pub mod browser;
pub mod detail;
pub mod rate_limit;
pub mod results;
pub mod resume;
pub mod runner;
pub mod selectors;

use crate::domain::{Business, PlaceRef, StageError};
use crate::environment::{
    run_startup_checks_with_probe, StartupCheckStatus, StdSystemProbe, SystemProbe,
};
use crate::paths::AppPaths;
use browser::{
    load_page_with_driver, BrowserDriver, BrowserLaunchOptions, ChromiumoxidePageLoader,
};
use detail::{
    extract_detail_with_driver, open_detail_with_rate_limit_and_driver, NoopBusinessDetailDriver,
    NoopDetailPanelDriver, OpenDetailOptions,
};
use rate_limit::NoInteractionDelayer;
use results::{
    scroll_results_with_rate_limit_and_driver, NoopResultListDriver, ScrollResultsOptions,
};
use std::time::Duration;

pub async fn build_search_url(region: &str, keyword: &str) -> Result<String, StageError> {
    let region = validate_search_term("region", region)?;
    let keyword = validate_search_term("keyword", keyword)?;

    let query = percent_encode_path_segment(&format!("{region} {keyword}"));
    Ok(format!("https://www.google.com/maps/search/{query}"))
}

fn validate_search_term<'a>(name: &str, value: &'a str) -> Result<&'a str, StageError> {
    let trimmed = value.trim();
    let count = trimmed.chars().count();

    if count == 0 || count > 100 {
        return Err(StageError::Validation(format!(
            "{name} length must be between 1 and 100 characters"
        )));
    }

    Ok(trimmed)
}

fn percent_encode_path_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{byte:02X}"));
            }
        }
    }

    encoded
}

pub async fn load_page(url: &str) -> Result<(), StageError> {
    let paths = AppPaths::default_local();
    load_page_with_visibility_and_driver(
        &ChromiumoxidePageLoader,
        &paths,
        &StdSystemProbe,
        url,
        false,
    )
    .await
}

pub async fn load_page_visible(url: &str) -> Result<(), StageError> {
    let paths = AppPaths::default_local();
    load_page_with_visibility_and_driver(
        &ChromiumoxidePageLoader,
        &paths,
        &StdSystemProbe,
        url,
        true,
    )
    .await
}

pub async fn load_page_with_visibility_and_driver(
    driver: &impl BrowserDriver,
    paths: &AppPaths,
    probe: &impl SystemProbe,
    url: &str,
    visible: bool,
) -> Result<(), StageError> {
    let startup = run_startup_checks_with_probe(paths, probe);
    let chrome_executable = startup
        .chrome_path
        .clone()
        .ok_or_else(|| StageError::Navigation("Chrome executable was not found".to_string()))?;

    if startup.status_for("path_length") == Some(StartupCheckStatus::Fail) {
        return Err(StageError::Navigation(
            "managed app path is too long for a stable browser profile".to_string(),
        ));
    }

    if startup.status_for("disk_space") == Some(StartupCheckStatus::Fail) {
        return Err(StageError::Navigation(
            "not enough free disk space to start browser".to_string(),
        ));
    }

    let options = BrowserLaunchOptions {
        chrome_executable,
        profile_dir: paths.browser_profile_dir.clone(),
        visible,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    load_page_with_driver(driver, &options, url).await
}

pub async fn scroll_results(target: usize) -> Result<Vec<PlaceRef>, StageError> {
    let options = ScrollResultsOptions {
        target_count: target,
        max_stable_rounds: 3,
        max_scroll_rounds: 50,
    };

    scroll_results_with_rate_limit_and_driver(&NoopResultListDriver, options, &NoInteractionDelayer)
        .await
}

pub async fn open_detail(place: &PlaceRef) -> Result<(), StageError> {
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_secs(15),
    };

    open_detail_with_rate_limit_and_driver(
        &NoopDetailPanelDriver,
        place,
        options,
        &NoInteractionDelayer,
    )
    .await
}

pub async fn extract_detail(place: &PlaceRef) -> Result<Business, StageError> {
    extract_detail_with_driver(&NoopBusinessDetailDriver, place).await
}
