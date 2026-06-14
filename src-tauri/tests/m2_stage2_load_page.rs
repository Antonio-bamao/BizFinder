use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bizfinder_core::domain::StageError;
use bizfinder_core::environment::SystemProbe;
use bizfinder_core::paths::AppPaths;
use bizfinder_core::pipeline::browser::{
    load_page_with_driver, load_page_with_retry_and_driver, BrowserDriver, BrowserLaunchOptions,
    NavigationInterruption, NavigationInterruptionKind, NavigationOutcome, NavigationRetryDelayer,
    NavigationRetryOptions, PageLoader,
};
use bizfinder_core::pipeline::load_page_with_visibility_and_driver;

#[tokio::test]
async fn load_page_creates_profile_dir_and_delegates_navigation() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let profile_dir = temp_dir.path().join("browser-profile");
    let driver = RecordingPageLoader::succeed();
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: profile_dir.clone(),
        visible: true,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    load_page_with_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
    )
    .await
    .expect("load page");

    assert!(profile_dir.is_dir());
    let calls = driver.calls.lock().expect("calls");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "https://www.google.com/maps/search/Barcelona");
    assert_eq!(calls[0].1.profile_dir, profile_dir);
    assert!(calls[0].1.visible);
}

#[tokio::test]
async fn load_page_maps_driver_failure_to_navigation_error() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::fail("navigation timeout");
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let err = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect_err("navigation should fail");

    assert!(matches!(err, StageError::Navigation(_)));
    assert_eq!(err.kind(), "navigation");
}

#[tokio::test]
async fn load_page_retries_navigation_failures_with_exponential_backoff() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![
        Err(StageError::Navigation("temporary dns failure".to_string())),
        Err(StageError::Navigation("temporary timeout".to_string())),
        Ok(NavigationOutcome::loaded(
            "https://www.google.com/maps/search/Barcelona",
        )),
    ]);
    let delayer = RecordingRetryDelayer::default();
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(100),
        },
        &delayer,
    )
    .await
    .expect("navigation should recover");

    assert_eq!(driver.calls.lock().expect("calls").len(), 3);
    assert_eq!(
        delayer.attempts.lock().expect("attempts").as_slice(),
        [
            (1, Duration::from_millis(100)),
            (2, Duration::from_millis(200))
        ]
    );
}

#[tokio::test]
async fn load_page_returns_navigation_error_after_retry_budget_is_exhausted() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![
        Err(StageError::Navigation("first failure".to_string())),
        Err(StageError::Navigation("second failure".to_string())),
    ]);
    let delayer = RecordingRetryDelayer::default();
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions {
            max_attempts: 2,
            initial_backoff: Duration::from_millis(100),
        },
        &delayer,
    )
    .await
    .expect_err("navigation should exhaust retry budget");

    assert_eq!(error.kind(), "navigation");
    assert!(error.to_string().contains("second failure"));
    assert_eq!(driver.calls.lock().expect("calls").len(), 2);
}

#[tokio::test]
async fn load_page_classifies_network_loss_after_retry_exhaustion() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![
        Err(StageError::Navigation(
            "net::ERR_INTERNET_DISCONNECTED".to_string(),
        )),
        Err(StageError::Navigation(
            "net::ERR_INTERNET_DISCONNECTED".to_string(),
        )),
        Err(StageError::Navigation(
            "net::ERR_INTERNET_DISCONNECTED".to_string(),
        )),
    ]);
    let delayer = RecordingRetryDelayer::default();
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(10),
        },
        &delayer,
    )
    .await
    .expect_err("offline navigation must fail");

    assert_eq!(error.kind(), "navigation");
    assert!(error.to_string().contains("ERR_INTERNET_DISCONNECTED"));
    assert_eq!(driver.calls.lock().expect("calls").len(), 3);
    assert_eq!(
        delayer.attempts.lock().expect("attempts").as_slice(),
        [
            (1, Duration::from_millis(10)),
            (2, Duration::from_millis(20))
        ]
    );
}

