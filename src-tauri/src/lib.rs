#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_system_accent::init())
        .run(tauri::generate_context!())
        .expect("failed to start nextcloud fitness");
}
