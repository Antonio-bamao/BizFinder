pub mod selectors;

use crate::domain::{Business, PlaceRef, StageError};

pub async fn build_search_url(region: &str, keyword: &str) -> Result<String, StageError> {
    if region.trim().is_empty() || keyword.trim().is_empty() {
        return Err(StageError::Validation(
            "region and keyword are required".to_string(),
        ));
    }

    let query = format!("{} {}", region.trim(), keyword.trim()).replace(' ', "+");
    Ok(format!("https://www.google.com/maps/search/{query}"))
}

pub async fn load_page(_url: &str) -> Result<(), StageError> {
    Err(StageError::NotImplemented(
        "CDP page loading will be implemented in M2".to_string(),
    ))
}

pub async fn scroll_results(_target: usize) -> Result<Vec<PlaceRef>, StageError> {
    Err(StageError::NotImplemented(
        "Maps result scrolling will be implemented in M2".to_string(),
    ))
}

pub async fn extract_detail(_place: &PlaceRef) -> Result<Business, StageError> {
    Err(StageError::NotImplemented(
        "Business detail extraction will be implemented in M2".to_string(),
    ))
}
