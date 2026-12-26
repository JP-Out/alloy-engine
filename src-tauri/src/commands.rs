pub mod device_images;
pub mod equalizer;
pub mod inventory;
pub mod settings;

use std::{path::PathBuf, sync::Mutex};

use alloy_core::{CommandError, ErrorCode, HomeViewPreference, ThemePreference, decode_request};
use serde_json::Value;
use tauri::State;

use crate::persistence::PreferenceStore;

/// Channel of this build, derived by the backend from the loaded configuration.
#[tauri::command]
pub fn get_release_channel() -> alloy_core::safety::ReleaseChannel {
    crate::channel::current().channel
}

/// Reports when the window goes out of sight in ways the page does not notice,
/// such as another workspace. Silent where the platform cannot tell.
#[tauri::command]
pub fn watch_window_shown(window: tauri::WebviewWindow, changes: tauri::ipc::Channel<bool>) {
    #[cfg(target_os = "linux")]
    crate::platform::linux::shown::watch(&window, changes);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, changes);
}

#[tauri::command]
pub fn unwatch_window_shown(window: tauri::WebviewWindow, id: u32) {
    #[cfg(target_os = "linux")]
    crate::platform::linux::shown::unwatch(&window, id);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, id);
}

/// Reports who controls the window and whether it is maximized, now and at each
/// change. Silent where the system keeps the controls (REF-074).
#[tauri::command]
pub fn watch_window_frame(
    window: tauri::WebviewWindow,
    changes: tauri::ipc::Channel<alloy_core::window::WindowFrame>,
) {
    #[cfg(target_os = "linux")]
    crate::platform::linux::frame::watch(&window, changes);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, changes);
}

#[tauri::command]
pub fn unwatch_window_frame(window: tauri::WebviewWindow, id: u32) {
    #[cfg(target_os = "linux")]
    crate::platform::linux::frame::unwatch(&window, id);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, id);
}

/// Window controls of the header. Refused where the application does not own
/// them.
#[tauri::command]
pub fn control_window(
    window: tauri::WebviewWindow,
    action: alloy_core::window::WindowAction,
) -> Result<(), CommandError> {
    crate::platform::control_window(&window, action)
}

pub struct Preferences {
    directory: Result<PathBuf, CommandError>,
    store: Mutex<Option<PreferenceStore>>,
}

impl Preferences {
    pub fn new(directory: Result<PathBuf, CommandError>) -> Self {
        Self {
            directory,
            store: Mutex::new(None),
        }
    }
}

impl Preferences {
    pub fn initial_settings(&self) -> alloy_core::settings::GlobalSettings {
        let Ok(directory) = &self.directory else {
            return Default::default();
        };
        let Ok(mut slot) = self.store.lock() else {
            return Default::default();
        };
        if let Ok(store) = PreferenceStore::open(directory) {
            let preferences = store.settings().ok().map(|value| value.settings);
            *slot = Some(store);
            return preferences.unwrap_or_default();
        }
        Default::default()
    }
}

impl Preferences {
    /// Short local access outside the commands. `None` if the store is closed
    /// or the operation fails.
    #[cfg(target_os = "linux")]
    pub fn access<T>(
        &self,
        operation: impl FnOnce(&PreferenceStore) -> Result<T, CommandError>,
    ) -> Option<T> {
        let mut slot = self.store.lock().ok()?;
        if slot.is_none() {
            *slot = PreferenceStore::open(self.directory.as_ref().ok()?).ok();
        }
        operation(slot.as_ref()?).ok()
    }

    /// Records, by name only, the Development variables that a Stable process
    /// ignored (D7). Never their values. Failures stay silent, like the others.
    pub fn record_ignored_variables(&self, names: &[&'static str]) {
        if let Ok(slot) = self.store.lock()
            && let Some(store) = slot.as_ref()
        {
            for name in names {
                let _ = store.record("warning", "stable_ignored_variable", name);
            }
        }
    }
}

#[tauri::command]
pub async fn get_theme_preference(app: tauri::AppHandle) -> Result<ThemePreference, CommandError> {
    with_store(app, |store| store.get_theme()).await
}

#[tauri::command]
pub async fn set_theme_preference(
    app: tauri::AppHandle,
    request: Value,
) -> Result<ThemePreference, CommandError> {
    let update = decode_request(request)?;
    with_store(app, move |store| store.set_theme(update)).await
}

#[tauri::command]
pub async fn get_home_view_preference(
    app: tauri::AppHandle,
) -> Result<HomeViewPreference, CommandError> {
    with_store(app, |store| store.get_home_view()).await
}

#[tauri::command]
pub async fn set_home_view_preference(
    app: tauri::AppHandle,
    request: Value,
) -> Result<HomeViewPreference, CommandError> {
    let update = decode_request(request)?;
    with_store(app, move |store| store.set_home_view(update)).await
}

async fn with_store<T: Send + 'static>(
    app: tauri::AppHandle,
    operation: impl FnOnce(&mut PreferenceStore) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    use tauri::Manager;

    tauri::async_runtime::spawn_blocking(move || {
        let state: State<'_, Preferences> = app.state();
        let directory = state.directory.as_ref().map_err(|error| *error)?;
        let mut store = state.store.lock().map_err(|_| ErrorCode::StorageFailure)?;
        if store.is_none() {
            *store = Some(PreferenceStore::open(directory)?);
        }
        let store = store.as_mut().expect("banco aberto para esta operação");
        let result = operation(store);
        if let Err(error) = &result {
            let code = match error.code {
                ErrorCode::InvalidValue => "invalid_value",
                ErrorCode::StaleRevision => "stale_revision",
                ErrorCode::StorageFailure => "storage_failure",
                ErrorCode::IncompatibleSchema => "incompatible_schema",
                ErrorCode::NewerDatabase => "newer_database",
                ErrorCode::BackupFailure => "backup_failure",
                ErrorCode::SimulationFailure => "simulation_failure",
                ErrorCode::PlatformUnavailable => "platform_unavailable",
                ErrorCode::FileFailure => "file_failure",
                ErrorCode::AutostartFailure => "autostart_failure",
            };
            let _ = store.record("warning", "settings", code);
        }
        result
    })
    .await
    .map_err(|_| ErrorCode::StorageFailure)?
}
