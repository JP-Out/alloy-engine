#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod inventory;
mod persistence;
mod platform;
mod simulation;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let directory = app
                .path()
                .app_local_data_dir()
                .map_err(|_| alloy_core::ErrorCode::StorageFailure.into());
            let recovery_directory = directory.as_ref().ok().cloned();
            #[cfg(target_os = "linux")]
            platform::linux::safety::set_process_channel(
                alloy_core::safety::ReleaseChannel::from_identifier(&app.config().identifier),
            );
            let preferences = commands::Preferences::new(directory);
            let initial = preferences.initial_settings();
            app.manage(preferences);
            app.manage(platform::ClosePolicy::new(&initial));
            app.manage(commands::settings::ImportDraft::default());
            app.manage(commands::equalizer::SimulatedMemory::default());
            let scenario = std::env::var_os("ALLOY_SIMULATION_SCENARIO").map(|raw| {
                raw.into_string()
                    .ok()
                    .and_then(|raw| alloy_core::decode_request(serde_json::Value::String(raw)).ok())
                    .unwrap_or(alloy_core::SimulationScenario::Failure)
            });
            app.manage(inventory::Inventory::new(
                scenario,
                initial.detect_devices,
                recovery_directory,
            ));

            let window = app
                .get_webview_window("main")
                .ok_or("janela principal ausente")?;
            platform::prepare_window(&window, &initial);
            window.show()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Focused(false))
                && let Some(inventory) = window.try_state::<inventory::Inventory>()
            {
                inventory.stop_astro_meter(None);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                platform::close_requested(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::inventory::list_inventory,
            commands::inventory::refresh_inventory,
            commands::inventory::watch_inventory,
            commands::inventory::unwatch_inventory,
            commands::inventory::get_device_snapshot,
            commands::inventory::watch_astro,
            commands::inventory::unwatch_astro,
            commands::inventory::set_astro_activity,
            commands::inventory::start_astro_meter,
            commands::inventory::stop_astro_meter,
            commands::inventory::apply_astro,
            commands::inventory::retry_astro_hardware,
            commands::inventory::get_session_services,
            commands::get_theme_preference,
            commands::set_theme_preference,
            commands::get_home_view_preference,
            commands::set_home_view_preference,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::rename_device,
            commands::settings::set_device_battery,
            commands::settings::save_device_order,
            commands::settings::save_session_route,
            commands::settings::get_desktop_info,
            commands::settings::reset_settings,
            commands::settings::export_settings,
            commands::settings::preview_settings_import,
            commands::settings::apply_settings_import,
            commands::settings::discard_settings_import,
            commands::settings::list_diagnostics,
            commands::settings::export_diagnostics,
            commands::equalizer::list_eq_presets,
            commands::equalizer::create_eq_preset,
            commands::equalizer::edit_eq_preset,
            commands::equalizer::rename_eq_preset,
            commands::equalizer::duplicate_eq_preset,
            commands::equalizer::delete_eq_preset,
            commands::equalizer::preview_astroeq,
            commands::equalizer::import_astroeq,
            commands::equalizer::export_eq_preset,
            commands::equalizer::calculate_eq_response,
            commands::equalizer::read_eq_memory,
            commands::equalizer::change_eq_memory,
            commands::equalizer::simulate_eq_memory,
        ])
        .build(tauri::generate_context!())
        .expect("falha ao executar Alloy Engine")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<inventory::Inventory>().shutdown();
            }
        });
}
