use std::future::Future;
use std::time::{Duration, Instant};

use chromiumoxide::Page;

use crate::domain::{PlaceRef, StageError};
use crate::pipeline::selectors::GOOGLE_MAPS_SELECTORS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenDetailOptions {
    pub detail_timeout: Duration,
}

pub trait DetailPanelDriver {
    fn click_result(&self, place: &PlaceRef)
        -> impl Future<Output = Result<(), StageError>> + Send;
    fn wait_for_detail_panel(
        &self,
        timeout: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

pub async fn open_detail_with_driver(
    driver: &impl DetailPanelDriver,
    place: &PlaceRef,
    options: OpenDetailOptions,
) -> Result<(), StageError> {
    driver.click_result(place).await?;
    driver.wait_for_detail_panel(options.detail_timeout).await
}

pub struct NoopDetailPanelDriver;

impl DetailPanelDriver for NoopDetailPanelDriver {
    fn click_result(
        &self,
        _place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async {
            Err(StageError::NotImplemented(
                "detail panel DOM driver is not connected yet".to_string(),
            ))
        }
    }

    fn wait_for_detail_panel(
        &self,
        _timeout: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async {
            Err(StageError::NotImplemented(
                "detail panel DOM driver is not connected yet".to_string(),
            ))
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChromiumoxideDetailPanelDriver {
    page: Page,
}

impl ChromiumoxideDetailPanelDriver {
    pub fn new(page: Page) -> Self {
        Self { page }
    }
}

impl DetailPanelDriver for ChromiumoxideDetailPanelDriver {
    fn click_result(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let page = self.page.clone();
        let place_index = place.index;

        async move {
            let feed_selector = js_string(GOOGLE_MAPS_SELECTORS.results_feed.css)?;
            let item_selector = js_string(GOOGLE_MAPS_SELECTORS.result_item.css)?;
            let expression = format!(
                r#"
(() => {{
  const feed = document.querySelector({feed_selector});
  if (!feed) {{
    return "missing_feed";
  }}

  const item = Array.from(feed.querySelectorAll({item_selector}))[{place_index}];
  if (!item) {{
    return "missing_result";
  }}

  item.scrollIntoView({{ block: "center", inline: "nearest", behavior: "instant" }});
  item.click();
  return "clicked";
}})()
"#
            );

            let outcome: String = page
                .evaluate_expression(expression)
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?
                .into_value()
                .map_err(|error| StageError::Parse(error.to_string()))?;

            match outcome.as_str() {
                "clicked" => Ok(()),
                "missing_feed" => Err(StageError::SelectorMissing(
                    GOOGLE_MAPS_SELECTORS.results_feed.css.to_string(),
                )),
                "missing_result" => Err(StageError::Navigation(format!(
                    "result item at index {place_index} was not found"
                ))),
                other => Err(StageError::Navigation(format!(
                    "unexpected click result outcome: {other}"
                ))),
            }
        }
    }

    fn wait_for_detail_panel(
        &self,
        timeout: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let page = self.page.clone();

        async move {
            let deadline = Instant::now() + timeout;
            let panel_selector = js_string(GOOGLE_MAPS_SELECTORS.detail_panel.css)?;
            let business_name_selector = js_string(GOOGLE_MAPS_SELECTORS.business_name.css)?;

            loop {
                let expression = format!(
                    "Boolean(document.querySelector({panel_selector})?.querySelector({business_name_selector}))"
                );
                let is_ready: bool = page
                    .evaluate_expression(expression)
                    .await
                    .map_err(|error| StageError::Navigation(error.to_string()))?
                    .into_value()
                    .map_err(|error| StageError::Parse(error.to_string()))?;

                if is_ready {
                    return Ok(());
                }

                if Instant::now() >= deadline {
                    return Err(StageError::Timeout(format!(
                        "detail panel did not appear within {} ms",
                        timeout.as_millis()
                    )));
                }

                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

fn js_string(value: &str) -> Result<String, StageError> {
    serde_json::to_string(value).map_err(|error| StageError::Parse(error.to_string()))
}
