mod db;
mod measurements;

use std::sync::Mutex;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Mutex::new(db::open(&dir.join("fitness.db"))?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            measurements::add_measurement,
            measurements::edit_measurement,
            measurements::delete_measurement,
            measurements::list_measurements,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start nextcloud fitness");
}