#[tokio::test]
async fn load_page_classifies_proxy_failure_after_retry_exhaustion() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![
        Err(StageError::Navigation(
            "net::ERR_PROXY_CONNECTION_FAILED".to_string(),
        )),
        Err(StageError::Navigation(
            "net::ERR_PROXY_CONNECTION_FAILED".to_string(),
        )),
    ]);
    let delayer = RecordingRetryDelayer::default();
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions {
            max_attempts: 2,
            initial_backoff: Duration::from_millis(25),
        },
        &delayer,
    )
    .await
    .expect_err("bad proxy navigation must fail");

    assert_eq!(error.kind(), "navigation");
    assert!(error.to_string().contains("ERR_PROXY_CONNECTION_FAILED"));
    assert_eq!(driver.calls.lock().expect("calls").len(), 2);
    assert_eq!(
        delayer.attempts.lock().expect("attempts").as_slice(),
        [(1, Duration::from_millis(25))]
    );
}

#[tokio::test]
async fn load_page_requires_manual_intervention_when_consent_redirect_has_no_auto_resolution() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![Ok(NavigationOutcome::loaded(
        "https://consent.google.com/m?continue=https%3A%2F%2Fwww.google.com%2Fmaps",
    ))]);
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect_err("consent redirect should be attributed");

    assert_eq!(error.kind(), "manual_intervention_required");
    assert!(error.to_string().contains("google_consent"));
}

#[tokio::test]
async fn load_page_automatically_resolves_google_consent_and_rechecks_maps() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![Ok(NavigationOutcome::loaded(
        "https://consent.google.com/m?continue=https%3A%2F%2Fwww.google.com%2Fmaps",
    ))])
    .with_resolutions(vec![Ok(NavigationOutcome::loaded(
        "https://www.google.com/maps/search/Barcelona",
    ))]);
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect("consent should be resolved automatically");

    assert_eq!(
        driver
            .resolution_calls
            .lock()
            .expect("resolution calls")
            .as_slice(),
        [NavigationInterruptionKind::GoogleConsent]
    );
}

#[tokio::test]
async fn load_page_requires_manual_intervention_when_consent_resolution_fails() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![Ok(NavigationOutcome::loaded(
        "https://consent.google.com/m?continue=https%3A%2F%2Fwww.google.com%2Fmaps",
    ))])
    .with_resolutions(vec![Err(StageError::ManualInterventionRequired(
        "google_consent: automatic consent handling failed".to_string(),
    ))]);
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect_err("failed automatic consent handling should pause for user");

    assert_eq!(error.kind(), "manual_intervention_required");
    assert!(error.to_string().contains("google_consent"));
}

#[tokio::test]
async fn load_page_requires_manual_intervention_when_regional_redirect_has_no_auto_resolution() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![Ok(NavigationOutcome::loaded(
        "https://www.google.es/maps/search/Barcelona",
    ))]);
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect_err("regional redirect should be attributed");

    assert_eq!(error.kind(), "manual_intervention_required");
    assert!(error.to_string().contains("google_regional_redirect"));
}

#[tokio::test]
async fn load_page_reports_google_sorry_page_as_captcha_detected() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![Ok(NavigationOutcome::loaded(
        "https://www.google.com/sorry/index?continue=https%3A%2F%2Fwww.google.com%2Fmaps",
    ))]);
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let error = load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect_err("google sorry page should be captcha");

    assert_eq!(error.kind(), "captcha_detected");
}

#[tokio::test]
async fn load_page_accepts_google_regional_redirect_after_following_it() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::scripted(vec![Ok(NavigationOutcome::loaded(
        "https://www.google.es/maps/search/Barcelona",
    ))])
    .with_resolutions(vec![Ok(NavigationOutcome::handled_interruption(
        "https://www.google.es/maps/search/Barcelona",
        NavigationInterruptionKind::GoogleRegionalRedirect,
    ))]);
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    load_page_with_retry_and_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions::no_retry(),
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect("regional redirect should be followed");

    assert_eq!(
        driver
            .resolution_calls
            .lock()
            .expect("resolution calls")
            .as_slice(),
        [NavigationInterruptionKind::GoogleRegionalRedirect]
    );
}

#[tokio::test]
async fn load_page_rejects_non_http_urls_before_driver_call() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let driver = RecordingPageLoader::succeed();
    let options = BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: temp_dir.path().join("profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth: None,
    };

    let err = load_page_with_driver(&driver, &options, "file:///C:/Windows/win.ini")
        .await
        .expect_err("non-http url should fail");

    assert!(matches!(err, StageError::Navigation(_)));
    assert!(driver.calls.lock().expect("calls").is_empty());
}

