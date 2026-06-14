use std::path::{Path, PathBuf};

use bizfinder_core::domain::{SearchInput, StageError};
use bizfinder_core::environment::SystemProbe;
use bizfinder_core::paths::AppPaths;
use bizfinder_core::pipeline::runner::browser_options_for_runner_with_probe;

#[test]
fn runner_rejects_overlong_managed_paths_before_browser_start() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let chrome = temp_dir.path().join("chrome.exe");
    std::fs::write(&chrome, "").expect("chrome fixture");
    let long_base = PathBuf::from(format!(
        r"C:\{}",
        "nested-directory-name-that-is-too-long\\".repeat(10)
    ));
    let paths = AppPaths::from_local_data_base(long_base);
    let probe = FakeProbe {
        free_space_bytes: Some(1024 * 1024 * 1024),
        chrome_candidates: vec![chrome],
    };

    let error = browser_options_for_runner_with_probe(
        &paths,
        &probe,
        temp_dir.path().join("pipeline.jsonl").as_path(),
        7,
        &search_input(),
    )
    .expect_err("overlong path must block browser startup");

    assert!(matches!(error, StageError::Navigation(_)));
    assert!(error.to_string().contains("path is too long"));
}

#[test]
fn runner_rejects_zero_free_disk_space_before_browser_start() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let chrome = temp_dir.path().join("chrome.exe");
    std::fs::write(&chrome, "").expect("chrome fixture");
    let paths = AppPaths::from_local_data_base(temp_dir.path().to_path_buf());
    let probe = FakeProbe {
        free_space_bytes: Some(0),
        chrome_candidates: vec![chrome],
    };

    let error = browser_options_for_runner_with_probe(
        &paths,
        &probe,
        temp_dir.path().join("pipeline.jsonl").as_path(),
        8,
        &search_input(),
    )
    .expect_err("zero disk space must block browser startup");

    assert!(matches!(error, StageError::Navigation(_)));
    assert!(error.to_string().contains("not enough free disk space"));
}

fn search_input() -> SearchInput {
    SearchInput {
        region: "Barcelona".to_string(),
        keyword: "camisetas de futbol".to_string(),
        target_count: 2,
        visible_browser: false,
    }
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
