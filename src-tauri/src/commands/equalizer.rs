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

use crate::inventory::Inventory;
use alloy_core::{
    Availability, ConnectionState, DeviceId, DeviceModel, InventorySource,
    astro::equalizer::memory::{EqMemoryIntent, EqMemorySnapshot, EqSimulation},
};
use std::sync::Mutex;

#[cfg(target_os = "linux")]
use crate::platform::linux::discovery::MemoryRequest;

#[derive(Default)]
pub struct SimulatedMemory(Mutex<EqSimulation>);

/// Starting an operation needs the visible window; the identity check does not.
fn memory_device(
    window: &WebviewWindow,
    id: &DeviceId,
    generation: u32,
) -> Option<alloy_core::DeviceSnapshot> {
    if !matches!(window.is_visible(), Ok(true)) || !matches!(window.is_minimized(), Ok(false)) {
        return None;
    }
    connected_device(window, id, generation)
}

fn connected_device(
    window: &WebviewWindow,
    id: &DeviceId,
    generation: u32,
) -> Option<alloy_core::DeviceSnapshot> {
    window
        .state::<Inventory>()
        .snapshot()
        .devices
        .into_iter()
        .find(|device| {
            device.id == *id
                && device.generation == generation
                && device.model == DeviceModel::AstroA50Gen4PcXbox
                && device.connection == ConnectionState::Connected
        })
}

#[tauri::command]
pub async fn read_eq_memory(
    window: WebviewWindow,
    id: DeviceId,
    generation: u32,
    observe: Option<bool>,
) -> EqMemorySnapshot {
    let unavailable = EqMemorySnapshot::unavailable;
    let Some(device) = memory_device(&window, &id, generation) else {
        return unavailable(Availability::Disconnected);
    };
    if window.state::<Inventory>().source() == InventorySource::Simulation {
        return window
            .state::<SimulatedMemory>()
            .0
            .lock()
            .unwrap()
            .snapshot();
    }
    #[cfg(target_os = "linux")]
    {
        let request = if observe.unwrap_or(false) {
            MemoryRequest::Observe
        } else {
            MemoryRequest::Read
        };
        physical_memory(&window, device, request).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device, observe);
        unavailable(Availability::NotImplemented)
    }
}

#[tauri::command]
pub async fn change_eq_memory(
    window: WebviewWindow,
    id: DeviceId,
    generation: u32,
    hid_generation: u32,
    expected_revision: u32,
    intent: Value,
) -> Result<EqMemorySnapshot, CommandError> {
    if window.state::<Inventory>().source() != InventorySource::System {
        return Err(ErrorCode::PlatformUnavailable.into());
    }
    let Some(device) = memory_device(&window, &id, generation)
        .filter(|device| device.hid_generation == Some(hid_generation))
    else {
        return Ok(EqMemorySnapshot::unavailable(Availability::Stale));
    };
    #[cfg(target_os = "linux")]
    {
        Ok(physical_memory(
            &window,
            device,
            MemoryRequest::Change {
                revision: expected_revision,
                intent: decode_request(intent)?,
            },
        )
        .await)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device, expected_revision, intent);
        Err(ErrorCode::PlatformUnavailable.into())
    }
}

#[cfg(target_os = "linux")]
async fn physical_memory(
    window: &WebviewWindow,
    device: alloy_core::DeviceSnapshot,
    request: MemoryRequest,
) -> EqMemorySnapshot {
    let unavailable = EqMemorySnapshot::unavailable;
    if device.access == alloy_core::TransportAccess::PermissionDenied {
        return unavailable(Availability::PermissionDenied);
    }
    let Some(hid_generation) = device.hid_generation else {
        return unavailable(Availability::NotImplemented);
    };
    let context = alloy_core::astro::transport::Context {
        device: device.id.clone(),
        usb_generation: device.generation,
        hid_generation,
    };
    let Some(receiver) = window.state::<Inventory>().eq_memory(context, request) else {
        return unavailable(Availability::NotImplemented);
    };
    let result = tauri::async_runtime::spawn_blocking(move || receiver.recv()).await;
    // The worker already decided whether the result is current. Minimizing or hiding
    // the window after the start must not discard an operation already sent, so only
    // the device identity and its USB/HID generations are checked again here.
    let current = connected_device(window, &device.id, device.generation);
    deliver(
        result.ok().and_then(Result::ok),
        current.and_then(|device| device.hid_generation),
        hid_generation,
    )
}

