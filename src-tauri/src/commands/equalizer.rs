use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

use alloy_core::{
    CommandError, ErrorCode,
    astro::equalizer::{
        ASTROEQ_MAX_BYTES, EqImportPreview, EqPreset, EqPresetDraft, EqPresetEdit,
        EqPresetNamedAction, EqResponsePoint, calculate_response, export_astroeq, parse_astroeq,
    },
    decode_request,
};
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::platform::{FileKind, choose_file, language_is_english};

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
pub async fn preview_astroeq(
    window: WebviewWindow,
) -> Result<Option<EqImportPreview>, CommandError> {
    let app = window.app_handle().clone();
    let english = language_is_english(super::settings::get_settings(app).await?.settings.language);
    let Some(path) = choose_file(window, None, english, FileKind::AstroEq).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || read_preset_file(&path).map(Some))
        .await
        .map_err(|_| ErrorCode::FileFailure)?
}

fn read_preset_file(path: &Path) -> Result<EqImportPreview, CommandError> {
    fn check(metadata: std::fs::Metadata) -> Result<(), CommandError> {
        if !metadata.is_file() || metadata.len() > ASTROEQ_MAX_BYTES as u64 {
            return Err(ErrorCode::InvalidValue.into());
        }
        Ok(())
    }
    check(path.metadata().map_err(|_| ErrorCode::FileFailure)?)?;
    let file = File::open(path).map_err(|_| ErrorCode::FileFailure)?;
    check(file.metadata().map_err(|_| ErrorCode::FileFailure)?)?;
    let mut text = String::new();
    file.take(ASTROEQ_MAX_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::InvalidData {
                ErrorCode::InvalidValue
            } else {
                ErrorCode::FileFailure
            }
        })?;
    let draft = parse_astroeq(&text)?;
    Ok(EqImportPreview { text, draft })
}

#[tauri::command]
pub async fn import_astroeq(app: AppHandle, text: String) -> Result<EqPreset, CommandError> {
    let draft = parse_astroeq(&text)?;
    with_store(app, move |store| store.eq_create(draft)).await
}

#[tauri::command]
pub async fn export_eq_preset(window: WebviewWindow, request: Value) -> Result<bool, CommandError> {
    let app = window.app_handle().clone();
    let key = decode_request(request)?;
    let english = language_is_english(
        super::settings::get_settings(app.clone())
            .await?
            .settings
            .language,
    );
    let Some(path) =
        choose_file(window, Some("preset.astroeq"), english, FileKind::AstroEq).await?
    else {
        return Ok(false);
    };
    let preset = with_store(app, move |store| store.eq_get(key)).await?;
    let text = export_astroeq(EqPresetDraft {
        name: preset.name,
        bands: preset.bands,
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        super::settings::write_selected_file(&path, |file| {
            file.write_all(text.as_bytes())
                .map_err(|_| ErrorCode::FileFailure.into())
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| ErrorCode::FileFailure)?
}

#[tauri::command]
pub fn calculate_eq_response(request: Value) -> Result<Vec<EqResponsePoint>, CommandError> {
    calculate_response(decode_request(request)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::astro::equalizer::factory_presets;

    #[test]
    fn eq_file_preview_validates_size_contents_and_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preset.astroeq");
        let preset = &factory_presets()[0];
        let text = export_astroeq(EqPresetDraft {
            name: "Áudio".into(),
            bands: preset.bands,
        })
        .unwrap();
        std::fs::write(&path, &text).unwrap();
        let preview = read_preset_file(&path).unwrap();
        assert_eq!(preview.text, text);
        assert_eq!(preview.draft.bands, preset.bands);
        for invalid in [
            vec![b' '; ASTROEQ_MAX_BYTES + 1],
            vec![255],
            b"[General]".to_vec(),
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert_eq!(
                read_preset_file(&path).err(),
                Some(ErrorCode::InvalidValue.into())
            );
        }
    }
}
