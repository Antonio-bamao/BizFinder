use std::future::Future;
use std::time::{Duration, Instant};

use chromiumoxide::Page;
use serde::Deserialize;

use crate::domain::{Business, PlaceRef, StageError};
use crate::pipeline::rate_limit::{
    InteractionAction, InteractionDelayer, RandomInteractionDelayer,
};
use crate::pipeline::selectors::GOOGLE_MAPS_SELECTORS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenDetailOptions {
    pub detail_timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedPlace {
    pub place: PlaceRef,
    pub error_kind: String,
    pub error_message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenDetailBatchReport {
    pub opened: Vec<PlaceRef>,
    pub skipped: Vec<SkippedPlace>,
}

pub trait DetailPanelDriver {
    fn click_result(&self, place: &PlaceRef)
        -> impl Future<Output = Result<(), StageError>> + Send;
    fn wait_for_detail_panel(
        &self,
        timeout: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusinessDetailSnapshot {
    pub name: String,
    pub phone_raw: Option<String>,
    pub address: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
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
    open_detail_with_rate_limit_and_driver(
        driver,
        place,
        options,
        &RandomInteractionDelayer::default(),
    )
    .await
}

pub async fn open_detail_with_rate_limit_and_driver(
    driver: &impl DetailPanelDriver,
    place: &PlaceRef,
    options: OpenDetailOptions,
    delayer: &impl InteractionDelayer,
) -> Result<(), StageError> {
    delayer.wait_before(InteractionAction::Click).await?;
    driver.click_result(place).await?;
    driver.wait_for_detail_panel(options.detail_timeout).await
}

pub async fn open_detail_batch_with_rate_limit_and_driver(
    driver: &impl DetailPanelDriver,
    places: &[PlaceRef],
    options: OpenDetailOptions,
    delayer: &impl InteractionDelayer,
) -> Result<OpenDetailBatchReport, StageError> {
    let mut report = OpenDetailBatchReport::default();

    for place in places {
        match open_detail_with_rate_limit_and_driver(driver, place, options, delayer).await {
            Ok(()) => report.opened.push(place.clone()),
            Err(error) if is_skippable_place_error(&error) => {
                report.skipped.push(SkippedPlace {
                    place: place.clone(),
                    error_kind: error.kind().to_string(),
                    error_message: error.to_string(),
                });
            }
            Err(error) => return Err(error),
        }
    }

    Ok(report)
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
    business.phone = business
        .phone_raw
        .as_deref()
        .and_then(normalize_phone_e164_text);
    business.address = trim_optional(snapshot.address);
    let coordinates = snapshot
        .lat
        .zip(snapshot.lng)
        .filter(|(lat, lng)| valid_coordinate(*lat, *lng))
        .or_else(|| parse_coordinates_from_maps_url(&business.source_url));
    if let Some((lat, lng)) = coordinates {
        business.lat = Some(lat);
        business.lng = Some(lng);
    }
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
        let detail_url = direct_detail_url(place).map(ToString::to_string);
        let place_index = place.index;

        async move {
            if let Some(detail_url) = detail_url {
                page.goto(detail_url.as_str())
                    .await
                    .map_err(|error| StageError::Navigation(error.to_string()))?;
                return Ok(());
            }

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

fn direct_detail_url(place: &PlaceRef) -> Option<&str> {
    let url = place.detail_url.trim();
    if url.starts_with("https://") || url.starts_with("http://") {
        Some(url)
    } else {
        None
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
      lat: null,
      lng: null,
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
      lat: null,
      lng: null,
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
    lat: coordinateFromUrl(window.location.href, "lat"),
    lng: coordinateFromUrl(window.location.href, "lng"),
    website: websiteFrom({website_selector}),
    sourceUrl: window.location.href
  }};

  function coordinateFromUrl(url, axis) {{
    const dataMatch = url.match(/!3d(-?\d+(?:\.\d+)?)!4d(-?\d+(?:\.\d+)?)/);
    if (dataMatch) {{
      return Number(axis === "lat" ? dataMatch[1] : dataMatch[2]);
    }}

    const atMatch = url.match(/@(-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?)/);
    if (atMatch) {{
      return Number(axis === "lat" ? atMatch[1] : atMatch[2]);
    }}

    return null;
  }}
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
                lat: snapshot.lat,
                lng: snapshot.lng,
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
    lat: Option<f64>,
    lng: Option<f64>,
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

fn normalize_phone_e164_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut normalized = String::new();
    let mut saw_digit = false;
    for character in trimmed.chars() {
        if character == '+' && !saw_digit && !normalized.starts_with('+') {
            normalized.push('+');
        } else if character.is_ascii_digit() {
            saw_digit = true;
            normalized.push(character);
        }
    }

    if normalized.starts_with("00") {
        normalized.replace_range(0..2, "+");
    }

    let digit_count = normalized
        .chars()
        .filter(|character| character.is_ascii_digit())
        .count();
    if digit_count < 6 {
        return None;
    }

    Some(normalized)
}

fn parse_coordinates_from_maps_url(url: &str) -> Option<(f64, f64)> {
    parse_coordinates_after_marker(url, "!3d", "!4d")
        .or_else(|| parse_at_coordinates(url))
        .filter(|(lat, lng)| valid_coordinate(*lat, *lng))
}

fn parse_coordinates_after_marker(
    url: &str,
    lat_marker: &str,
    lng_marker: &str,
) -> Option<(f64, f64)> {
    let lat_start = url.find(lat_marker)? + lat_marker.len();
    let lat_end = lat_start + coordinate_len(&url[lat_start..]);
    let lng_marker_start = url[lat_end..].find(lng_marker)? + lat_end + lng_marker.len();
    let lng_end = lng_marker_start + coordinate_len(&url[lng_marker_start..]);

    Some((
        url[lat_start..lat_end].parse().ok()?,
        url[lng_marker_start..lng_end].parse().ok()?,
    ))
}

fn parse_at_coordinates(url: &str) -> Option<(f64, f64)> {
    let start = url.find('@')? + 1;
    let rest = &url[start..];
    let comma = rest.find(',')?;
    let lat = &rest[..comma];
    let lng_start = comma + 1;
    let lng_end = lng_start + coordinate_len(&rest[lng_start..]);

    Some((lat.parse().ok()?, rest[lng_start..lng_end].parse().ok()?))
}

fn coordinate_len(value: &str) -> usize {
    value
        .chars()
        .take_while(|character| character.is_ascii_digit() || matches!(character, '-' | '.'))
        .map(char::len_utf8)
        .sum()
}

fn valid_coordinate(lat: f64, lng: f64) -> bool {
    (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lng)
}

#[cfg(test)]
mod tests {
    use super::direct_detail_url;
    use crate::domain::PlaceRef;

    #[test]
    fn direct_detail_url_accepts_http_maps_urls() {
        let place = place_with_url(" https://www.google.com/maps/place/example ");

        assert_eq!(
            direct_detail_url(&place),
            Some("https://www.google.com/maps/place/example")
        );
    }

    #[test]
    fn direct_detail_url_rejects_empty_or_non_http_urls() {
        assert_eq!(direct_detail_url(&place_with_url("   ")), None);
        assert_eq!(
            direct_detail_url(&place_with_url("javascript:alert(1)")),
            None
        );
    }

    fn place_with_url(detail_url: &str) -> PlaceRef {
        PlaceRef {
            index: 0,
            title: "Place".to_string(),
            detail_url: detail_url.to_string(),
        }
    }
}

pub(crate) fn is_skippable_place_error(error: &StageError) -> bool {
    match error {
        StageError::Navigation(message) => {
            message.starts_with("result item at index ") && message.ends_with(" was not found")
        }
        StageError::SelectorMissing(_) | StageError::Timeout(_) | StageError::Parse(_) => true,
        _ => false,
    }
}
