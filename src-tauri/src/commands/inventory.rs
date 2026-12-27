use alloy_core::{
    CONTRACT_VERSION, CommandError, DeviceId, DeviceSnapshot, ErrorCode, InventorySnapshot,
    InventorySource, ServiceStatus, SessionServices,
    dex::{DexIntent, DexSnapshot},
};
use tauri::{AppHandle, Manager, State, ipc::Channel};

use crate::inventory::Inventory;

#[tauri::command]
pub fn list_inventory(inventory: State<'_, Inventory>) -> InventorySnapshot {
    inventory.snapshot()
}

#[tauri::command]
pub fn refresh_inventory(inventory: State<'_, Inventory>) -> InventorySnapshot {
    inventory.refresh()
}

#[tauri::command]
pub fn watch_inventory(
    inventory: State<'_, Inventory>,
    changes: Channel<InventorySnapshot>,
) -> InventorySnapshot {
    inventory.listen(changes)
}

#[tauri::command]
pub fn unwatch_inventory(inventory: State<'_, Inventory>, id: u32) {
    inventory.unlisten(id);
}

#[tauri::command]
pub fn get_device_snapshot(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
) -> Option<DeviceSnapshot> {
    inventory.snapshot().devices.into_iter().find(|device| {
        device.id == id
            && device.generation == generation
            && device.connection != alloy_core::ConnectionState::Disconnected
    })
}

#[tauri::command]
pub async fn get_session_services(app: AppHandle) -> Result<SessionServices, CommandError> {
    let inventory = app.state::<Inventory>();
    let audio_service = if inventory.source() == InventorySource::Simulation {
        ServiceStatus::Simulated
    } else {
        ServiceStatus::Unknown
    };
    let (notifications, tray) = crate::platform::session_services().await?;
    let audio = inventory.audio();
    Ok(SessionServices {
        contract_version: CONTRACT_VERSION,
        pipewire: audio.pipewire.unwrap_or(audio_service),
        wireplumber: audio.wireplumber.unwrap_or(audio_service),
        notifications,
        tray,
        appearance: ServiceStatus::Available,
        autostart: crate::platform::autostart_status(&app).await?,
        graphical_session: ServiceStatus::Available,
        audio_endpoints: audio.endpoints,
    })
}

#[tauri::command]
pub fn watch_astro(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
    changes: Channel<Option<alloy_core::astro::AstroSnapshot>>,
) -> Option<alloy_core::astro::AstroSnapshot> {
    inventory.watch_astro(id, generation, changes)
}

#[tauri::command]
pub fn unwatch_astro(inventory: State<'_, Inventory>, id: u32) {
    inventory.unwatch_astro(id);
}

/// Identity and lighting reading of a VATA PRO session. Read-only: there is no
/// VATA write command and no raw HID access over IPC.
#[tauri::command]
pub fn watch_vata(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
    read: bool,
    changes: Channel<Option<alloy_core::vata::reading::VataState>>,
) -> Option<alloy_core::vata::reading::VataState> {
    inventory.watch_vata(id, generation, read, changes)
}

#[tauri::command]
pub fn unwatch_vata(inventory: State<'_, Inventory>, id: u32) {
    inventory.unwatch_vata(id);
}

#[tauri::command]
pub fn refresh_vata(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
) -> Option<alloy_core::vata::reading::VataState> {
    inventory.refresh_vata(id, generation)
}

/// One finished Lighting gesture. Validated by the backend against the
/// confirmed snapshot and by the writer (and the helper) against a fresh read.
#[tauri::command]
pub fn apply_vata(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
    revision: u32,
    intent: alloy_core::vata::control::Intent,
) -> Option<alloy_core::vata::reading::VataState> {
    inventory.apply_vata(id, generation, revision, intent)
}

/// Controls of the Logitech DEX (REF-050). Only finished gestures cross the
/// IPC, never HID bytes, and the memory changes only in `save_dex`.
#[tauri::command]
pub fn watch_dex(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
    changes: Channel<Option<DexSnapshot>>,
) -> Option<DexSnapshot> {
    inventory.watch_dex(id, generation, changes)
}