#[tokio::test]
async fn load_page_visibility_switch_reaches_browser_launch_options() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let chrome = temp_dir.path().join("chrome.exe");
    std::fs::write(&chrome, "").expect("chrome fixture");
    let paths = AppPaths::from_local_data_base(temp_dir.path().to_path_buf());
    let probe = FakeProbe {
        free_space_bytes: Some(1024 * 1024 * 1024),
        chrome_candidates: vec![chrome.clone()],
    };
    let driver = RecordingPageLoader::succeed();

    load_page_with_visibility_and_driver(
        &driver,
        &paths,
        &probe,
        "https://www.google.com/maps/search/Barcelona",
        true,
    )
    .await
    .expect("load visible page");

    let calls = driver.calls.lock().expect("calls");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1.chrome_executable, chrome);
    assert_eq!(calls[0].1.profile_dir, paths.browser_profile_dir);
    assert!(calls[0].1.visible);
    assert_eq!(calls[0].1.diagnostics, None);
}

#[derive(Clone)]
struct RecordingPageLoader {
    calls: Arc<Mutex<Vec<(String, BrowserLaunchOptions)>>>,
    outcomes: Arc<Mutex<Vec<Result<NavigationOutcome, StageError>>>>,
    resolutions: Arc<Mutex<Vec<Result<NavigationOutcome, StageError>>>>,
    resolution_calls: Arc<Mutex<Vec<NavigationInterruptionKind>>>,
}

impl RecordingPageLoader {
    fn succeed() -> Self {
        Self::scripted(vec![Ok(NavigationOutcome::loaded(
            "https://www.google.com/maps/search/Barcelona",
        ))])
    }

    fn fail(message: &str) -> Self {
        Self::scripted(vec![Err(StageError::Navigation(message.to_string()))])
    }

    fn scripted(outcomes: Vec<Result<NavigationOutcome, StageError>>) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            outcomes: Arc::new(Mutex::new(outcomes.into_iter().rev().collect())),
            resolutions: Arc::new(Mutex::new(Vec::new())),
            resolution_calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn with_resolutions(self, resolutions: Vec<Result<NavigationOutcome, StageError>>) -> Self {
        Self {
            resolutions: Arc::new(Mutex::new(resolutions.into_iter().rev().collect())),
            ..self
        }
    }
}

impl PageLoader for RecordingPageLoader {
    fn load(
        &self,
        options: &BrowserLaunchOptions,
        url: &str,
    ) -> impl Future<Output = Result<NavigationOutcome, StageError>> + Send {
        let calls = self.calls.clone();
        let outcomes = self.outcomes.clone();
        let options = options.clone();
        let url = url.to_string();

        async move {
            calls.lock().expect("calls").push((url, options));
            outcomes.lock().expect("outcomes").pop().unwrap_or_else(|| {
                Ok(NavigationOutcome::loaded(
                    "https://www.google.com/maps/search/Barcelona",
                ))
            })
        }
    }

    fn resolve_interruption(
        &self,
        _options: &BrowserLaunchOptions,
        _requested_url: &str,
        interruption: NavigationInterruption,
    ) -> impl Future<Output = Result<NavigationOutcome, StageError>> + Send {
        let resolutions = self.resolutions.clone();
        let resolution_calls = self.resolution_calls.clone();

        async move {
            resolution_calls
                .lock()
                .expect("resolution calls")
                .push(interruption.kind);
            resolutions
                .lock()
                .expect("resolutions")
                .pop()
                .unwrap_or_else(|| {
                    Err(StageError::ManualInterventionRequired(format!(
                        "{}: automatic navigation handling failed",
                        interruption.kind.as_str()
                    )))
                })
        }
    }
}

impl BrowserDriver for RecordingPageLoader {
    fn driver_name(&self) -> &'static str {
        "recording"
    }
}

#[derive(Default)]
struct RecordingRetryDelayer {
    attempts: Arc<Mutex<Vec<(usize, Duration)>>>,
}

impl NavigationRetryDelayer for RecordingRetryDelayer {
    fn wait_before_retry(
        &self,
        attempt: usize,
        delay: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let attempts = self.attempts.clone();

        async move {
            attempts.lock().expect("attempts").push((attempt, delay));
            Ok(())
        }
    }
}

struct FakeProbe {
    free_space_bytes: Option<u64>,
    chrome_candidates: Vec<PathBuf>,
}

impl SystemProbe for FakeProbe {
    fn free_space_bytes(&self, _path: &Path) -> Option<u64> {
        self.free_space_bytes
    }

    fn chrome_candidates(&self) -> Vec<PathBuf> {
        self.chrome_candidates.clone()
    }
}
