use std::env;
use std::path::PathBuf;

pub const APP_DIR_NAME: &str = "BizFinder";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub root: PathBuf,
    pub logs_dir: PathBuf,
    pub data_dir: PathBuf,
    pub sqlite_path: PathBuf,
    pub browser_profile_dir: PathBuf,
    pub exports_dir: PathBuf,
}

impl AppPaths {
    pub fn default_local() -> Self {
        Self::from_local_data_base(default_local_data_base())
    }

    pub fn from_local_data_base(base: PathBuf) -> Self {
        let root = base.join(APP_DIR_NAME);
        let logs_dir = root.join("logs");
        let data_dir = root.join("data");
        let sqlite_path = data_dir.join("bizfinder.sqlite3");
        let browser_profile_dir = root.join("browser-profile");
        let exports_dir = root.join("exports");

        Self {
            root,
            logs_dir,
            data_dir,
            sqlite_path,
            browser_profile_dir,
            exports_dir,
        }
    }

    pub fn all_paths(&self) -> [&PathBuf; 5] {
        [
            &self.root,
            &self.logs_dir,
            &self.sqlite_path,
            &self.browser_profile_dir,
            &self.exports_dir,
        ]
    }
}

fn default_local_data_base() -> PathBuf {
    if let Some(path) = env::var_os("LOCALAPPDATA") {
        return PathBuf::from(path);
    }

    if let Some(path) = env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(path);
    }

    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support");
    }

    env::temp_dir()
}
