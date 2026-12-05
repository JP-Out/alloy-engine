use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use alloy_core::{
    CommandError, DeviceId, ErrorCode, decode_request,
    settings::{
        DesktopInfo, DiagnosticEntry, IMPORT_LIMIT, ImportAssociation, LocalDevicePreference,
        PendingImport, SessionRoute, SettingsSnapshot, SettingsUpdate, preview_import,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{Manager, WebviewWindow};

use super::with_store;
use crate::{platform, simulation};

#[derive(Default)]
pub struct ImportDraft {
    sequence: AtomicU32,
    content: Mutex<Option<(u32, u32, Vec<u8>)>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RenameRequest {
    id: DeviceId,
    name: Option<String>,
    expected_revision: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OrderRequest {
    order: Vec<DeviceId>,
    expected_revision: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportRequest {
    token: u32,
    associations: Vec<ImportAssociation>,
}

fn known(id: &DeviceId) -> Result<(), CommandError> {
    if simulation::known_device(id) {
        Ok(())
    } else {
        Err(ErrorCode::InvalidValue.into())
    }
}

#[tauri::command]
pub async fn get_settings(app: tauri::AppHandle) -> Result<SettingsSnapshot, CommandError> {
    with_store(app, |store| store.settings()).await
}

#[tauri::command]
pub async fn update_settings(
    app: tauri::AppHandle,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let update: SettingsUpdate = decode_request(request)?;
    with_store(app, |store| store.update_settings(update)).await
}

#[tauri::command]
pub async fn rename_device(
    app: tauri::AppHandle,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let request: RenameRequest = decode_request(request)?;
    known(&request.id)?;
    with_store(app, move |store| {
        store.rename_device(
            &request.id,
            request.name.as_deref(),
            request.expected_revision,
        )
    })
    .await
}

#[tauri::command]
pub async fn save_device_order(
    app: tauri::AppHandle,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let request: OrderRequest = decode_request(request)?;
    request.order.iter().try_for_each(known)?;
    with_store(app, move |store| {
        store.reorder(&request.order, request.expected_revision)
    })
    .await
}

#[tauri::command]
pub async fn save_session_route(
    app: tauri::AppHandle,
    route: Value,
    accessed: bool,
) -> Result<Vec<LocalDevicePreference>, CommandError> {
    let route = decode_request(route)?;
    if let SessionRoute::Device { id, view } = &route {
        if !simulation::allows_page(id, *view) {
            return Err(ErrorCode::InvalidValue.into());
        }
    } else if accessed {
        return Err(ErrorCode::InvalidValue.into());
    }
    with_store(app, move |store| store.record_route(&route, accessed)).await
}

#[tauri::command]
pub async fn get_desktop_info(window: WebviewWindow) -> Result<DesktopInfo, CommandError> {
    let settings = get_settings(window.app_handle().clone()).await?;
    platform::desktop_info(window, settings.settings).await
}

#[tauri::command]
pub async fn reset_settings(
    app: tauri::AppHandle,
    expected_revision: u32,
    confirmed: bool,
) -> Result<SettingsSnapshot, CommandError> {
    if !confirmed {
        return Err(ErrorCode::InvalidValue.into());
    }
    with_store(app, move |store| {
        let result = store.reset_settings(expected_revision)?;
        let _ = store.record("info", "settings", "settings_reset");
        Ok(result)
    })
    .await
}

fn read_document(path: PathBuf) -> Result<Vec<u8>, CommandError> {
    if !path
        .metadata()
        .map_err(|_| ErrorCode::FileFailure)?
        .is_file()
    {
        return Err(ErrorCode::InvalidValue.into());
    }
    let file = File::open(path).map_err(|_| ErrorCode::FileFailure)?;
    if !file
        .metadata()
        .map_err(|_| ErrorCode::FileFailure)?
        .is_file()
    {
        return Err(ErrorCode::InvalidValue.into());
    }
    let mut payload = Vec::new();
    file.take((IMPORT_LIMIT + 1) as u64)
        .read_to_end(&mut payload)
        .map_err(|_| ErrorCode::FileFailure)?;
    Ok(payload)
}

fn write_document(path: &Path, value: &Value) -> Result<(), CommandError> {
    let parent = path.parent().ok_or(ErrorCode::FileFailure)?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| ErrorCode::FileFailure)?;
    serde_json::to_writer_pretty(temporary.as_file_mut(), value)
        .map_err(|_| ErrorCode::FileFailure)?;
    temporary
        .write_all(b"\n")
        .map_err(|_| ErrorCode::FileFailure)?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|_| ErrorCode::FileFailure)?;
    temporary
        .persist(path)
        .map_err(|_| ErrorCode::FileFailure)?;
    Ok(())
}

#[tauri::command]
pub async fn export_settings(window: WebviewWindow) -> Result<bool, CommandError> {
    let app = window.app_handle().clone();
    let settings = get_settings(app.clone()).await?;
    let Some(path) = platform::choose_json(
        window,
        Some("alloy-settings.json"),
        platform::language_is_english(settings.settings.language),
    )
    .await?
    else {
        return Ok(false);
    };
    with_store(app, move |store| {
        write_document(&path, &store.export_settings()?)?;
        let _ = store.record("info", "settings", "settings_exported");
        Ok(true)
    })
    .await
}

#[tauri::command]
pub async fn preview_settings_import(
    window: WebviewWindow,
) -> Result<Option<PendingImport>, CommandError> {
    let app = window.app_handle().clone();
    let before = get_settings(app.clone()).await?;
    let Some(path) = platform::choose_json(
        window,
        None,
        platform::language_is_english(before.settings.language),
    )
    .await?
    else {
        return Ok(None);
    };
    with_store(app.clone(), move |store| {
        let payload = read_document(path)?;
        let current = store.settings()?;
        let preview = preview_import(&payload, &current.settings)?;
        let pending = app.state::<ImportDraft>();
        let token = pending.sequence.fetch_add(1, Ordering::Relaxed);
        *pending
            .content
            .lock()
            .map_err(|_| ErrorCode::StorageFailure)? = Some((token, current.revision, payload));
        Ok(Some(PendingImport {
            token,
            revision: current.revision,
            preview,
        }))
    })
    .await
}

#[tauri::command]
pub async fn apply_settings_import(
    app: tauri::AppHandle,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let request: ImportRequest = decode_request(request)?;
    request
        .associations
        .iter()
        .try_for_each(|item| known(&item.id))?;
    with_store(app.clone(), move |store| {
        let pending = app.state::<ImportDraft>();
        let mut slot = pending
            .content
            .lock()
            .map_err(|_| ErrorCode::StorageFailure)?;
        let (token, revision, payload) = slot.as_ref().ok_or(ErrorCode::InvalidValue)?;
        if *token != request.token {
            return Err(ErrorCode::StaleRevision.into());
        }
        let preview = preview_import(payload, &store.settings()?.settings)?;
        for association in &request.associations {
            let exception = preview
                .exceptions
                .iter()
                .find(|item| item.reference == association.reference)
                .ok_or(ErrorCode::InvalidValue)?;
            if !simulation::supports_preferences(
                &association.id,
                exception.battery.is_some(),
                exception.keyboard.is_some(),
            ) {
                return Err(ErrorCode::InvalidValue.into());
            }
        }
        let result = store.import_settings(payload, &request.associations, *revision)?;
        *slot = None;
        let _ = store.record("info", "settings", "settings_imported");
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn discard_settings_import(
    app: tauri::AppHandle,
    token: u32,
) -> Result<(), CommandError> {
    let pending = app.state::<ImportDraft>();
    let mut slot = pending
        .content
        .lock()
        .map_err(|_| ErrorCode::StorageFailure)?;
    if slot.as_ref().is_some_and(|entry| entry.0 == token) {
        *slot = None;
    }
    Ok(())
}

#[tauri::command]
pub async fn list_diagnostics(
    app: tauri::AppHandle,
    days: u8,
) -> Result<Vec<DiagnosticEntry>, CommandError> {
    with_store(app, move |store| store.records(days)).await
}

#[tauri::command]
pub async fn export_diagnostics(window: WebviewWindow, days: u8) -> Result<bool, CommandError> {
    let app = window.app_handle().clone();
    let records = list_diagnostics(app.clone(), days).await?;
    let settings = get_settings(app.clone()).await?;
    let Some(path) = platform::choose_json(
        window,
        Some("alloy-diagnostics.json"),
        platform::language_is_english(settings.settings.language),
    )
    .await?
    else {
        return Ok(false);
    };
    with_store(app, move |_| {
        write_document(&path, &json!({ "version": 1, "records": records }))?;
        Ok(true)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::settings::GlobalSettings;

    #[test]
    fn selected_files_round_trip_unicode_and_preserve_existing_target_on_failure() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("settings.json");
        let document = json!({
            "product": "alloy-engine", "version": 1, "preferences": {},
            "exceptions": [{ "reference": "unit-1", "customName": "Áudio 🎧" }],
        });
        std::fs::write(&target, "prior contents").unwrap();
        write_document(&target, &document).unwrap();
        let bytes = read_document(target).unwrap();
        let preview = preview_import(&bytes, &GlobalSettings::default()).unwrap();
        assert_eq!(preview.exceptions[0].custom_name, Some(json!("Áudio 🎧")));

        let unavailable = directory.path().join("directory.json");
        std::fs::create_dir(&unavailable).unwrap();
        assert!(write_document(&unavailable, &document).is_err());
        assert!(unavailable.is_dir());
        assert!(read_document(unavailable).is_err());

        let large = directory.path().join("large.json");
        std::fs::write(&large, vec![b' '; IMPORT_LIMIT * 2]).unwrap();
        let bounded = read_document(large).unwrap();
        assert_eq!(bounded.len(), IMPORT_LIMIT + 1);
        assert!(preview_import(&bounded, &GlobalSettings::default()).is_err());
    }
}
