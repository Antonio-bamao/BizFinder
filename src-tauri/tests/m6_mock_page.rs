use std::future::Future;

use bizfinder_core::domain::{PlaceRef, StageError};
use bizfinder_core::pipeline::detail::{
    extract_detail_with_driver, BusinessDetailDriver, BusinessDetailSnapshot,
};
use bizfinder_core::pipeline::selectors::GOOGLE_MAPS_SELECTORS;
use dom_query::{Document, Selection};

const COMPLETE_DETAIL_HTML: &str = include_str!("fixtures/google_maps_detail_complete.html");
const MISSING_NAME_DETAIL_HTML: &str =
    include_str!("fixtures/google_maps_detail_missing_name.html");

#[tokio::test]
async fn parses_complete_static_detail_page_through_production_normalization() {
    let driver = HtmlBusinessDetailDriver::new(COMPLETE_DETAIL_HTML);

    let business = extract_detail_with_driver(&driver, &fallback_place())
        .await
        .expect("parse complete detail fixture");

    assert_eq!(business.name, "Azul Football Shirts");
    assert_eq!(
        business.phone_raw.as_deref(),
        Some("Phone: +34 900 123 456")
    );
    assert_eq!(business.phone.as_deref(), Some("+34900123456"));
    assert_eq!(
        business.address.as_deref(),
        Some("Carrer de Mallorca 1, Barcelona")
    );
    assert_eq!(business.lat, Some(41.390205));
    assert_eq!(business.lng, Some(2.154007));
    assert_eq!(business.website.as_deref(), Some("https://azul.example"));
    assert_eq!(
        business.source_url,
        "https://www.google.com/maps/place/Azul+Football+Shirts/@41.390205,2.154007,17z"
    );
}

#[tokio::test]
async fn missing_name_returns_production_selector_missing_error() {
    let driver = HtmlBusinessDetailDriver::new(MISSING_NAME_DETAIL_HTML);

    let error = extract_detail_with_driver(&driver, &fallback_place())
        .await
        .expect_err("missing name should fail");

    assert_eq!(error.kind(), "selector_missing");
    assert!(
        error
            .to_string()
            .contains(GOOGLE_MAPS_SELECTORS.business_name.css),
        "error should identify the production name selector: {error}"
    );
}

struct HtmlBusinessDetailDriver {
    html: &'static str,
}

impl HtmlBusinessDetailDriver {
    fn new(html: &'static str) -> Self {
        Self { html }
    }
}

impl BusinessDetailDriver for HtmlBusinessDetailDriver {
    fn read_detail(
        &self,
    ) -> impl Future<Output = Result<BusinessDetailSnapshot, StageError>> + Send {
        let snapshot = snapshot_from_html(self.html);
        async move { snapshot }
    }
}

fn snapshot_from_html(html: &str) -> Result<BusinessDetailSnapshot, StageError> {
    let document = Document::from(html);
    let panel = document.select_single(GOOGLE_MAPS_SELECTORS.detail_panel.css);
    if !panel.exists() {
        return Err(StageError::SelectorMissing(
            GOOGLE_MAPS_SELECTORS.detail_panel.css.to_string(),
        ));
    }

    let name = panel.select_single(GOOGLE_MAPS_SELECTORS.business_name.css);
    if !name.exists() {
        return Err(StageError::SelectorMissing(
            GOOGLE_MAPS_SELECTORS.business_name.css.to_string(),
        ));
    }

    let phone = panel.select_single(GOOGLE_MAPS_SELECTORS.phone_button.css);
    let address = panel.select_single(GOOGLE_MAPS_SELECTORS.address_button.css);
    let website = panel.select_single(GOOGLE_MAPS_SELECTORS.website_button.css);
    let body = document.select_single("body[data-source-url]");

    Ok(BusinessDetailSnapshot {
        name: name.text().to_string(),
        phone_raw: attribute_or_text(&phone, &["aria-label"]),
        address: attribute_or_text(&address, &["aria-label"]),
        lat: None,
        lng: None,
        website: attribute_or_text(&website, &["href", "aria-label"]),
        source_url: body.attr("data-source-url").map(|value| value.to_string()),
    })
}

fn attribute_or_text(selection: &Selection<'_>, attributes: &[&str]) -> Option<String> {
    attributes
        .iter()
        .find_map(|attribute| {
            selection
                .attr(attribute)
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.to_string())
        })
        .or_else(|| {
            let text = selection.text();
            (!text.trim().is_empty()).then(|| text.to_string())
        })
}

fn fallback_place() -> PlaceRef {
    PlaceRef {
        index: 0,
        title: "Fallback".to_string(),
        detail_url: "https://www.google.com/maps/place/fallback".to_string(),
    }
}
