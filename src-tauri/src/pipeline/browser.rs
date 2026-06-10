use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use serde::{Deserialize, Serialize};

use crate::domain::StageError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserLaunchOptions {
    pub chrome_executable: PathBuf,
    pub profile_dir: PathBuf,
    pub visible: bool,
    pub navigation_timeout_secs: u64,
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
                    if event.is_err() {
                        break;
                    }
                }
            });

            let page = browser
                .new_page(url)
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;
            page.wait_for_navigation()
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;

            browser
                .close()
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?;
            handler_task.abort();

            Ok(())
        }
    }
}
