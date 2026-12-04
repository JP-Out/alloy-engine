use std::{path::PathBuf, sync::Mutex};

use alloy_core::{CommandError, ErrorCode, InventorySnapshot, ThemePreference, decode_request};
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

#[tauri::command]
pub fn foundation_snapshot(scenario: Value) -> Result<InventorySnapshot, CommandError> {
    simulation::snapshot(decode_request(scenario)?)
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

async fn with_store(
    app: tauri::AppHandle,
    operation: impl FnOnce(&mut PreferenceStore) -> Result<ThemePreference, CommandError>
    + Send
    + 'static,
) -> Result<ThemePreference, CommandError> {
    use tauri::Manager;

    tauri::async_runtime::spawn_blocking(move || {
        let state: State<'_, Preferences> = app.state();
        let directory = state.directory.as_ref().map_err(|error| *error)?;
        let mut store = state.store.lock().map_err(|_| ErrorCode::StorageFailure)?;
        if store.is_none() {
            *store = Some(PreferenceStore::open(directory)?);
        }
        operation(store.as_mut().expect("banco aberto para esta operação"))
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
        let snapshot = foundation_snapshot(json!("present")).unwrap();
        let wire = serde_json::to_value(snapshot).unwrap();
        assert_eq!(wire["contractVersion"], 1);
        assert_eq!(wire["source"], "simulation");
        assert_eq!(
            wire["devices"][0]["capabilities"][0]["value"]["kind"],
            "battery_percent"
        );
        assert_eq!(wire["devices"][1]["capabilities"][0]["canWrite"], false);
        assert_eq!(
            foundation_snapshot(json!("hardware")),
            Err(ErrorCode::InvalidValue.into())
        );
        assert_eq!(
            foundation_snapshot(json!("failure")),
            Err(ErrorCode::SimulationFailure.into())
        );
    }
}
