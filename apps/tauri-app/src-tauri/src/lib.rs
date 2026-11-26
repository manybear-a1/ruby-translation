pub mod commands;
pub mod models;
pub mod state;

use crate::state::AppState;
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = models::resolve_data_dir(app.handle())?;
            let db_path = models::initialize_database(app.handle())?;
            let models_dir = data_dir.join("models");
            let state = Arc::new(AppState::new(data_dir, db_path, models_dir));
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_status,
            commands::list_models,
            commands::download_model,
            commands::select_plamo_model,
            commands::set_memory_saver,
            commands::analyze_text,
            commands::cancel_analysis,
            commands::translate_span_on_demand,
            commands::translate_sentence_on_demand,
            commands::toggle_known_word,
            commands::list_known_words,
            commands::read_local_text_file,
            commands::consume_pending_shared_text,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
