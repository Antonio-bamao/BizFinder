pub mod commands;
pub mod db;
pub mod domain;
pub mod environment;
pub mod logging;
pub mod paths;
pub mod pipeline;

use commands::{
    pause_collection_job, resume_collection_job, run_startup_checks, start_collection_job,
    validate_search_input,
};

pub fn run() {
    logging::init();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            validate_search_input,
            run_startup_checks,
            start_collection_job,
            pause_collection_job,
            resume_collection_job
        ])
        .run(tauri::generate_context!())
        .expect("failed to run BizFinder");
}
