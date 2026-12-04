fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "foundation_snapshot",
        "get_theme_preference",
        "set_theme_preference",
        "get_home_view_preference",
        "set_home_view_preference",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("falha ao preparar o manifesto Tauri");
}
