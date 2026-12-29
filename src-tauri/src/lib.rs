mod account;
mod db;
mod goal;
mod measurements;
pub mod mhealth;
mod nextcloud;
mod plan;
mod records;
mod sync;
mod webdav;
mod workouts;

use std::sync::{Arc, Mutex};

use tauri::Manager;
use tauri_plugin_nextcloud_login::Device;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_nextcloud_login::init())
        .plugin(tauri_plugin_rest_timer::init())
        .plugin(tauri_plugin_system_accent::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Mutex::new(db::open(&dir.join("fitness.db"))?));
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
        ])
        .run(tauri::generate_context!())
        .expect("failed to start nextcloud fitness");
}