#[tauri::command]
pub fn unwatch_dex(inventory: State<'_, Inventory>, id: u32) {
    inventory.unwatch_dex(id);
}

#[tauri::command]
pub fn refresh_dex(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
) -> Option<DexSnapshot> {
    inventory.refresh_dex(id, generation)
}

#[tauri::command]
pub async fn apply_dex(
    app: AppHandle,
    id: DeviceId,
    generation: u32,
    revision: u32,
    intent: DexIntent,
) -> Result<Option<DexSnapshot>, CommandError> {
    // Waits for the mouse, away from the thread of the window.
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Inventory>()
            .apply_dex(id, generation, revision, intent)
    })
    .await
    .map_err(|_| ErrorCode::PlatformUnavailable.into())
}

#[tauri::command]
pub async fn save_dex(
    app: AppHandle,
    id: DeviceId,
    generation: u32,
    revision: u32,
) -> Result<Option<DexSnapshot>, CommandError> {
    // Waits for the mouse, as `apply_dex`.
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Inventory>().save_dex(id, generation, revision)
    })
    .await
    .map_err(|_| ErrorCode::PlatformUnavailable.into())
}

#[tauri::command]
pub fn set_astro_activity(
    inventory: State<'_, Inventory>,
    window: tauri::WebviewWindow,
    activity: alloy_core::astro::AstroActivity,
) {
    let visible =
        matches!(window.is_visible(), Ok(true)) && matches!(window.is_minimized(), Ok(false));
    inventory.set_astro_activity(if visible {
        activity
    } else {
        alloy_core::astro::AstroActivity::Hidden
    });
}

#[tauri::command]
pub fn start_astro_meter(
    inventory: State<'_, Inventory>,
    window: tauri::WebviewWindow,
    id: DeviceId,
    generation: u32,
    instance: u32,
    changes: Channel<alloy_core::astro::AstroMeterFrame>,
) -> bool {
    let visible = matches!(window.is_visible(), Ok(true))
        && matches!(window.is_minimized(), Ok(false))
        && matches!(window.is_focused(), Ok(true));
    let accepted = visible && inventory.start_astro_meter(id, generation, instance, changes);
    #[cfg(target_os = "linux")]
    if crate::capabilities::process().meter_validation() {
        eprintln!(
            "astro-meter: {}",
            match (visible, accepted) {
                (_, true) => "demand-accepted",
                (true, false) => "demand-rejected",
                (false, false) => "window-not-active",
            }
        );
    }
    accepted
}

#[tauri::command]
pub fn stop_astro_meter(inventory: State<'_, Inventory>, channel_id: u32) {
    inventory.stop_astro_meter(Some(channel_id));
}

/// Explicit user action after a refusal of the shared physical safety.
#[tauri::command]
pub fn retry_astro_hardware(inventory: State<'_, Inventory>) {
    inventory.retry_physical();
}

/// Saves the listed headset settings on an explicit request (REF-058).
#[tauri::command]
pub fn save_astro_settings(
    inventory: State<'_, Inventory>,
    id: DeviceId,
    generation: u32,
    hid_generation: u32,
    accepted: Vec<alloy_core::astro::equalizer::save_preflight::PendingNative>,
) {
    inventory.save_astro_settings(id, generation, hid_generation, accepted);
}

/// A headset setting is being adjusted. Sends nothing to the device.
#[tauri::command]
pub fn postpone_astro_save(inventory: State<'_, Inventory>) {
    inventory.postpone_astro_save();
}

#[tauri::command]
pub async fn apply_astro(
    app: AppHandle,
    request: alloy_core::astro::AstroOperation,
) -> alloy_core::astro::AstroResult {
    let inventory = app.state::<Inventory>();
    #[cfg(target_os = "linux")]
    if let Some(result) = inventory
        .queue_astro_audio(&request)
        .or_else(|| inventory.enqueue_native(&request))
    {
        use alloy_core::astro::AstroOutcome;
        let outcome = tauri::async_runtime::spawn_blocking(move || {
            result.recv().unwrap_or(AstroOutcome::Unknown)
        })
        .await
        .unwrap_or(AstroOutcome::Unknown);
        return inventory.complete_astro_audio(&request, outcome);
    }
    inventory.apply_astro(request)
}
