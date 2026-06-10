use bizfinder_core::domain::{Business, StageError};
use bizfinder_core::pipeline::selectors::{SelectorKey, GOOGLE_MAPS_SELECTORS};

#[test]
fn business_contract_trims_required_fields_and_keeps_optional_fields_explicit() {
    let business = Business::from_scraped(
        "  FC Barcelona Store  ",
        " https://www.google.com/maps/place/example ",
    )
    .expect("valid business");

    assert_eq!(business.name, "FC Barcelona Store");
    assert_eq!(
        business.source_url,
        "https://www.google.com/maps/place/example"
    );
    assert_eq!(business.phone, None);
    assert_eq!(business.address, None);
    assert_eq!(business.lat, None);
    assert_eq!(business.lng, None);
}

#[test]
fn business_contract_rejects_missing_required_identity() {
    assert!(matches!(
        Business::from_scraped("", "https://www.google.com/maps/place/example"),
        Err(StageError::Parse(_))
    ));
    assert!(matches!(
        Business::from_scraped("Shop", ""),
        Err(StageError::Parse(_))
    ));
}

#[test]
fn stage_error_has_stable_machine_kind_for_ui_and_logs() {
    assert_eq!(
        StageError::Navigation("net timeout".to_string()).kind(),
        "navigation"
    );
    assert_eq!(StageError::CaptchaDetected.kind(), "captcha_detected");
    assert_eq!(
        StageError::SelectorMissing("phone button".to_string()).kind(),
        "selector_missing"
    );
    assert_eq!(StageError::Timeout("detail".to_string()).kind(), "timeout");
    assert_eq!(StageError::Parse("phone".to_string()).kind(), "parse");
}

#[test]
fn selectors_adapter_exposes_metadata_and_named_selector_lookup() {
    assert_eq!(GOOGLE_MAPS_SELECTORS.product, "google_maps_desktop_web");
    assert!(!GOOGLE_MAPS_SELECTORS.adapted_on.is_empty());
    assert!(!GOOGLE_MAPS_SELECTORS.validation_scenario.is_empty());

    let required = [
        SelectorKey::ResultsFeed,
        SelectorKey::ResultItem,
        SelectorKey::DetailPanel,
        SelectorKey::BusinessName,
        SelectorKey::PhoneButton,
        SelectorKey::WebsiteButton,
        SelectorKey::AddressButton,
    ];

    for key in required {
        let selector = GOOGLE_MAPS_SELECTORS.get(key);
        assert!(
            !selector.css.trim().is_empty(),
            "{key:?} selector should not be empty"
        );
        assert_eq!(selector.key, key);
    }
}

#[test]
fn selectors_adapter_lists_each_selector_once() {
    let selectors = GOOGLE_MAPS_SELECTORS.all();

    assert_eq!(selectors.len(), 7);
    for selector in selectors {
        assert!(!selector.css.contains("http://"));
        assert!(!selector.css.contains("https://"));
    }
}
