//! Google Maps DOM selector adapter.
//!
//! Adapted target: Google Maps desktop web.
//! Adapted on: 2026-06-11.
//! Validation scenario: Barcelona / camisetas de futbol search, desktop layout.
//!
//! Keep all Maps selectors in this file so DOM changes do not leak into
//! orchestration, parsing, storage, or UI code.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorKey {
    ResultsFeed,
    ResultItem,
    DetailPanel,
    BusinessName,
    PhoneButton,
    WebsiteButton,
    AddressButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selector {
    pub key: SelectorKey,
    pub css: &'static str,
    pub purpose: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct MapsSelectors {
    pub product: &'static str,
    pub adapted_on: &'static str,
    pub validation_scenario: &'static str,
    pub results_feed: Selector,
    pub result_item: Selector,
    pub detail_panel: Selector,
    pub business_name: Selector,
    pub phone_button: Selector,
    pub website_button: Selector,
    pub address_button: Selector,
}

impl MapsSelectors {
    pub fn get(&self, key: SelectorKey) -> Selector {
        match key {
            SelectorKey::ResultsFeed => self.results_feed,
            SelectorKey::ResultItem => self.result_item,
            SelectorKey::DetailPanel => self.detail_panel,
            SelectorKey::BusinessName => self.business_name,
            SelectorKey::PhoneButton => self.phone_button,
            SelectorKey::WebsiteButton => self.website_button,
            SelectorKey::AddressButton => self.address_button,
        }
    }

    pub fn all(&self) -> [Selector; 7] {
        [
            self.results_feed,
            self.result_item,
            self.detail_panel,
            self.business_name,
            self.phone_button,
            self.website_button,
            self.address_button,
        ]
    }
}

pub const GOOGLE_MAPS_SELECTORS: MapsSelectors = MapsSelectors {
    product: "google_maps_desktop_web",
    adapted_on: "2026-06-11",
    validation_scenario: "Barcelona / camisetas de futbol desktop search",
    results_feed: Selector {
        key: SelectorKey::ResultsFeed,
        css: "[role='feed']",
        purpose: "scrollable search results feed",
    },
    result_item: Selector {
        key: SelectorKey::ResultItem,
        css: "[role='article']",
        purpose: "single place result in the feed",
    },
    detail_panel: Selector {
        key: SelectorKey::DetailPanel,
        css: "[role='main']",
        purpose: "place detail panel after opening a result",
    },
    business_name: Selector {
        key: SelectorKey::BusinessName,
        css: "h1",
        purpose: "business display name in the detail panel",
    },
    phone_button: Selector {
        key: SelectorKey::PhoneButton,
        css: "[data-item-id^='phone']",
        purpose: "phone action button in the detail panel",
    },
    website_button: Selector {
        key: SelectorKey::WebsiteButton,
        css: "[data-item-id='authority']",
        purpose: "website action button in the detail panel",
    },
    address_button: Selector {
        key: SelectorKey::AddressButton,
        css: "[data-item-id='address']",
        purpose: "address action button in the detail panel",
    },
};
