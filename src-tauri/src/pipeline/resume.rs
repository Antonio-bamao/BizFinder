use crate::domain::{PlaceRef, StageError};

const PLACE_CURSOR_PREFIX: &str = "place_index:";

pub fn place_cursor(index: usize) -> String {
    format!("{PLACE_CURSOR_PREFIX}{index}")
}

pub fn places_after_last_cursor(
    places: &[PlaceRef],
    last_cursor: Option<&str>,
) -> Result<Vec<PlaceRef>, StageError> {
    let Some(last_cursor) = last_cursor else {
        return Ok(places.to_vec());
    };

    let last_completed_index = parse_place_cursor(last_cursor)?;
    Ok(places
        .iter()
        .filter(|place| place.index > last_completed_index)
        .cloned()
        .collect())
}

pub fn detect_captcha_challenge(url: &str, page_text: &str) -> bool {
    let normalized_url = url.to_ascii_lowercase();
    let normalized_text = page_text.to_ascii_lowercase();

    normalized_url.contains("google.com/sorry")
        || normalized_url.contains("/sorry/index")
        || normalized_text.contains("unusual traffic")
        || normalized_text.contains("our systems have detected")
        || normalized_text.contains("recaptcha")
        || normalized_text.contains("verify you are not a robot")
}

fn parse_place_cursor(value: &str) -> Result<usize, StageError> {
    if let Some(index) = value.strip_prefix(PLACE_CURSOR_PREFIX) {
        return index
            .parse()
            .map_err(|_| StageError::Parse(format!("invalid place cursor: {value}")));
    }

    if let Some(index) = value.strip_prefix("cursor:") {
        return index
            .parse()
            .map_err(|_| StageError::Parse(format!("invalid legacy cursor: {value}")));
    }

    Err(StageError::Parse(format!(
        "unsupported last_cursor format: {value}"
    )))
}
