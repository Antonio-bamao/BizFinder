use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bizfinder_core::domain::StageError;
use bizfinder_core::pipeline::browser::{load_page_with_driver, BrowserLaunchOptions, PageLoader};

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
    };

    let err = load_page_with_driver(
        &driver,
        &options,
        "https://www.google.com/maps/search/Barcelona",
    )
    .await
    .expect_err("navigation should fail");

    assert!(matches!(err, StageError::Navigation(_)));
    assert_eq!(err.kind(), "navigation");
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
    };

    let err = load_page_with_driver(&driver, &options, "file:///C:/Windows/win.ini")
        .await
        .expect_err("non-http url should fail");

    assert!(matches!(err, StageError::Navigation(_)));
    assert!(driver.calls.lock().expect("calls").is_empty());
}

#[derive(Clone)]
struct RecordingPageLoader {
    calls: Arc<Mutex<Vec<(String, BrowserLaunchOptions)>>>,
    failure: Option<String>,
}

impl RecordingPageLoader {
    fn succeed() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            failure: None,
        }
    }

    fn fail(message: &str) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            failure: Some(message.to_string()),
        }
    }
}

impl PageLoader for RecordingPageLoader {
    fn load(
        &self,
        options: &BrowserLaunchOptions,
        url: &str,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let calls = self.calls.clone();
        let failure = self.failure.clone();
        let options = options.clone();
        let url = url.to_string();

        async move {
            calls.lock().expect("calls").push((url, options));

            if let Some(message) = failure {
                return Err(StageError::Navigation(message));
            }

            Ok(())
        }
    }
}
