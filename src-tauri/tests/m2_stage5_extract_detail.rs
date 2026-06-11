use std::future::Future;

use bizfinder_core::domain::{PlaceRef, StageError};
use bizfinder_core::pipeline::detail::{
    extract_detail_with_driver, BusinessDetailDriver, BusinessDetailSnapshot,
};

#[tokio::test]
async fn extract_detail_builds_business_from_detail_snapshot() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "  Azul Football Shirts  ".to_string(),
        phone_raw: Some("  +34 900 123 456  ".to_string()),
        address: Some("  Carrer de Mallorca 1, Barcelona  ".to_string()),
        website: Some("  https://azul.example  ".to_string()),
        source_url: Some("  https://www.google.com/maps/place/azul  ".to_string()),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.name, "Azul Football Shirts");
    assert_eq!(business.phone.as_deref(), Some("+34 900 123 456"));
    assert_eq!(business.phone_raw.as_deref(), Some("+34 900 123 456"));
    assert_eq!(
        business.address.as_deref(),
        Some("Carrer de Mallorca 1, Barcelona")
    );
    assert_eq!(business.website.as_deref(), Some("https://azul.example"));
    assert_eq!(
        business.source_url,
        "https://www.google.com/maps/place/azul"
    );
}

#[tokio::test]
async fn extract_detail_uses_place_url_when_snapshot_source_url_is_empty() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Fallback Source".to_string(),
        phone_raw: None,
        address: None,
        website: None,
        source_url: None,
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(
        business.source_url,
        "https://www.google.com/maps/place/fallback"
    );
}

#[tokio::test]
async fn extract_detail_rejects_missing_business_name() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: " ".to_string(),
        phone_raw: None,
        address: None,
        website: None,
        source_url: Some("https://www.google.com/maps/place/blank".to_string()),
    }));

    let error = extract_detail_with_driver(&driver, &place())
        .await
        .expect_err("blank business name should fail");

    assert_eq!(error.kind(), "parse");
}

#[tokio::test]
async fn extract_detail_propagates_driver_error() {
    let driver = ScriptedBusinessDetail::new(Err(StageError::SelectorMissing(
        "[data-item-id^='phone']".to_string(),
    )));

    let error = extract_detail_with_driver(&driver, &place())
        .await
        .expect_err("driver error should propagate");

    assert_eq!(error.kind(), "selector_missing");
}

fn place() -> PlaceRef {
    PlaceRef {
        index: 0,
        title: "Fallback Source".to_string(),
        detail_url: "https://www.google.com/maps/place/fallback".to_string(),
    }
}

struct ScriptedBusinessDetail {
    snapshot: Option<Result<BusinessDetailSnapshot, StageError>>,
}

impl ScriptedBusinessDetail {
    fn new(snapshot: Result<BusinessDetailSnapshot, StageError>) -> Self {
        Self {
            snapshot: Some(snapshot),
        }
    }
}

impl BusinessDetailDriver for ScriptedBusinessDetail {
    fn read_detail(
        &self,
    ) -> impl Future<Output = Result<BusinessDetailSnapshot, StageError>> + Send {
        let snapshot = self
            .snapshot
            .as_ref()
            .expect("snapshot")
            .as_ref()
            .map(Clone::clone)
            .map_err(stage_error_to_test_error);

        async move { snapshot }
    }
}

fn stage_error_to_test_error(error: &StageError) -> StageError {
    match error {
        StageError::Validation(message) => StageError::Validation(message.clone()),
        StageError::Navigation(message) => StageError::Navigation(message.clone()),
        StageError::CaptchaDetected => StageError::CaptchaDetected,
        StageError::SelectorMissing(message) => StageError::SelectorMissing(message.clone()),
        StageError::Timeout(message) => StageError::Timeout(message.clone()),
        StageError::Parse(message) => StageError::Parse(message.clone()),
        StageError::Storage(message) => StageError::Storage(message.clone()),
        StageError::NotImplemented(message) => StageError::NotImplemented(message.clone()),
    }
}
