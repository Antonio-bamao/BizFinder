pub mod commands;
pub mod db;
pub mod domain;
pub mod environment;
pub mod logging;
pub mod paths;
pub mod pipeline;
pub mod quota;

use commands::{
    export_business_results_csv, export_business_results_xlsx, get_job_progress,
    list_business_results, list_job_history, list_recent_stage_events, open_export_parent_dir,
    pause_collection_job, resume_collection_job, reveal_export_file, run_startup_checks,
    select_export_path, start_collection_job, validate_search_input,
};

pub fn run() {
    logging::init();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            validate_search_input,
            run_startup_checks,
            start_collection_job,
            pause_collection_job,
            resume_collection_job,
            get_job_progress,
            list_job_history,
            list_business_results,
            export_business_results_csv,
            export_business_results_xlsx,
            open_export_parent_dir,
            select_export_path,
            reveal_export_file,
            list_recent_stage_events
        ])
        .run(tauri::generate_context!())
        .expect("failed to run BizFinder");
}
