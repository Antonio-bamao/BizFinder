use bizfinder_core::domain::StageError;
use bizfinder_core::pipeline::build_search_url;

#[tokio::test]
async fn build_search_url_trims_and_percent_encodes_query() {
    let url = build_search_url("  Barcelona  ", " camisetas de fútbol ")
        .await
        .expect("valid search url");

    assert_eq!(
        url,
        "https://www.google.com/maps/search/Barcelona%20camisetas%20de%20f%C3%BAtbol"
    );
}

#[tokio::test]
async fn build_search_url_encodes_reserved_characters_in_region_and_keyword() {
    let url = build_search_url("New York/Manhattan", "coffee & tea")
        .await
        .expect("valid search url");

    assert_eq!(
        url,
        "https://www.google.com/maps/search/New%20York%2FManhattan%20coffee%20%26%20tea"
    );
}

#[tokio::test]
async fn build_search_url_rejects_blank_input_before_browser_navigation() {
    assert!(matches!(
        build_search_url("", "shops").await,
        Err(StageError::Validation(_))
    ));
    assert!(matches!(
        build_search_url("Barcelona", "   ").await,
        Err(StageError::Validation(_))
    ));
}

#[tokio::test]
async fn build_search_url_rejects_terms_longer_than_one_hundred_chars() {
    let too_long = "x".repeat(101);

    assert!(matches!(
        build_search_url(&too_long, "shops").await,
        Err(StageError::Validation(_))
    ));
    assert!(matches!(
        build_search_url("Barcelona", &too_long).await,
        Err(StageError::Validation(_))
    ));
}
