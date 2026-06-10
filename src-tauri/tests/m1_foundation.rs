use std::path::{Path, PathBuf};

use bizfinder_core::environment::{run_startup_checks_with_probe, StartupCheckStatus, SystemProbe};
use bizfinder_core::logging::{append_stage_event, StageEvent, StageOutcome};
use bizfinder_core::paths::AppPaths;

#[test]
fn app_paths_are_rooted_under_short_local_app_data_base() {
    let base = PathBuf::from(r"C:\Users\tester\AppData\Local");
    let paths = AppPaths::from_local_data_base(base.clone());

    assert_eq!(paths.root, base.join("BizFinder"));
    assert_eq!(paths.logs_dir, base.join("BizFinder").join("logs"));
    assert_eq!(
        paths.sqlite_path,
        base.join("BizFinder")
            .join("data")
            .join("bizfinder.sqlite3")
    );
    assert!(paths.browser_profile_dir.ends_with("browser-profile"));
}

#[test]
fn append_stage_event_writes_required_structured_fields() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("bizfinder.jsonl");
    let event = StageEvent {
        job_id: 42,
        stage: "scroll_results".to_string(),
        place_index: Some(7),
        outcome: StageOutcome::Error,
        error: Some("selector missing: result item".to_string()),
    };

    append_stage_event(&log_file, &event).expect("append log event");

    let content = std::fs::read_to_string(log_file).expect("read log");
    assert!(content.contains(r#""job_id":42"#));
    assert!(content.contains(r#""stage":"scroll_results""#));
    assert!(content.contains(r#""place_index":7"#));
    assert!(content.contains(r#""outcome":"error""#));
}

#[test]
fn startup_checks_fail_when_path_too_long_disk_low_and_chrome_missing() {
    let very_long_base = PathBuf::from(format!(
        r"C:\{}",
        "nested-directory-name-that-is-too-long\\".repeat(10)
    ));
    let paths = AppPaths::from_local_data_base(very_long_base);
    let probe = FakeProbe {
        free_space_bytes: Some(128 * 1024 * 1024),
        chrome_candidates: vec![],
    };

    let report = run_startup_checks_with_probe(&paths, &probe);

    assert_eq!(
        report.status_for("path_length"),
        Some(StartupCheckStatus::Fail)
    );
    assert_eq!(
        report.status_for("disk_space"),
        Some(StartupCheckStatus::Fail)
    );
    assert_eq!(
        report.status_for("chrome_executable"),
        Some(StartupCheckStatus::Fail)
    );
}

#[test]
fn startup_checks_pass_with_short_paths_enough_disk_and_existing_chrome() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let chrome = temp_dir.path().join("chrome.exe");
    std::fs::write(&chrome, "").expect("chrome fixture");
    let paths = AppPaths::from_local_data_base(temp_dir.path().to_path_buf());
    let probe = FakeProbe {
        free_space_bytes: Some(1024 * 1024 * 1024),
        chrome_candidates: vec![chrome],
    };

    let report = run_startup_checks_with_probe(&paths, &probe);

    assert_eq!(
        report.status_for("path_length"),
        Some(StartupCheckStatus::Pass)
    );
    assert_eq!(
        report.status_for("disk_space"),
        Some(StartupCheckStatus::Pass)
    );
    assert_eq!(
        report.status_for("chrome_executable"),
        Some(StartupCheckStatus::Pass)
    );
}

struct FakeProbe {
    free_space_bytes: Option<u64>,
    chrome_candidates: Vec<PathBuf>,
}

impl SystemProbe for FakeProbe {
    fn free_space_bytes(&self, _path: &Path) -> Option<u64> {
        self.free_space_bytes
    }

    fn chrome_candidates(&self) -> Vec<PathBuf> {
        self.chrome_candidates.clone()
    }
}
