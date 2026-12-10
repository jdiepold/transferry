mod activity;
mod error;
mod files;
mod local;
mod secrets;
mod servers;
mod sessions;
mod transfers;

use activity::ActivityLog;
use files::Deletions;
use secrets::Secrets;
use sessions::Sessions;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Sessions::default())
        .manage(ActivityLog::default())
        .manage(Secrets::default())
        .manage(Deletions::default())
        .invoke_handler(tauri::generate_handler![
            sessions::connect,
            sessions::disconnect,
            sessions::list_directory,
            local::list_local_directory,
            servers::list_servers,
            servers::save_servers,
            servers::list_ssh_config_hosts,
            secrets::save_secret,
            secrets::forget_secrets,
            files::create_remote_directory,
            files::create_remote_file,
            files::rename_remote,
            files::move_remote,
            files::delete_remote,
            files::cancel_deletion,
            files::create_local_directory,
            files::create_local_file,
            files::rename_local,
            files::move_local,
            files::trash_local,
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
