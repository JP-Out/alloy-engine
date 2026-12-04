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
        ])
        .run(tauri::generate_context!())
        .expect("falha ao executar Alloy Engine");
}
