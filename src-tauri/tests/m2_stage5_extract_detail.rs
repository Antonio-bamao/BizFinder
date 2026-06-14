use std::future::Future;

use bizfinder_core::domain::{PlaceRef, StageError};
use bizfinder_core::pipeline::detail::{
    extract_detail_with_driver, BusinessDetailDriver, BusinessDetailSnapshot,
};

#[tokio::test]
async fn extract_detail_builds_business_from_detail_snapshot() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "  Azul Football Shirts  ".to_string(),
        phone_raw: Some("  Teléfono: +34 900 123 456  ".to_string()),
        address: Some("  Carrer de Mallorca 1, Barcelona  ".to_string()),
        lat: Some(41.390205),
        lng: Some(2.154007),
        website: Some("  https://azul.example  ".to_string()),
        source_url: Some("  https://www.google.com/maps/place/azul  ".to_string()),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.name, "Azul Football Shirts");
    assert_eq!(business.phone.as_deref(), Some("+34900123456"));
    assert_eq!(
        business.phone_raw.as_deref(),
        Some("Teléfono: +34 900 123 456")
    );
    assert_eq!(business.lat, Some(41.390205));
    assert_eq!(business.lng, Some(2.154007));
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
async fn extract_detail_keeps_phone_as_text_to_avoid_scientific_notation() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Long Phone Shop".to_string(),
        phone_raw: Some("0034 600 123 456 789".to_string()),
        address: None,
        lat: None,
        lng: None,
        website: None,
        source_url: Some("https://www.google.com/maps/place/long-phone".to_string()),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.phone.as_deref(), Some("+34600123456789"));
    assert_eq!(business.phone_raw.as_deref(), Some("0034 600 123 456 789"));
    assert!(!business.phone.unwrap().contains('E'));
}

#[tokio::test]
async fn extract_detail_drops_invalid_short_phone_but_keeps_raw_text() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Short Phone Shop".to_string(),
        phone_raw: Some("Tel: 12345".to_string()),
        address: None,
        lat: None,
        lng: None,
        website: None,
        source_url: Some("https://www.google.com/maps/place/short-phone".to_string()),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.phone, None);
    assert_eq!(business.phone_raw.as_deref(), Some("Tel: 12345"));
}

#[tokio::test]
async fn extract_detail_accepts_six_digit_phone_and_keeps_raw_text() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Six Digit Phone Shop".to_string(),
        phone_raw: Some("Tel: 123456".to_string()),
        address: None,
        lat: None,
        lng: None,
        website: None,
        source_url: Some("https://www.google.com/maps/place/six-digit-phone".to_string()),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.phone.as_deref(), Some("123456"));
    assert_eq!(business.phone_raw.as_deref(), Some("Tel: 123456"));
}

#[tokio::test]
async fn extract_detail_parses_coordinates_from_google_maps_url_when_snapshot_lacks_them() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Coordinate Source".to_string(),
        phone_raw: None,
        address: None,
        lat: None,
        lng: None,
        website: None,
        source_url: Some(
            "https://www.google.com/maps/place/Coordinate/@41.397158,2.160873,17z/data=!3d41.397158!4d2.160873"
                .to_string(),
        ),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.lat, Some(41.397158));
    assert_eq!(business.lng, Some(2.160873));
}

#[tokio::test]
async fn extract_detail_rejects_out_of_range_coordinates_from_source_url() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Invalid Coordinates".to_string(),
        phone_raw: None,
        address: None,
        lat: Some(120.0),
        lng: Some(200.0),
        website: None,
        source_url: Some(
            "https://www.google.com/maps/place/Invalid/@120.0,200.0,17z/data=!3d120.0!4d200.0"
                .to_string(),
        ),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.lat, None);
    assert_eq!(business.lng, None);
}

#[tokio::test]
async fn extract_detail_falls_back_to_valid_url_coordinates_after_invalid_snapshot() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Fallback Coordinates".to_string(),
        phone_raw: None,
        address: None,
        lat: Some(120.0),
        lng: Some(200.0),
        website: None,
        source_url: Some(
            "https://www.google.com/maps/place/Fallback/@41.397158,2.160873,17z/data=!3d41.397158!4d2.160873"
                .to_string(),
        ),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.lat, Some(41.397158));
    assert_eq!(business.lng, Some(2.160873));
}

#[tokio::test]
async fn extract_detail_uses_place_url_when_snapshot_source_url_is_empty() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Fallback Source".to_string(),
        phone_raw: None,
        address: None,
        lat: None,
        lng: None,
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
        lat: None,
        lng: None,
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
        StageError::ManualInterventionRequired(message) => {
            StageError::ManualInterventionRequired(message.clone())
        }
        StageError::CloudQuota(message) => StageError::CloudQuota(message.clone()),
        StageError::NotImplemented(message) => StageError::NotImplemented(message.clone()),
    }
}
