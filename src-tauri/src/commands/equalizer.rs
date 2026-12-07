use alloy_core::{
    CommandError,
    astro::equalizer::{
        EqPreset, EqPresetDraft, EqPresetEdit, EqPresetNamedAction, EqResponsePoint,
        calculate_response, export_astroeq, parse_astroeq,
    },
    decode_request,
};
use serde_json::Value;
use tauri::AppHandle;

use super::with_store;

#[tauri::command]
pub async fn list_eq_presets(app: AppHandle) -> Result<Vec<EqPreset>, CommandError> {
    with_store(app, |store| store.eq_presets()).await
}

#[tauri::command]
pub async fn create_eq_preset(app: AppHandle, request: Value) -> Result<EqPreset, CommandError> {
    let draft = decode_request(request)?;
    with_store(app, move |store| store.eq_create(draft)).await
}

#[tauri::command]
pub async fn edit_eq_preset(app: AppHandle, request: Value) -> Result<EqPreset, CommandError> {
    let EqPresetEdit { preset, bands } = decode_request(request)?;
    with_store(app, move |store| store.eq_edit(preset, bands)).await
}

#[tauri::command]
pub async fn rename_eq_preset(app: AppHandle, request: Value) -> Result<EqPreset, CommandError> {
    let EqPresetNamedAction { preset, name } = decode_request(request)?;
    with_store(app, move |store| store.eq_rename(preset, &name)).await
}

#[tauri::command]
pub async fn duplicate_eq_preset(app: AppHandle, request: Value) -> Result<EqPreset, CommandError> {
    let EqPresetNamedAction { preset, name } = decode_request(request)?;
    with_store(app, move |store| store.eq_duplicate(preset, &name)).await
}

#[tauri::command]
pub async fn delete_eq_preset(app: AppHandle, request: Value) -> Result<(), CommandError> {
    let key = decode_request(request)?;
    with_store(app, move |store| store.eq_delete(key)).await
}

#[tauri::command]
pub fn preview_astroeq(text: String) -> Result<EqPresetDraft, CommandError> {
    parse_astroeq(&text)
}

#[tauri::command]
pub async fn import_astroeq(app: AppHandle, text: String) -> Result<EqPreset, CommandError> {
    let draft = parse_astroeq(&text)?;
    with_store(app, move |store| store.eq_create(draft)).await
}

#[tauri::command]
pub async fn export_eq_preset(app: AppHandle, request: Value) -> Result<String, CommandError> {
    let key = decode_request(request)?;
    let preset = with_store(app, move |store| store.eq_get(key)).await?;
    export_astroeq(EqPresetDraft {
        name: preset.name,
        bands: preset.bands,
    })
}

#[tauri::command]
pub fn calculate_eq_response(request: Value) -> Result<Vec<EqResponsePoint>, CommandError> {
    calculate_response(decode_request(request)?)
}
