mod commands;
pub mod db;
pub mod domain;
pub mod logging;
pub mod pipeline;

use commands::validate_search_input;

pub fn run() {
    logging::init();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![validate_search_input])
        .run(tauri::generate_context!())
        .expect("failed to run BizFinder");
}
