use tauri::{
    Runtime,
    plugin::{Builder, TauriPlugin},
};

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("system-accent")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("nl.anwari.fitness.accent", "SystemAccentPlugin")?;
            Ok(())
        })
        .build()
}
