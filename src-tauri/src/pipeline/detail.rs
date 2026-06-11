use std::future::Future;
use std::time::{Duration, Instant};

use chromiumoxide::Page;
use serde::Deserialize;

use crate::domain::{Business, PlaceRef, StageError};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessDetailSnapshot {
    pub name: String,
    pub phone_raw: Option<String>,
    pub address: Option<String>,
    pub website: Option<String>,
    pub source_url: Option<String>,
}

pub trait BusinessDetailDriver {
    fn read_detail(
        &self,
    ) -> impl Future<Output = Result<BusinessDetailSnapshot, StageError>> + Send;
}

pub async fn open_detail_with_driver(
    driver: &impl DetailPanelDriver,
    place: &PlaceRef,
    options: OpenDetailOptions,
) -> Result<(), StageError> {
    driver.click_result(place).await?;
    driver.wait_for_detail_panel(options.detail_timeout).await
}

pub async fn extract_detail_with_driver(
    driver: &impl BusinessDetailDriver,
    place: &PlaceRef,
) -> Result<Business, StageError> {
    let snapshot = driver.read_detail().await?;
    let source_url =
        trim_optional(snapshot.source_url).unwrap_or_else(|| place.detail_url.trim().to_string());

    let mut business = Business::from_scraped(snapshot.name, source_url)?;
    business.phone_raw = trim_optional(snapshot.phone_raw);
    business.phone = business.phone_raw.clone();
    business.address = trim_optional(snapshot.address);
    business.website = trim_optional(snapshot.website);

    Ok(business)
}

pub struct NoopDetailPanelDriver;

pub struct NoopBusinessDetailDriver;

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

impl BusinessDetailDriver for NoopBusinessDetailDriver {
    fn read_detail(
        &self,
    ) -> impl Future<Output = Result<BusinessDetailSnapshot, StageError>> + Send {
        async {
            Err(StageError::NotImplemented(
                "business detail DOM driver is not connected yet".to_string(),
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

  const link = item.querySelector("a[href*='/maps/place/'], a[href*='google.com/maps/place'], a[href]");
  item.scrollIntoView({{ block: "center", inline: "nearest", behavior: "instant" }});
  (link || item).click();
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
            let phone_selector = js_string(GOOGLE_MAPS_SELECTORS.phone_button.css)?;
            let address_selector = js_string(GOOGLE_MAPS_SELECTORS.address_button.css)?;
            let website_selector = js_string(GOOGLE_MAPS_SELECTORS.website_button.css)?;

            loop {
                let expression = format!(
                    r#"
(() => {{
  const panel = document.querySelector({panel_selector});
  const name = (panel?.querySelector({business_name_selector})?.textContent || "").trim();
  const normalizedName = name.toLocaleLowerCase();
  const genericHeadings = new Set([
    "results",
    "resultados",
    "résultats",
    "ergebnisse",
    "risultati",
    "結果",
    "搜索结果"
  ]);
  const hasPlaceUrl = window.location.href.includes("/maps/place/");
  const hasDetailAction = Boolean(
    panel?.querySelector({phone_selector}) ||
    panel?.querySelector({address_selector}) ||
    panel?.querySelector({website_selector})
  );

  return Boolean(name && !genericHeadings.has(normalizedName) && (hasPlaceUrl || hasDetailAction));
}})()
"#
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

impl BusinessDetailDriver for ChromiumoxideDetailPanelDriver {
    fn read_detail(
        &self,
    ) -> impl Future<Output = Result<BusinessDetailSnapshot, StageError>> + Send {
        let page = self.page.clone();

        async move {
            let panel_selector = js_string(GOOGLE_MAPS_SELECTORS.detail_panel.css)?;
            let business_name_selector = js_string(GOOGLE_MAPS_SELECTORS.business_name.css)?;
            let phone_selector = js_string(GOOGLE_MAPS_SELECTORS.phone_button.css)?;
            let address_selector = js_string(GOOGLE_MAPS_SELECTORS.address_button.css)?;
            let website_selector = js_string(GOOGLE_MAPS_SELECTORS.website_button.css)?;
            let expression = format!(
                r#"
(() => {{
  const panel = document.querySelector({panel_selector});
  if (!panel) {{
    return {{
      missingPanel: true,
      missingBusinessName: false,
      name: "",
      phoneRaw: null,
      address: null,
      website: null,
      sourceUrl: window.location.href
    }};
  }}

  const nameElement = panel.querySelector({business_name_selector});
  if (!nameElement) {{
    return {{
      missingPanel: false,
      missingBusinessName: true,
      name: "",
      phoneRaw: null,
      address: null,
      website: null,
      sourceUrl: window.location.href
    }};
  }}

  const textFrom = (selector) => {{
    const element = panel.querySelector(selector);
    if (!element) {{
      return null;
    }}

    const text = (
      element.getAttribute("aria-label") ||
      element.textContent ||
      ""
    ).trim();
    return text || null;
  }};

  const websiteFrom = (selector) => {{
    const element = panel.querySelector(selector);
    if (!element) {{
      return null;
    }}

    const text = (
      element.href ||
      element.getAttribute("href") ||
      element.getAttribute("aria-label") ||
      element.textContent ||
      ""
    ).trim();
    return text || null;
  }};

  return {{
    missingPanel: false,
    missingBusinessName: false,
    name: (nameElement.textContent || "").trim(),
    phoneRaw: textFrom({phone_selector}),
    address: textFrom({address_selector}),
    website: websiteFrom({website_selector}),
    sourceUrl: window.location.href
  }};
}})()
"#
            );

            let snapshot: DomBusinessDetailSnapshot = page
                .evaluate_expression(expression)
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?
                .into_value()
                .map_err(|error| StageError::Parse(error.to_string()))?;

            if snapshot.missing_panel {
                return Err(StageError::SelectorMissing(
                    GOOGLE_MAPS_SELECTORS.detail_panel.css.to_string(),
                ));
            }

            if snapshot.missing_business_name {
                return Err(StageError::SelectorMissing(
                    GOOGLE_MAPS_SELECTORS.business_name.css.to_string(),
                ));
            }

            Ok(BusinessDetailSnapshot {
                name: snapshot.name,
                phone_raw: snapshot.phone_raw,
                address: snapshot.address,
                website: snapshot.website,
                source_url: snapshot.source_url,
            })
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DomBusinessDetailSnapshot {
    missing_panel: bool,
    missing_business_name: bool,
    name: String,
    phone_raw: Option<String>,
    address: Option<String>,
    website: Option<String>,
    source_url: Option<String>,
}

fn js_string(value: &str) -> Result<String, StageError> {
    serde_json::to_string(value).map_err(|error| StageError::Parse(error.to_string()))
}

fn trim_optional(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}
