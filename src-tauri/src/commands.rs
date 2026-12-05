pub mod settings;

use std::{path::PathBuf, sync::Mutex};

use alloy_core::{
    CommandError, ErrorCode, HomeViewPreference, InventorySnapshot, SimulationScenario,
    ThemePreference, decode_request,
};
use serde_json::Value;
use tauri::State;

use crate::{persistence::PreferenceStore, simulation};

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

pub struct SimulationOverride(pub Option<SimulationScenario>);

#[tauri::command]
pub fn foundation_snapshot(
    scenario: Value,
    configured: State<'_, SimulationOverride>,
) -> Result<InventorySnapshot, CommandError> {
    inventory_for_request(scenario, configured.0)
}

fn inventory_for_request(
    request: Value,
    configured: Option<SimulationScenario>,
) -> Result<InventorySnapshot, CommandError> {
    let requested = decode_request(request)?;
    simulation::snapshot(configured.unwrap_or(requested))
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
                ErrorCode::SimulationFailure => "simulation_failure",
                ErrorCode::PlatformUnavailable => "platform_unavailable",
                ErrorCode::FileFailure => "file_failure",
            };
            let _ = store.record("warning", "settings", code);
        }
        result
    })
    .await
    .map_err(|_| ErrorCode::StorageFailure)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_scenario_and_serializes_source() {
        let snapshot = inventory_for_request(json!("present"), None).unwrap();
        let wire = serde_json::to_value(snapshot).unwrap();
        assert_eq!(wire["contractVersion"], alloy_core::CONTRACT_VERSION);
        assert_eq!(wire["source"], "simulation");
        assert_eq!(wire["devices"][0]["transport"], "wireless");
        assert_eq!(wire["devices"][1]["transport"], "usb");
        assert!(
            inventory_for_request(json!("present"), Some(SimulationScenario::Absent))
                .unwrap()
                .devices
                .is_empty()
        );
        assert_eq!(
            wire["devices"][0]["capabilities"][0]["value"]["kind"],
            "battery_percent"
        );
        assert_eq!(wire["devices"][1]["capabilities"][0]["canWrite"], false);
        assert_eq!(
            inventory_for_request(json!("hardware"), Some(SimulationScenario::Absent)),
            Err(ErrorCode::InvalidValue.into())
        );
        assert_eq!(
            inventory_for_request(json!("failure"), None),
            Err(ErrorCode::SimulationFailure.into())
        );
    }
}