#[cfg(target_os = "linux")]
fn deliver(
    result: Option<EqMemorySnapshot>,
    current_hid_generation: Option<u32>,
    hid_generation: u32,
) -> EqMemorySnapshot {
    if current_hid_generation != Some(hid_generation) {
        return EqMemorySnapshot::unavailable(Availability::Stale);
    }
    result.unwrap_or_else(|| EqMemorySnapshot::unavailable(Availability::CommunicationFailure))
}

#[cfg(all(test, target_os = "linux"))]
mod delivery_tests {
    use super::*;
    use alloy_core::astro::equalizer::memory::demo_memory;

    fn finished() -> EqMemorySnapshot {
        let mut snapshot = EqMemorySnapshot::unavailable(Availability::Available);
        snapshot.memory = Some(demo_memory());
        snapshot
    }

    #[test]
    fn a_result_reaches_the_interface_without_a_visible_window_on_the_same_generation() {
        // No window state is an input: only identity and generations decide.
        assert_eq!(deliver(Some(finished()), Some(7), 7), finished());
    }

    #[test]
    fn a_new_connection_or_a_lost_device_still_discards_the_result() {
        let stale = EqMemorySnapshot::unavailable(Availability::Stale);
        assert_eq!(deliver(Some(finished()), Some(8), 7), stale);
        assert_eq!(deliver(Some(finished()), None, 7), stale);
        assert_eq!(
            deliver(None, Some(7), 7),
            EqMemorySnapshot::unavailable(Availability::CommunicationFailure)
        );
    }
}

/// Names of the slots kept in the Alloy, by the owner of the device preferences.
#[tauri::command]
pub async fn list_eq_slot_names(
    app: AppHandle,
    id: DeviceId,
) -> Result<[Option<String>; 3], CommandError> {
    let owner = slot_owner(&app, &id)?;
    with_store(app, move |store| store.eq_slot_names(&owner)).await
}

/// Renames a slot only in the Alloy. No device command exists for it.
#[tauri::command]
pub async fn rename_eq_slot(
    app: AppHandle,
    id: DeviceId,
    slot: u8,
    name: Option<String>,
) -> Result<[Option<String>; 3], CommandError> {
    let owner = slot_owner(&app, &id)?;
    with_store(app, move |store| {
        store.eq_rename_slot(&owner, slot, name.as_deref())
    })
    .await
}

fn slot_owner(
    app: &AppHandle,
    id: &DeviceId,
) -> Result<alloy_core::settings::PreferenceOwner, CommandError> {
    let inventory = app.state::<Inventory>();
    if !inventory
        .snapshot()
        .devices
        .iter()
        .any(|device| device.id == *id && device.model == DeviceModel::AstroA50Gen4PcXbox)
    {
        return Err(ErrorCode::InvalidValue.into());
    }
    super::settings::preference_owner(&inventory, id, false, false)
}

#[tauri::command]
pub async fn simulate_eq_memory(
    window: WebviewWindow,
    id: DeviceId,
    generation: u32,
    expected_revision: u32,
    intent: Value,
) -> Result<EqMemorySnapshot, CommandError> {
    // Device simulation is refused outright outside the Development channel (D3).
    if !crate::capabilities::process().simulation
        || window.state::<Inventory>().source() != InventorySource::Simulation
        || memory_device(&window, &id, generation).is_none()
    {
        return Err(ErrorCode::PlatformUnavailable.into());
    }
    let intent: EqMemoryIntent = decode_request(intent)?;
    window
        .state::<SimulatedMemory>()
        .0
        .lock()
        .unwrap()
        .operate(expected_revision, intent)
        .map_err(|error| match error {
            alloy_core::operations::OperationError::Stale => ErrorCode::StaleRevision.into(),
            _ => ErrorCode::InvalidValue.into(),
        })
}
