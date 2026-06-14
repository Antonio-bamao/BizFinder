use std::env;
use std::fs;
use std::path::Path;
use std::time::Duration;

use bizfinder_core::environment::{run_startup_checks_with_probe, StdSystemProbe};
use bizfinder_core::logging::{
    append_browser_diagnostic_event, BrowserDiagnosticEvent, BrowserDiagnosticLevel,
    BrowserDiagnosticSource,
};
use bizfinder_core::paths::AppPaths;
use bizfinder_core::pipeline::build_search_url;
use bizfinder_core::pipeline::detail::{
    extract_detail_with_driver, open_detail_with_driver, ChromiumoxideDetailPanelDriver,
    OpenDetailOptions,
};
use bizfinder_core::pipeline::results::{
    scroll_results_with_driver, ChromiumoxideResultListDriver, ScrollResultsOptions,
};
use chromiumoxide::cdp::js_protocol::runtime::{
    ConsoleApiCalledType, EnableParams as RuntimeEnableParams, EventConsoleApiCalled,
    EventExceptionThrown, RemoteObject,
};
use chromiumoxide::{Browser, BrowserConfig, Page};
use futures::StreamExt;
use tokio::task::JoinHandle;

#[tokio::test]
#[ignore = "manual smoke test that opens real Google Maps pages"]
async fn smoke_real_google_maps_extracts_one_business_per_query(
) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("google smoke: preparing temp profile");
    let temp_dir = tempfile::tempdir()?;
    let paths = AppPaths::from_local_data_base(temp_dir.path().join("local-data"));
    let startup = run_startup_checks_with_probe(&paths, &StdSystemProbe);
    let chrome_executable = startup
        .chrome_path
        .ok_or("Chrome executable was not found for smoke test")?;

    fs::create_dir_all(&paths.browser_profile_dir)?;
    fs::create_dir_all(&paths.logs_dir)?;

    let visible = env::var("BIZFINDER_GOOGLE_SMOKE_VISIBLE")
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let count = env::var("BIZFINDER_GOOGLE_SMOKE_COUNT")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, SMOKE_QUERIES.len());

    for (case_index, (region, keyword)) in SMOKE_QUERIES.iter().take(count).enumerate() {
        eprintln!(
            "google smoke case {}: building search URL for {region}/{keyword}",
            case_index + 1
        );
        let url = build_search_url(region, keyword).await?;
        let profile_dir = paths
            .browser_profile_dir
            .join(format!("case-{}", case_index + 1));
        fs::create_dir_all(&profile_dir)?;

        let mut config = BrowserConfig::builder()
            .chrome_executable(&chrome_executable)
            .user_data_dir(&profile_dir)
            .request_timeout(Duration::from_secs(45));

        if visible {
            config = config.with_head();
        }

        eprintln!("google smoke case {}: launching Chrome", case_index + 1);
        let browser_config = config
            .build()
            .map_err(|error| smoke_error(format!("build browser config: {error}")))?;
        let (mut browser, mut handler) = Browser::launch(browser_config)
            .await
            .map_err(|error| smoke_error(format!("launch Chrome: {error}")))?;
        let handler_task = tokio::spawn(async move {
            while let Some(event) = handler.next().await {
                if let Err(error) = event {
                    eprintln!("google smoke handler error: {error}");
                }
            }
        });

        eprintln!("google smoke case {}: opening blank page", case_index + 1);
        let page = browser
            .new_page("about:blank")
            .await
            .map_err(|error| smoke_error(format!("open blank page: {error}")))?;
        let log_file = paths
            .logs_dir
            .join(format!("google-smoke-{}.jsonl", case_index + 1));
        eprintln!(
            "google smoke case {}: subscribing CDP diagnostics",
            case_index + 1
        );
        let diagnostic_tasks = subscribe_diagnostics(
            &page,
            SmokeDiagnosticConfig {
                log_file,
                job_id: case_index as i64 + 1,
                stage: "google_smoke".to_string(),
            },
        )
        .await
        .map_err(|error| smoke_error(format!("subscribe CDP diagnostics: {error}")))?;

        eprintln!("google smoke case {}: navigating to {url}", case_index + 1);
        page.goto(url.as_str())
            .await
            .map_err(|error| smoke_error(format!("navigate to Google Maps: {error}")))?;
        tokio::time::sleep(Duration::from_secs(5)).await;

        eprintln!("google smoke case {}: reading results", case_index + 1);
        let result_driver = ChromiumoxideResultListDriver::new(page.clone());
        let places = scroll_results_with_driver(
            &result_driver,
            ScrollResultsOptions {
                target_count: 1,
                max_stable_rounds: 2,
                max_scroll_rounds: 4,
            },
        )
        .await
        .map_err(|error| smoke_error(format!("scroll/read real results: {error}")))?;
        assert!(
            !places.is_empty(),
            "smoke case {} returned no result items for {region}/{keyword}",
            case_index + 1
        );
        eprintln!(
            "google smoke case {}: first place title='{}' url='{}'",
            case_index + 1,
            places[0].title,
            places[0].detail_url
        );

        eprintln!("google smoke case {}: opening first detail", case_index + 1);
        let detail_driver = ChromiumoxideDetailPanelDriver::new(page.clone());
        open_detail_with_driver(
            &detail_driver,
            &places[0],
            OpenDetailOptions {
                detail_timeout: Duration::from_secs(20),
            },
        )
        .await
        .map_err(|error| smoke_error(format!("open first detail: {error}")))?;
        eprintln!("google smoke case {}: extracting detail", case_index + 1);
        let business = extract_detail_with_driver(&detail_driver, &places[0])
            .await
            .map_err(|error| smoke_error(format!("extract first detail: {error}")))?;

        println!(
            "smoke case {}: {region}/{keyword} -> {} ({})",
            case_index + 1,
            business.name,
            business.source_url
        );
        assert!(!business.name.trim().is_empty());
        assert!(
            is_real_business_name(&business.name),
            "smoke case {} extracted a generic Maps heading instead of a business name: {}",
            case_index + 1,
            business.name
        );
        assert!(!business.source_url.trim().is_empty());
        if case_index == 0 {
            assert_barcelona_coordinates(case_index + 1, business.lat, business.lng);
        }

        browser.close().await?;
        for task in diagnostic_tasks {
            task.abort();
        }
        handler_task.abort();
    }

    Ok(())
}

