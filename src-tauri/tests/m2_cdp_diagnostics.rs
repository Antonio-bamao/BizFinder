use bizfinder_core::logging::{
    append_browser_diagnostic_event, BrowserDiagnosticEvent, BrowserDiagnosticLevel,
    BrowserDiagnosticSource,
};

#[test]
fn appends_console_diagnostic_event_as_jsonl() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("browser.jsonl");
    let event = BrowserDiagnosticEvent {
        job_id: 42,
        stage: "load_page".to_string(),
        place_index: Some(3),
        source: BrowserDiagnosticSource::Console,
        level: BrowserDiagnosticLevel::Error,
        message: "Maps boot failed".to_string(),
        url: Some("https://www.google.com/maps/search/Barcelona".to_string()),
        line_number: Some(12),
        column_number: Some(8),
    };

    append_browser_diagnostic_event(&log_file, &event).expect("append browser diagnostic");

    let content = std::fs::read_to_string(log_file).expect("read browser log");
    assert!(content.contains(r#""job_id":42"#));
    assert!(content.contains(r#""stage":"load_page""#));
    assert!(content.contains(r#""place_index":3"#));
    assert!(content.contains(r#""source":"console""#));
    assert!(content.contains(r#""level":"error""#));
    assert!(content.contains(r#""message":"Maps boot failed""#));
}

#[test]
fn appends_page_error_diagnostic_event_as_jsonl() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("browser.jsonl");
    let event = BrowserDiagnosticEvent {
        job_id: 42,
        stage: "extract_detail".to_string(),
        place_index: None,
        source: BrowserDiagnosticSource::PageError,
        level: BrowserDiagnosticLevel::Error,
        message: "Uncaught TypeError: undefined is not a function".to_string(),
        url: Some("https://www.google.com/maps/place/foo".to_string()),
        line_number: Some(99),
        column_number: Some(4),
    };

    append_browser_diagnostic_event(&log_file, &event).expect("append browser diagnostic");

    let content = std::fs::read_to_string(log_file).expect("read browser log");
    assert!(content.contains(r#""source":"page_error""#));
    assert!(content.contains(r#""level":"error""#));
    assert!(content.contains("Uncaught TypeError"));
}
