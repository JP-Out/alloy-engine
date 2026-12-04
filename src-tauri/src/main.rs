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
            app.manage(commands::Preferences::new(directory));
            let scenario = std::env::var("ALLOY_SIMULATION_SCENARIO")
                .ok()
                .and_then(|raw| alloy_core::decode_request(serde_json::Value::String(raw)).ok());
            app.manage(commands::SimulationOverride(scenario));

            let window = app
                .get_webview_window("main")
                .ok_or("janela principal ausente")?;
            platform::prepare_window(&window)?;
            window.show()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::foundation_snapshot,
            commands::get_theme_preference,
            commands::set_theme_preference,
            commands::get_home_view_preference,
            commands::set_home_view_preference,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao executar Alloy Engine");
}
