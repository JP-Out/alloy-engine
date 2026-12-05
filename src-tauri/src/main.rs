#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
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
            let preferences = commands::Preferences::new(directory);
            let initial = preferences.initial_settings();
            app.manage(preferences);
            app.manage(platform::ClosePolicy::new(&initial));
            app.manage(commands::settings::ImportDraft::default());
            let scenario = std::env::var("ALLOY_SIMULATION_SCENARIO")
                .ok()
                .and_then(|raw| alloy_core::decode_request(serde_json::Value::String(raw)).ok());
            app.manage(commands::SimulationOverride(scenario));

            let window = app
                .get_webview_window("main")
                .ok_or("janela principal ausente")?;
            platform::prepare_window(&window, &initial);
            window.show()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                platform::close_requested(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::foundation_snapshot,
            commands::get_theme_preference,
            commands::set_theme_preference,
            commands::get_home_view_preference,
            commands::set_home_view_preference,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::rename_device,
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
        ])
        .run(tauri::generate_context!())
        .expect("falha ao executar Alloy Engine");
}
