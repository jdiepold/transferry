mod activity;
mod error;
mod local;
mod servers;
mod sessions;
mod transfers;

use activity::ActivityLog;
use sessions::Sessions;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Sessions::default())
        .manage(ActivityLog::default())
        .invoke_handler(tauri::generate_handler![
            sessions::connect,
            sessions::disconnect,
            sessions::list_directory,
            local::list_local_directory,
            servers::list_servers,
            servers::save_servers,
            transfers::upload,
            transfers::download,
            transfers::resume_transfer,
            transfers::cancel_transfer,
            activity::activity_log,
            activity::clear_activity_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Transferry");
}
