use crate::domain::{SearchInput, StageError};
use crate::environment::{run_startup_checks_with_probe, StartupReport, StdSystemProbe};
use crate::paths::AppPaths;

#[tauri::command]
pub fn validate_search_input(input: SearchInput) -> Result<SearchInput, StageError> {
    input.validate()?;
    Ok(input)
}

#[tauri::command]
pub fn run_startup_checks() -> StartupReport {
    let paths = AppPaths::default_local();
    run_startup_checks_with_probe(&paths, &StdSystemProbe)
}
