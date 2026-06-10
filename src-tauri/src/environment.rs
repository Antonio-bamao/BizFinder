use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;

const PATH_LENGTH_LIMIT_WITH_MARGIN: usize = 220;
const MIN_FREE_SPACE_BYTES: u64 = 500 * 1024 * 1024;

pub trait SystemProbe {
    fn free_space_bytes(&self, path: &Path) -> Option<u64>;
    fn chrome_candidates(&self) -> Vec<PathBuf>;
}

pub struct StdSystemProbe;

impl SystemProbe for StdSystemProbe {
    fn free_space_bytes(&self, path: &Path) -> Option<u64> {
        free_space_bytes(path)
    }

    fn chrome_candidates(&self) -> Vec<PathBuf> {
        chrome_candidates()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StartupCheckStatus {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartupCheck {
    pub name: String,
    pub status: StartupCheckStatus,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartupReport {
    pub app_data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub chrome_path: Option<PathBuf>,
    pub checks: Vec<StartupCheck>,
}

impl StartupReport {
    pub fn status_for(&self, name: &str) -> Option<StartupCheckStatus> {
        self.checks
            .iter()
            .find(|check| check.name == name)
            .map(|check| check.status)
    }
}

pub fn run_startup_checks_with_probe(paths: &AppPaths, probe: &impl SystemProbe) -> StartupReport {
    let longest_path_len = paths
        .all_paths()
        .iter()
        .map(|path| path.to_string_lossy().chars().count())
        .max()
        .unwrap_or_default();

    let path_status = if longest_path_len <= PATH_LENGTH_LIMIT_WITH_MARGIN {
        StartupCheckStatus::Pass
    } else {
        StartupCheckStatus::Fail
    };

    let free_space = probe.free_space_bytes(&paths.root);
    let disk_status = match free_space {
        Some(bytes) if bytes >= MIN_FREE_SPACE_BYTES => StartupCheckStatus::Pass,
        Some(_) => StartupCheckStatus::Fail,
        None => StartupCheckStatus::Warn,
    };

    let chrome_path = probe
        .chrome_candidates()
        .into_iter()
        .find(|candidate| candidate.is_file());
    let chrome_status = if chrome_path.is_some() {
        StartupCheckStatus::Pass
    } else {
        StartupCheckStatus::Fail
    };
    let chrome_message = if let Some(path) = &chrome_path {
        format!("Chrome executable found at {}", path.display())
    } else {
        "Chrome executable was not found in known locations or PATH".to_string()
    };

    StartupReport {
        app_data_dir: paths.root.clone(),
        log_dir: paths.logs_dir.clone(),
        chrome_path,
        checks: vec![
            StartupCheck {
                name: "path_length".to_string(),
                status: path_status,
                message: format!(
                    "longest managed path is {longest_path_len} characters; limit with margin is {PATH_LENGTH_LIMIT_WITH_MARGIN}"
                ),
            },
            StartupCheck {
                name: "disk_space".to_string(),
                status: disk_status,
                message: free_space
                    .map(|bytes| format!("{bytes} bytes available near app data directory"))
                    .unwrap_or_else(|| "free disk space could not be determined".to_string()),
            },
            StartupCheck {
                name: "chrome_executable".to_string(),
                status: chrome_status,
                message: chrome_message,
            },
        ],
    }
}

fn chrome_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    for key in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
        if let Some(base) = env::var_os(key) {
            candidates.push(
                PathBuf::from(base)
                    .join("Google")
                    .join("Chrome")
                    .join("Application")
                    .join("chrome.exe"),
            );
        }
    }

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            candidates.push(dir.join(if cfg!(windows) {
                "chrome.exe"
            } else {
                "google-chrome"
            }));
            candidates.push(dir.join("chrome"));
            candidates.push(dir.join("chromium"));
        }
    }

    candidates
}

fn free_space_bytes(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        let drive_name = path.components().next().and_then(|component| {
            let text = component.as_os_str().to_string_lossy();
            text.chars().next().filter(|_| text.contains(':'))
        })?;
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-PSDrive -Name '{drive_name}').Free"),
            ])
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u64>()
            .ok()
    }

    #[cfg(not(windows))]
    {
        let output = Command::new("df").arg("-k").arg(path).output().ok()?;
        if !output.status.success() {
            return None;
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let line = text.lines().nth(1)?;
        let available_kb = line.split_whitespace().nth(3)?.parse::<u64>().ok()?;
        Some(available_kb * 1024)
    }
}
