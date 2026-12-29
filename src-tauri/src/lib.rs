mod account;
mod db;
mod goal;
mod library;
mod measurements;
pub mod mhealth;
mod nextcloud;
mod plan;
mod records;
mod sync;
mod webdav;
mod workouts;

use std::{
    sync::{Arc, Mutex},
    thread,
};

use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};
use tauri_plugin_nextcloud_login::Device;

/// Android opens every link in the app's own web view, where the page would replace the app.
fn outside_links<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("outside-links")
        .on_navigation(|webview, url| {
            if !cfg!(target_os = "android") || url.host_str() == Some("tauri.localhost") {
                return true;
            }
            if !matches!(url.scheme(), "http" | "https") {
                return matches!(url.scheme(), "about" | "blob" | "data");
            }
            let device = webview.state::<Arc<dyn Device>>().inner().clone();
            let url = url.to_string();
            // Opening waits for the main thread, which is the one that asks here.
            thread::spawn(move || device.open(&url).ok());
            false
        })
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(outside_links())
        .plugin(tauri_plugin_nextcloud_login::init())
        .plugin(tauri_plugin_rest_timer::init())
        .plugin(tauri_plugin_system_accent::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = db::open(&dir.join("fitness.db"))?;
            // Android's folder for files that stay out of the backup, which has a size limit
            let library = dir.join("no_backup").join("library");
            app.manage(library::Library::new(library, &db));
            app.manage(Mutex::new(db));
            let device = app.state::<Arc<dyn Device>>().inner().clone();
            let agent = nextcloud::agent(!cfg!(debug_assertions));
            app.manage(account::Accounts::new(agent.clone(), device));
            app.manage(sync::Syncer::new(agent));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            account::account_status,
            account::start_login,
            account::cancel_login,
            account::sign_out,
            sync::sync_now,
            sync::sync_status,
            sync::other_account,
            measurements::add_measurement,
            measurements::edit_measurement,
            measurements::delete_measurement,
            measurements::list_measurements,
            goal::get_goal,
            goal::save_goal,
            goal::delete_goal,
            workouts::list_plans,
            workouts::get_plan,
            workouts::save_plan,
            workouts::delete_plan,
            workouts::start_plan,
            workouts::get_active_plan,
            workouts::save_exercise_settings,
            workouts::log_set,
            workouts::undo_set,
            workouts::change_item,
            workouts::finish_workout,
            library::get_library,
            library::get_exercises,
            library::preview_plan,
            library::install_plan,
            library::fetch_drawings,
            library::get_drawing,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start nextcloud fitness");
}
