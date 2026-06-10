pub mod selectors;

use crate::domain::{Business, PlaceRef, StageError};

pub async fn build_search_url(region: &str, keyword: &str) -> Result<String, StageError> {
    let region = validate_search_term("region", region)?;
    let keyword = validate_search_term("keyword", keyword)?;

    let query = percent_encode_path_segment(&format!("{region} {keyword}"));
    Ok(format!("https://www.google.com/maps/search/{query}"))
}

fn validate_search_term<'a>(name: &str, value: &'a str) -> Result<&'a str, StageError> {
    let trimmed = value.trim();
    let count = trimmed.chars().count();

    if count == 0 || count > 100 {
        return Err(StageError::Validation(format!(
            "{name} length must be between 1 and 100 characters"
        )));
    }

    Ok(trimmed)
}

fn percent_encode_path_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{byte:02X}"));
            }
        }
    }

    encoded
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
