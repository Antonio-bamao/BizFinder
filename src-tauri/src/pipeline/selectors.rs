//! Google Maps DOM selector adapter.
//!
//! Adapted target: Google Maps desktop web, validation scenario pending M2.
//! Keep all Maps selectors in this file so DOM changes do not leak into
//! orchestration, parsing, storage, or UI code.

#[derive(Debug, Clone, Copy)]
pub struct MapsSelectors {
    pub results_feed: &'static str,
    pub result_item: &'static str,
    pub detail_panel: &'static str,
    pub business_name: &'static str,
    pub phone_button: &'static str,
    pub website_button: &'static str,
    pub address_button: &'static str,
}

pub const GOOGLE_MAPS_SELECTORS: MapsSelectors = MapsSelectors {
    results_feed: "[role='feed']",
    result_item: "[role='article']",
    detail_panel: "[role='main']",
    business_name: "h1",
    phone_button: "[data-item-id^='phone']",
    website_button: "[data-item-id='authority']",
    address_button: "[data-item-id='address']",
};
