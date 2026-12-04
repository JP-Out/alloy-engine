fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "foundation_snapshot",
        "get_theme_preference",
        "set_theme_preference",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("falha ao preparar o manifesto Tauri");
}