const SMOKE_QUERIES: [(&str, &str); 3] = [
    ("Barcelona Spain", "tienda camisetas futbol"),
    ("Madrid", "cafeteria"),
    ("Valencia", "floristeria"),
];

fn assert_barcelona_coordinates(case_index: usize, lat: Option<f64>, lng: Option<f64>) {
    let lat = lat.unwrap_or_else(|| {
        panic!("smoke case {case_index} did not extract latitude for Barcelona acceptance")
    });
    let lng = lng.unwrap_or_else(|| {
        panic!("smoke case {case_index} did not extract longitude for Barcelona acceptance")
    });

    assert!(
        (41.30..=41.50).contains(&lat) && (2.05..=2.25).contains(&lng),
        "smoke case {case_index} extracted coordinates outside Barcelona: {lat},{lng}"
    );
}

fn is_real_business_name(name: &str) -> bool {
    !matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "results" | "resultados" | "résultats" | "ergebnisse" | "risultati" | "結果" | "搜索结果"
    )
}

#[derive(Clone)]
struct SmokeDiagnosticConfig {
    log_file: std::path::PathBuf,
    job_id: i64,
    stage: String,
}

async fn subscribe_diagnostics(
    page: &Page,
    config: SmokeDiagnosticConfig,
) -> Result<Vec<JoinHandle<()>>, chromiumoxide::error::CdpError> {
    let mut console_events = page.event_listener::<EventConsoleApiCalled>().await?;
    let mut exception_events = page.event_listener::<EventExceptionThrown>().await?;
    page.execute(RuntimeEnableParams::default()).await?;

    let console_config = config.clone();
    let console_task = tokio::spawn(async move {
        while let Some(event) = console_events.next().await {
            let diagnostic = BrowserDiagnosticEvent {
                job_id: console_config.job_id,
                stage: console_config.stage.clone(),
                place_index: None,
                source: BrowserDiagnosticSource::Console,
                level: console_level(&event.r#type),
                message: console_message(&event.args),
                url: None,
                line_number: None,
                column_number: None,
            };
            let _ = append_browser_diagnostic_event(&console_config.log_file, &diagnostic);
        }
    });

    let exception_task = tokio::spawn(async move {
        while let Some(event) = exception_events.next().await {
            let details = &event.exception_details;
            let diagnostic = BrowserDiagnosticEvent {
                job_id: config.job_id,
                stage: config.stage.clone(),
                place_index: None,
                source: BrowserDiagnosticSource::PageError,
                level: BrowserDiagnosticLevel::Error,
                message: details
                    .exception
                    .as_ref()
                    .map(remote_object_message)
                    .unwrap_or_else(|| details.text.clone()),
                url: details.url.clone(),
                line_number: Some(details.line_number),
                column_number: Some(details.column_number),
            };
            let _ = append_browser_diagnostic_event(&config.log_file, &diagnostic);
        }
    });

    Ok(vec![console_task, exception_task])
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

fn smoke_error(message: String) -> Box<dyn std::error::Error> {
    std::io::Error::new(std::io::ErrorKind::Other, message).into()
}

#[allow(dead_code)]
fn log_line_count(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|content| content.lines().count())
        .unwrap_or_default()
}
