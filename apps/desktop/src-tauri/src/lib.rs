mod error;
mod sessions;

use sessions::Sessions;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(Sessions::default())
        .invoke_handler(tauri::generate_handler![
            sessions::connect,
            sessions::disconnect,
            sessions::list_directory,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Transferry");
}
