fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "list_inventory",
        "refresh_inventory",
        "watch_inventory",
        "unwatch_inventory",
        "get_device_snapshot",
        "get_session_services",
        "get_theme_preference",
        "set_theme_preference",
        "get_home_view_preference",
        "set_home_view_preference",
        "get_settings",
        "update_settings",
        "rename_device",
        "save_device_order",
        "save_session_route",
        "get_desktop_info",
        "reset_settings",
        "export_settings",
        "preview_settings_import",
        "apply_settings_import",
        "discard_settings_import",
        "list_diagnostics",
        "export_diagnostics",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("falha ao preparar o manifesto Tauri");
}
