use crate::domain::{SearchInput, StageError};

#[tauri::command]
pub fn validate_search_input(input: SearchInput) -> Result<SearchInput, StageError> {
    input.validate()?;
    Ok(input)
}
