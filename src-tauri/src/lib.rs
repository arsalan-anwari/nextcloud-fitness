mod db;
mod goal;
mod measurements;
pub mod mhealth;
mod plan;
mod workouts;

use std::sync::Mutex;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_rest_timer::init())
        .plugin(tauri_plugin_system_accent::init())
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
