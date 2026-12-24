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
    CommandError, DeviceId, DeviceModel, ErrorCode, InventorySource, decode_request,
    settings::{
        DesktopInfo, DeviceAppearance, DeviceImageOutcome, DevicePicture, DiagnosticEntry,
        IMPORT_LIMIT, ImportAssociation, LocalDevicePreference, PendingImport, PictureFraming,
        PreferenceOwner, SessionRoute, SettingsSnapshot, SettingsUpdate, preview_import,
        project_model_preferences,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{Manager, WebviewWindow};

use super::with_store;
use crate::{
    device_images::DeviceImages, inventory::Inventory, persistence::PreferenceStore, platform,
};

#[derive(Default)]
pub struct ImportDraft {
    sequence: AtomicU32,
    content: Mutex<Option<(u32, u32, Vec<u8>)>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PersonalizeRequest {
    id: DeviceId,
    name: Option<String>,
    appearance: Option<DeviceAppearance>,
    picture: Option<PictureChoice>,
    expected_revision: u32,
}

/// A imagem guardada ou o rascunho que acabou de ser importado.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PictureChoice {
    id: String,
    active: bool,
    framing: PictureFraming,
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

fn scoped_snapshot(inventory: &Inventory, mut snapshot: SettingsSnapshot) -> SettingsSnapshot {
    snapshot
        .devices
        .retain(|device| inventory.persistent_model(&device.id).is_some());
    if inventory.source() != InventorySource::Simulation {
        project_model_preferences(&mut snapshot, &inventory.snapshot().devices);
    }
    snapshot
        .custom_order
        .retain(|id| inventory.persistent_model(id).is_some());
    if matches!(&snapshot.session_route, Some(SessionRoute::Device { id, .. }) if inventory.persistent_model(id).is_none())
    {
        snapshot.session_route = None;
    }
    snapshot
}

#[tauri::command]
pub async fn get_settings(app: tauri::AppHandle) -> Result<SettingsSnapshot, CommandError> {
    with_store(app.clone(), move |store| {
        Ok(scoped_snapshot(
            &app.state::<Inventory>(),
            store.settings()?,
        ))
    })
    .await
}

/// Executa uma gravação local e devolve o snapshot no escopo do inventário
/// atual, com as preferências de modelo já projetadas.
async fn with_settings_snapshot(
    app: tauri::AppHandle,
    operation: impl FnOnce(&mut PreferenceStore) -> Result<SettingsSnapshot, CommandError>
    + Send
    + 'static,
) -> Result<SettingsSnapshot, CommandError> {
    with_store(app.clone(), move |store| {
        let snapshot = operation(store)?;
        let inventory = app.state::<Inventory>();
        inventory.set_monitoring(snapshot.monitors_headset());
        Ok(scoped_snapshot(&inventory, snapshot))
    })
    .await
}

fn confirm_settings_update(
    policy: &platform::ClosePolicy,
    persisted: Result<SettingsSnapshot, CommandError>,
) -> Result<(SettingsSnapshot, bool), CommandError> {
    let snapshot = persisted?;
    let reconfigure = policy.publish(&snapshot.settings);
    Ok((snapshot, reconfigure))
}

async fn with_settings_update(
    window: WebviewWindow,
    operation: impl FnOnce(&mut PreferenceStore) -> Result<SettingsSnapshot, CommandError>
    + Send
    + 'static,
) -> Result<SettingsSnapshot, CommandError> {
    let app = window.app_handle().clone();
    let (result, reconfigure) = with_store(app.clone(), move |store| {
        let persisted = operation(store);
        let (snapshot, changed) =
            confirm_settings_update(&app.state::<platform::ClosePolicy>(), persisted)?;
        let inventory = app.state::<Inventory>();
        inventory.set_automatic(snapshot.settings.detect_devices);
        inventory.set_monitoring(snapshot.monitors_headset());
        Ok((scoped_snapshot(&inventory, snapshot), changed))
    })
    .await?;
    #[cfg(target_os = "linux")]
    if reconfigure {
        platform::reconcile_close_policy(window).await;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = reconfigure;
    Ok(result)
}

#[tauri::command]
pub async fn update_settings(
    window: WebviewWindow,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let update: SettingsUpdate = decode_request(request)?;
    with_settings_update(window, |store| {
        update_with_autostart(
            store,
            update,
            platform::autostart_registered,
            platform::set_autostart,
        )
    })
    .await
}

/// The registration changes before the preference is stored, so a refusal by
/// the system leaves both as they were (REF-069).
fn update_with_autostart(
    store: &mut PreferenceStore,
    update: SettingsUpdate,
    registered: impl Fn() -> bool,
    set_autostart: impl Fn(bool) -> Result<(), CommandError>,
) -> Result<SettingsSnapshot, CommandError> {
    let Some(requested) = update.patch.get("autostart").and_then(Value::as_bool) else {
        return store.update_settings(update);
    };
    let before = registered();
    set_autostart(requested)?;
    store.update_settings(update).inspect_err(|_| {
        let _ = set_autostart(before);
    })
}

/// Import and reset are already stored when the registration follows them. A
/// refusal is recorded; the settings page shows the registration itself.
fn follow_autostart(store: &PreferenceStore, snapshot: &SettingsSnapshot) {
    if platform::set_autostart(snapshot.settings.autostart).is_err() {
        let _ = store.record("warning", "settings", "autostart_failure");
    }
}

#[tauri::command]
pub async fn copy_autostart_line(window: WebviewWindow) -> Result<(), CommandError> {
    platform::copy_autostart_line(&window)
}

/// Dono das preferências do dispositivo, se o modelo aceita as pedidas.
pub(super) fn preference_owner(
    inventory: &Inventory,
    id: &DeviceId,
    battery: bool,
    keyboard: bool,
) -> Result<PreferenceOwner, CommandError> {
    inventory
        .preference_owner(id)
        .filter(|(model, _)| model.supports_preferences(battery, keyboard))
        .map(|(_, owner)| owner)
        .ok_or(ErrorCode::InvalidValue.into())
}

/// Dono do nome e da aparência; recusa o desenho de outra categoria.
fn personalized_owner(
    inventory: &Inventory,
    id: &DeviceId,
    appearance: Option<DeviceAppearance>,
) -> Result<PreferenceOwner, CommandError> {
    inventory
        .preference_owner(id)
        .filter(|(model, _)| {
            model.supports_preferences(false, false)
                && appearance.is_none_or(|drawing| drawing.fits(*model))
        })
        .map(|(_, owner)| owner)
        .ok_or(ErrorCode::InvalidValue.into())
}

#[tauri::command]
pub async fn personalize_device(
    app: tauri::AppHandle,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let request: PersonalizeRequest = decode_request(request)?;
    let owner = personalized_owner(&app.state::<Inventory>(), &request.id, request.appearance)?;
    with_settings_snapshot(app.clone(), move |store| {
        personalize(store, &app.state::<DeviceImages>(), &owner, &request)
    })
    .await
}

/// Grava a cópia nova antes da transação e apaga a antiga só depois dela: uma
/// falha em qualquer passo mantém a imagem que estava em uso.
fn personalize(
    store: &mut PreferenceStore,
    images: &DeviceImages,
    owner: &PreferenceOwner,
    request: &PersonalizeRequest,
) -> Result<SettingsSnapshot, CommandError> {
    if request
        .picture
        .as_ref()
        .is_some_and(|choice| !choice.framing.is_valid())
    {
        return Err(ErrorCode::InvalidValue.into());
    }
    let saved = store.picture(owner)?;
    let picture = match (&request.picture, saved) {
        (None, _) => None,
        (Some(choice), Some(saved)) if saved.id == choice.id => Some(DevicePicture {
            active: choice.active,
            framing: choice.framing,
            ..saved
        }),
        (Some(choice), _) => Some(DevicePicture {
            id: choice.id.clone(),
            name: images.keep(&choice.id)?,
            active: choice.active,
            framing: choice.framing,
        }),
    };
    let result = store.personalize_device(
        owner.clone(),
        request.name.as_deref(),
        request.appearance,
        picture.as_ref(),
        request.expected_revision,
    );
    sweep_images(store, images);
    if result.is_ok() {
        images.discard();
    }
    result
}

/// Apaga as cópias que nenhuma preferência usa; sem ler o banco, nenhuma.
pub fn sweep_images(store: &PreferenceStore, images: &DeviceImages) {
    if let Ok(used) = store.picture_ids() {
        images.sweep(&used);
    }
}

#[tauri::command]
pub async fn set_device_battery(
    app: tauri::AppHandle,
    id: DeviceId,
    battery: alloy_core::settings::BatteryPreference,
    expected_revision: u32,
) -> Result<SettingsSnapshot, CommandError> {
    let owner = preference_owner(&app.state::<Inventory>(), &id, true, false)?;
    with_settings_snapshot(app, move |store| {
        store.set_device_battery(owner, battery, expected_revision)
    })
    .await
}

#[tauri::command]
pub async fn set_device_keyboard(
    app: tauri::AppHandle,
    id: DeviceId,
    keyboard: alloy_core::settings::KeyboardPreference,
    expected_revision: u32,
) -> Result<SettingsSnapshot, CommandError> {
    let owner = preference_owner(&app.state::<Inventory>(), &id, false, true)?;
    with_settings_snapshot(app, move |store| {
        store.set_device_keyboard(owner, keyboard, expected_revision)
    })
    .await
}

#[tauri::command]
pub async fn set_device_highlight_keys(
    app: tauri::AppHandle,
    id: DeviceId,
    enabled: bool,
    expected_revision: u32,
) -> Result<SettingsSnapshot, CommandError> {
    let owner = preference_owner(&app.state::<Inventory>(), &id, false, true)?;
    with_settings_snapshot(app, move |store| {
        store.set_device_highlight_keys(owner, enabled, expected_revision)
    })
    .await
}

#[tauri::command]
pub async fn save_device_order(
    app: tauri::AppHandle,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let request: OrderRequest = decode_request(request)?;
    if request
        .order
        .iter()
        .any(|id| app.state::<Inventory>().persistent_model(id).is_none())
    {
        return Err(ErrorCode::InvalidValue.into());
    }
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
        if !app
            .state::<Inventory>()
            .persistent_model(id)
            .is_some_and(|model| model.allows_page(*view))
        {
            return Err(ErrorCode::InvalidValue.into());
        }
    } else if accessed {
        return Err(ErrorCode::InvalidValue.into());
    }
    with_store(app.clone(), move |store| {
        let result = store.record_route(&route, accessed)?;
        Ok(result
            .into_iter()
            .filter(|device| {
                app.state::<Inventory>()
                    .persistent_model(&device.id)
                    .is_some()
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn get_desktop_info(window: WebviewWindow) -> Result<DesktopInfo, CommandError> {
    let settings = get_settings(window.app_handle().clone()).await?;
    platform::desktop_info(window, settings.settings).await
}

#[tauri::command]
pub async fn reset_settings(
    window: WebviewWindow,
    expected_revision: u32,
    confirmed: bool,
) -> Result<SettingsSnapshot, CommandError> {
    if !confirmed {
        return Err(ErrorCode::InvalidValue.into());
    }
    let simulation = window.state::<Inventory>().source() == InventorySource::Simulation;
    // Cada modo restaura só o que é seu: a demonstração, as identidades
    // simuladas; o modo real, as preferências por modelo.
    let identities = if simulation {
        crate::simulation::IDENTITIES
    } else {
        &[]
    };
    let app = window.app_handle().clone();
    with_settings_update(window, move |store| {
        let result = store.reset_settings(expected_revision, identities, !simulation)?;
        sweep_images(store, &app.state::<DeviceImages>());
        let _ = store.record("info", "settings", "settings_reset");
        follow_autostart(store, &result);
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
    write_selected_file(path, |file| {
        serde_json::to_writer_pretty(&mut *file, value).map_err(|_| ErrorCode::FileFailure)?;
        file.write_all(b"\n").map_err(|_| ErrorCode::FileFailure)?;
        Ok(())
    })
}

pub(super) fn write_selected_file(
    path: &Path,
    write: impl FnOnce(&mut File) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let parent = path.parent().ok_or(ErrorCode::FileFailure)?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| ErrorCode::FileFailure)?;
    write(temporary.as_file_mut())?;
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
    with_store(app.clone(), move |store| {
        write_document(
            &path,
            &store.export_settings(|id| app.state::<Inventory>().persistent_model(id).is_some())?,
        )?;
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
        app.state::<ImportDraft>().prepare(store, payload).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn apply_settings_import(
    window: WebviewWindow,
    request: Value,
) -> Result<SettingsSnapshot, CommandError> {
    let request: ImportRequest = decode_request(request)?;
    let app = window.app_handle().clone();
    with_settings_update(window, move |store| {
        let before = store.settings()?.settings.autostart;
        let result = app.state::<ImportDraft>().apply(store, request, |id| {
            app.state::<Inventory>().persistent_model(id)
        })?;
        if result.settings.autostart != before {
            follow_autostart(store, &result);
        }
        Ok(result)
    })
    .await
}

impl ImportDraft {
    fn prepare(
        &self,
        store: &PreferenceStore,
        payload: Vec<u8>,
    ) -> Result<PendingImport, CommandError> {
        let current = store.settings()?;
        let preview = preview_import(&payload, &current.settings)?;
        let token = self.sequence.fetch_add(1, Ordering::Relaxed);
        *self.content.lock().map_err(|_| ErrorCode::StorageFailure)? =
            Some((token, current.revision, payload));
        Ok(PendingImport {
            token,
            revision: current.revision,
            preview,
        })
    }

    fn apply(
        &self,
        store: &mut PreferenceStore,
        request: ImportRequest,
        model_for: impl Fn(&DeviceId) -> Option<DeviceModel>,
    ) -> Result<SettingsSnapshot, CommandError> {
        let mut slot = self.content.lock().map_err(|_| ErrorCode::StorageFailure)?;
        let (token, revision, payload) = slot.as_ref().ok_or(ErrorCode::StaleRevision)?;
        if *token != request.token {
            return Err(ErrorCode::StaleRevision.into());
        }

        let current = store.settings()?;
        if current.revision != *revision {
            *slot = None;
            return Err(ErrorCode::StaleRevision.into());
        }
        let preview = preview_import(payload, &current.settings)?;
        for association in &request.associations {
            let model = model_for(&association.id).ok_or(ErrorCode::InvalidValue)?;
            let exception = preview
                .exceptions
                .iter()
                .find(|item| item.reference == association.reference)
                .ok_or(ErrorCode::InvalidValue)?;
            if !model.supports_preferences(
                exception.battery.is_some(),
                exception.keyboard.is_some() || exception.highlight_keys.is_some(),
            ) {
                return Err(ErrorCode::InvalidValue.into());
            }
        }

        let result = store.import_settings(payload, &request.associations, *revision);
        if result.is_ok()
            || result
                .as_ref()
                .is_err_and(|error| error.code == ErrorCode::StaleRevision)
        {
            *slot = None;
        }
        if result.is_ok() {
            let _ = store.record("info", "settings", "settings_imported");
        }
        result
    }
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

/// Records a failed (or recovered) device photo. Only the codes below are
/// written: no path, address or text from the window.
#[tauri::command]
pub async fn report_device_image(
    app: tauri::AppHandle,
    model: DeviceModel,
    outcome: DeviceImageOutcome,
) -> Result<(), CommandError> {
    let (level, component, code) =
        device_image_entry(model, outcome).ok_or(ErrorCode::InvalidValue)?;
    with_store(app, move |store| store.record(level, component, code)).await
}

fn device_image_entry(
    model: DeviceModel,
    outcome: DeviceImageOutcome,
) -> Option<(&'static str, &'static str, &'static str)> {
    let component = match model {
        DeviceModel::AstroA50Gen4PcXbox => "image_astro_a50",
        DeviceModel::RedragonVataProAbnt2 => "image_vata_pro",
        DeviceModel::LogitechSuperlight2Dex => "image_superlight2_dex",
        DeviceModel::Unknown => return None,
    };
    let (level, code) = match outcome {
        DeviceImageOutcome::LoadFailed => ("warning", "load_failed"),
        DeviceImageOutcome::DecodeFailed => ("warning", "decode_failed"),
        DeviceImageOutcome::FrameIncomplete => ("warning", "frame_incomplete"),
        DeviceImageOutcome::TimedOut => ("warning", "timed_out"),
        DeviceImageOutcome::Recovered => ("info", "recovered"),
        DeviceImageOutcome::Unavailable => ("warning", "unavailable"),
    };
    Some((level, component, code))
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
    fn close_policy_follows_confirmation_for_updates_import_and_reset() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let before = store.settings().unwrap();
        let policy = platform::ClosePolicy::new(&before.settings);
        let tray = || SettingsUpdate {
            expected_revision: before.revision,
            patch: json!({ "closeAction": "tray" })
                .as_object()
                .unwrap()
                .clone(),
        };
        assert!(!policy.allows_hide(|| true));

        let (updated, changed) =
            confirm_settings_update(&policy, store.update_settings(tray())).unwrap();
        assert!(changed && policy.allows_hide(|| true));
        assert!(!policy.allows_hide(|| false));

        let quit =
            br#"{"product":"alloy-engine","version":1,"preferences":{"closeAction":"quit"}}"#;
        let (imported, changed) =
            confirm_settings_update(&policy, store.import_settings(quit, &[], updated.revision))
                .unwrap();
        assert!(changed && !policy.allows_hide(|| true));
        // A rejected update must leave the last confirmed close policy in place.
        assert!(confirm_settings_update(&policy, store.update_settings(tray())).is_err());
        assert!(!policy.allows_hide(|| true));

        let tray =
            br#"{"product":"alloy-engine","version":1,"preferences":{"closeAction":"tray"}}"#;
        let (imported, changed) =
            confirm_settings_update(&policy, store.import_settings(tray, &[], imported.revision))
                .unwrap();
        assert!(changed && policy.allows_hide(|| true));

        let (_, changed) = confirm_settings_update(
            &policy,
            store.reset_settings(imported.revision, crate::simulation::IDENTITIES, false),
        )
        .unwrap();
        assert!(changed && !policy.allows_hide(|| true));
    }

    #[test]
    fn a_picture_replaces_the_previous_one_only_after_it_is_saved() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let images = DeviceImages::new(Some(directory.path()));
        let owner = PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox);
        let import = |name: &str| {
            let turn = images.begin();
            let picture = crate::device_images::Picture {
                bytes: name.into(),
                mime: "image/png",
            };
            images.finish(turn, name.into(), picture).unwrap()
        };
        let request = |id: Option<&String>, active, expected_revision| PersonalizeRequest {
            id: DeviceId::from_verified_key("sim-astro-a50-01").unwrap(),
            name: None,
            appearance: None,
            picture: id.map(|id| PictureChoice {
                id: id.clone(),
                active,
                framing: PictureFraming::default(),
            }),
            expected_revision,
        };
        let files = || {
            std::fs::read_dir(directory.path().join("device-images"))
                .unwrap()
                .count()
        };

        let first = import("a.png");
        personalize(&mut store, &images, &owner, &request(Some(&first), true, 0)).unwrap();
        // Voltar ao desenho guarda a imagem, sem outra cópia.
        personalize(
            &mut store,
            &images,
            &owner,
            &request(Some(&first), false, 1),
        )
        .unwrap();
        let saved = store.picture(&owner).unwrap().unwrap();
        assert_eq!((saved.name.as_str(), saved.active), ("a.png", false));

        // O enquadramento vai e volta pelo banco; fora da faixa, nada é gravado.
        let framed = |framing, expected_revision| {
            let mut request = request(Some(&first), false, expected_revision);
            request.picture.as_mut().unwrap().framing = framing;
            request
        };
        let framing = PictureFraming {
            scale: 115,
            rotation: -8,
            x: -120,
            y: 35,
        };
        personalize(&mut store, &images, &owner, &framed(framing, 2)).unwrap();
        let refused = PictureFraming {
            scale: 201,
            ..framing
        };
        assert!(personalize(&mut store, &images, &owner, &framed(refused, 3)).is_err());
        assert_eq!(store.picture(&owner).unwrap().unwrap().framing, framing);

        // Revisão antiga: a imagem anterior continua e a nova não fica no disco.
        let second = import("b.png");
        assert!(
            personalize(
                &mut store,
                &images,
                &owner,
                &request(Some(&second), true, 0)
            )
            .is_err()
        );
        assert_eq!(store.picture(&owner).unwrap().unwrap().id, first);
        assert_eq!(files(), 1);
        assert!(images.serve(&first).is_some());

        // O rascunho sobrevive à falha, e a nova tentativa grava.
        personalize(
            &mut store,
            &images,
            &owner,
            &request(Some(&second), true, 3),
        )
        .unwrap();
        assert_eq!(files(), 1);
        assert!(images.serve(&first).is_none() && images.serve(&second).is_some());

        // Um identificador que não é o guardado nem o rascunho não vale.
        assert!(personalize(&mut store, &images, &owner, &request(Some(&first), true, 4)).is_err());
        assert!(store.reset_settings(0, &[], true).is_err());
        sweep_images(&store, &images);
        assert_eq!(files(), 1);
        personalize(&mut store, &images, &owner, &request(None, false, 4)).unwrap();
        assert_eq!(files(), 0);
    }

    #[test]
    fn restoring_the_real_mode_removes_its_pictures_and_keeps_the_simulated_ones() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let images = DeviceImages::new(Some(directory.path()));
        let unit = DeviceId::from_verified_key("sim-astro-a50-01").unwrap();
        let owners = [
            PreferenceOwner::Unit(unit.clone()),
            PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox),
        ];
        let mut ids = Vec::new();
        for (revision, owner) in owners.iter().enumerate() {
            let picture = crate::device_images::Picture {
                bytes: vec![1],
                mime: "image/jpeg",
            };
            let id = images.finish(images.begin(), "x".into(), picture).unwrap();
            let request = PersonalizeRequest {
                id: unit.clone(),
                name: None,
                appearance: None,
                picture: Some(PictureChoice {
                    id: id.clone(),
                    active: true,
                    framing: PictureFraming::default(),
                }),
                expected_revision: revision as u32,
            };
            personalize(&mut store, &images, owner, &request).unwrap();
            ids.push(id);
        }
        store.reset_settings(2, &[], true).unwrap();
        sweep_images(&store, &images);
        assert!(images.serve(&ids[0]).is_some());
        assert!(images.serve(&ids[1]).is_none());
    }

    #[test]
    fn a_refused_registration_keeps_the_stored_preference() {
        use std::cell::RefCell;
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let revision = store.settings().unwrap().revision;
        let update = |expected_revision, patch: Value| SettingsUpdate {
            expected_revision,
            patch: patch.as_object().unwrap().clone(),
        };
        let on = || json!({ "autostart": true });

        let refused = update_with_autostart(
            &mut store,
            update(revision, on()),
            || false,
            |_| Err(ErrorCode::AutostartFailure.into()),
        );
        assert_eq!(refused.unwrap_err().code, ErrorCode::AutostartFailure);
        assert!(!store.settings().unwrap().settings.autostart);

        let calls = RefCell::new(Vec::new());
        let set = |enabled| {
            calls.borrow_mut().push(enabled);
            Ok(())
        };
        // A stale revision undoes the registration that was already made.
        let stale = update(revision + 9, on());
        assert!(update_with_autostart(&mut store, stale, || false, set).is_err());
        assert_eq!(calls.take(), [true, false]);

        let stored =
            update_with_autostart(&mut store, update(revision, on()), || false, set).unwrap();
        assert!(stored.settings.autostart);
        let other = update(stored.revision, json!({ "startMinimized": true }));
        update_with_autostart(&mut store, other, || true, set).unwrap();
        // Another preference does not touch the registration.
        assert_eq!(calls.take(), [true]);

        // The desktop turned the entry off with the preference still on: the
        // failure returns to the entry, not to the preference.
        let stale = update(revision, on());
        assert!(update_with_autostart(&mut store, stale, || false, set).is_err());
        assert_eq!(calls.take(), [true, false]);
    }

    #[test]
    fn device_image_records_name_the_model_and_refuse_an_unknown_one() {
        let directory = tempfile::tempdir().unwrap();
        let store = PreferenceStore::open(directory.path()).unwrap();
        for (model, outcome) in [
            (
                DeviceModel::RedragonVataProAbnt2,
                DeviceImageOutcome::DecodeFailed,
            ),
            (
                DeviceModel::AstroA50Gen4PcXbox,
                DeviceImageOutcome::Recovered,
            ),
        ] {
            let (level, component, code) = device_image_entry(model, outcome).unwrap();
            store.record(level, component, code).unwrap();
        }
        let records = store.records(1).unwrap();
        let entries: Vec<_> = records
            .iter()
            .map(|entry| {
                (
                    entry.level.as_str(),
                    entry.component.as_str(),
                    entry.code.as_str(),
                )
            })
            .collect();
        assert_eq!(
            entries,
            [
                ("info", "image_astro_a50", "recovered"),
                ("warning", "image_vata_pro", "decode_failed"),
            ]
        );
        assert!(device_image_entry(DeviceModel::Unknown, DeviceImageOutcome::LoadFailed).is_none());
    }

    #[test]
    fn a_conflict_invalidates_only_the_obsolete_import_and_requires_a_new_confirmation() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let mut concurrent = PreferenceStore::open(directory.path()).unwrap();
        let drafts = ImportDraft::default();
        let document = br#"{"product":"alloy-engine","version":1,"preferences":{"theme":"light"},"exceptions":[{"reference":"unit-1","customName":"Novo alias"}]}"#;
        let first = drafts.prepare(&store, document.to_vec()).unwrap();
        let request = |token| ImportRequest {
            token,
            associations: vec![ImportAssociation {
                reference: "unit-1".into(),
                id: DeviceId::from_verified_key("sim-astro-a50-01").unwrap(),
            }],
        };
        let changed = concurrent
            .update_settings(SettingsUpdate {
                expected_revision: first.revision,
                patch: json!({"theme":"dark"}).as_object().unwrap().clone(),
            })
            .unwrap();
        assert_eq!(
            drafts
                .apply(&mut store, request(first.token), crate::simulation::model)
                .unwrap_err()
                .code,
            ErrorCode::StaleRevision
        );
        assert!(drafts.content.lock().unwrap().is_none());
        let current = store.settings().unwrap();
        assert_eq!(current.revision, changed.revision);
        assert_eq!(current.settings.theme, alloy_core::Theme::Dark);
        assert!(current.devices.is_empty());

        let next = drafts.prepare(&store, document.to_vec()).unwrap();
        assert_ne!(next.token, first.token);
        assert_eq!(next.revision, changed.revision);
        assert_eq!(
            drafts
                .apply(&mut store, request(first.token), crate::simulation::model)
                .unwrap_err()
                .code,
            ErrorCode::StaleRevision
        );
        assert_eq!(store.settings().unwrap().revision, next.revision);
        let applied = drafts
            .apply(&mut store, request(next.token), crate::simulation::model)
            .unwrap();
        assert_eq!(applied.settings.theme, alloy_core::Theme::Light);
        assert_eq!(
            applied.devices[0].custom_name.as_deref(),
            Some("Novo alias")
        );
    }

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
