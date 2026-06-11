use std::future::Future;

use chromiumoxide::Page;
use serde::Deserialize;

use crate::domain::{PlaceRef, StageError};
use crate::pipeline::rate_limit::{
    InteractionAction, InteractionDelayer, RandomInteractionDelayer,
};
use crate::pipeline::selectors::GOOGLE_MAPS_SELECTORS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollResultsOptions {
    pub target_count: usize,
    pub max_stable_rounds: usize,
    pub max_scroll_rounds: usize,
}

#[derive(Debug, Clone)]
pub struct ResultListSnapshot {
    pub scroll_height: u64,
    pub places: Vec<PlaceRef>,
}

pub trait ResultListDriver {
    fn read_snapshot(&self) -> impl Future<Output = Result<ResultListSnapshot, StageError>> + Send;
    fn scroll_to_end(&self) -> impl Future<Output = Result<(), StageError>> + Send;
}

pub async fn scroll_results_with_driver(
    driver: &impl ResultListDriver,
    options: ScrollResultsOptions,
) -> Result<Vec<PlaceRef>, StageError> {
    scroll_results_with_rate_limit_and_driver(driver, options, &RandomInteractionDelayer::default())
        .await
}

pub async fn scroll_results_with_rate_limit_and_driver(
    driver: &impl ResultListDriver,
    options: ScrollResultsOptions,
    delayer: &impl InteractionDelayer,
) -> Result<Vec<PlaceRef>, StageError> {
    if options.target_count == 0 {
        return Ok(Vec::new());
    }

    let mut latest = Vec::new();
    let mut previous_height = None;
    let mut stable_rounds = 0;

    for round in 0..=options.max_scroll_rounds {
        let snapshot = driver.read_snapshot().await?;
        latest = snapshot.places;

        if latest.len() >= options.target_count {
            latest.truncate(options.target_count);
            return Ok(latest);
        }

        match previous_height {
            Some(height) if height == snapshot.scroll_height => stable_rounds += 1,
            Some(_) | None => stable_rounds = 0,
        }
        previous_height = Some(snapshot.scroll_height);

        if stable_rounds >= options.max_stable_rounds {
            return Ok(latest);
        }

        if round == options.max_scroll_rounds {
            return Ok(latest);
        }

        delayer.wait_before(InteractionAction::PageTurn).await?;
        driver.scroll_to_end().await?;
    }

    Ok(latest)
}

pub struct NoopResultListDriver;

impl ResultListDriver for NoopResultListDriver {
    fn read_snapshot(&self) -> impl Future<Output = Result<ResultListSnapshot, StageError>> + Send {
        async {
            Err(StageError::NotImplemented(
                "result list DOM driver is not connected yet".to_string(),
            ))
        }
    }

    fn scroll_to_end(&self) -> impl Future<Output = Result<(), StageError>> + Send {
        async {
            Err(StageError::NotImplemented(
                "result list DOM driver is not connected yet".to_string(),
            ))
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChromiumoxideResultListDriver {
    page: Page,
}

impl ChromiumoxideResultListDriver {
    pub fn new(page: Page) -> Self {
        Self { page }
    }
}

impl ResultListDriver for ChromiumoxideResultListDriver {
    fn read_snapshot(&self) -> impl Future<Output = Result<ResultListSnapshot, StageError>> + Send {
        let page = self.page.clone();

        async move {
            let feed_selector = js_string(GOOGLE_MAPS_SELECTORS.results_feed.css)?;
            let item_selector = js_string(GOOGLE_MAPS_SELECTORS.result_item.css)?;
            let expression = format!(
                r#"
(() => {{
  const feed = document.querySelector({feed_selector});
  if (!feed) {{
    return {{ missingFeed: true, scrollHeight: 0, results: [] }};
  }}

  const results = Array.from(feed.querySelectorAll({item_selector})).map((element) => {{
    const link = element.querySelector("a[href*='/maps/place/'], a[href*='google.com/maps/place']");
    if (!link) {{
      return null;
    }}

    const title = (
      element.getAttribute("aria-label") ||
      link?.getAttribute("aria-label") ||
      link?.textContent ||
      element.textContent ||
      ""
    ).trim();

    return {{
      title,
      detailUrl: link?.href || ""
    }};
  }}).filter(Boolean);

  return {{
    missingFeed: false,
    scrollHeight: feed.scrollHeight || 0,
    results
  }};
}})()
"#
            );

            let snapshot: DomResultListSnapshot = page
                .evaluate_expression(expression)
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?
                .into_value()
                .map_err(|error| StageError::Parse(error.to_string()))?;

            if snapshot.missing_feed {
                return Err(StageError::SelectorMissing(
                    GOOGLE_MAPS_SELECTORS.results_feed.css.to_string(),
                ));
            }

            Ok(ResultListSnapshot {
                scroll_height: snapshot.scroll_height,
                places: snapshot
                    .results
                    .into_iter()
                    .enumerate()
                    .map(|(index, result)| PlaceRef {
                        index,
                        title: non_empty_or(result.title, format!("Result {}", index + 1)),
                        detail_url: result.detail_url.unwrap_or_default(),
                    })
                    .collect(),
            })
        }
    }

    fn scroll_to_end(&self) -> impl Future<Output = Result<(), StageError>> + Send {
        let page = self.page.clone();

        async move {
            let feed_selector = js_string(GOOGLE_MAPS_SELECTORS.results_feed.css)?;
            let expression = format!(
                r#"
(() => {{
  const feed = document.querySelector({feed_selector});
  if (!feed) {{
    return false;
  }}

  feed.scrollTo({{ top: feed.scrollHeight, behavior: "instant" }});
  return true;
}})()
"#
            );

            let did_scroll: bool = page
                .evaluate_expression(expression)
                .await
                .map_err(|error| StageError::Navigation(error.to_string()))?
                .into_value()
                .map_err(|error| StageError::Parse(error.to_string()))?;

            if !did_scroll {
                return Err(StageError::SelectorMissing(
                    GOOGLE_MAPS_SELECTORS.results_feed.css.to_string(),
                ));
            }

            Ok(())
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DomResultListSnapshot {
    missing_feed: bool,
    scroll_height: u64,
    results: Vec<DomPlaceRef>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DomPlaceRef {
    title: Option<String>,
    detail_url: Option<String>,
}

fn js_string(value: &str) -> Result<String, StageError> {
    serde_json::to_string(value).map_err(|error| StageError::Parse(error.to_string()))
}

fn non_empty_or(value: Option<String>, fallback: String) -> String {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback)
}
