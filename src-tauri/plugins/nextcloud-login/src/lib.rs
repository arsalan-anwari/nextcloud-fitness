#[cfg(target_os = "android")]
use std::collections::HashMap;
use std::{error::Error, sync::Arc};

use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Waits for the Android main thread, so never call it from there.
pub trait Device: Send + Sync {
    /// None as well when the stored data cannot be decrypted on this phone
    fn load(&self) -> Result<Option<String>>;
    fn save(&self, data: &str) -> Result<()>;
    fn clear(&self) -> Result<()>;
    fn open(&self, url: &str) -> Result<()>;
}

#[cfg(target_os = "android")]
impl<R: Runtime> Device for tauri::plugin::PluginHandle<R> {
    fn load(&self) -> Result<Option<String>> {
        Ok(self.run_mobile_plugin("load", ())?)
    }

    fn save(&self, data: &str) -> Result<()> {
        Ok(self.run_mobile_plugin("save", HashMap::from([("data", data)]))?)
    }

    fn clear(&self) -> Result<()> {
        Ok(self.run_mobile_plugin("clear", ())?)
    }

    fn open(&self, url: &str) -> Result<()> {
        Ok(self.run_mobile_plugin("open", HashMap::from([("url", url)]))?)
    }
}

#[cfg(not(target_os = "android"))]
struct Desktop;

#[cfg(not(target_os = "android"))]
impl Device for Desktop {
    fn load(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn save(&self, _data: &str) -> Result<()> {
        Err("the account is only stored on Android".into())
    }

    fn clear(&self) -> Result<()> {
        Ok(())
    }

    fn open(&self, _url: &str) -> Result<()> {
        Err("the login page only opens on Android".into())
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("nextcloud-login")
        .setup(|app, _api| {
            #[cfg(target_os = "android")]
            let device =
                _api.register_android_plugin("nl.anwari.fitness.login", "NextcloudLoginPlugin")?;
            #[cfg(not(target_os = "android"))]
            let device = Desktop;
            app.manage::<Arc<dyn Device>>(Arc::new(device));
            Ok(())
        })
        .build()
}
