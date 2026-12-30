use std::{env, path::Path, process::Command};

/// Short commit of the source, embedded as `ALLOY_SOURCE_COMMIT` for **Sobre**
/// (RELEASE_POLICY §6). A packager without Git metadata may set the same
/// variable at build time; it never affects a running process. Absent or
/// malformed, the commit stays unidentified instead of being guessed.
fn source_commit() {
    println!("cargo:rerun-if-env-changed=ALLOY_SOURCE_COMMIT");
    let valid = |value: &str| {
        (7..=40).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_hexdigit())
    };
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(env::var("CARGO_MANIFEST_DIR").unwrap())
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|text| text.trim().to_owned())
    };
    let commit = match env::var("ALLOY_SOURCE_COMMIT") {
        Ok(value) => Some(value.trim().to_ascii_lowercase()),
        Err(_) => {
            // Rebuild when HEAD moves, in a plain checkout or a worktree.
            for path in ["HEAD", "packed-refs"] {
                if let Some(path) =
                    git(&["rev-parse", "--path-format=absolute", "--git-path", path])
                {
                    println!("cargo:rerun-if-changed={path}");
                }
            }
            if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"])
                && let Some(path) = git(&[
                    "rev-parse",
                    "--path-format=absolute",
                    "--git-path",
                    &reference,
                ])
                && Path::new(&path).exists()
            {
                println!("cargo:rerun-if-changed={path}");
            }
            git(&["rev-parse", "--short=7", "HEAD"])
        }
    };
    let commit = commit.filter(|value| valid(value)).unwrap_or_default();
    println!(
        "cargo:rustc-env=ALLOY_SOURCE_COMMIT={}",
        &commit[..commit.len().min(7)]
    );
}

fn main() {
    source_commit();
    // `include_image!` embeds a decoded copy, so Cargo would not notice a new icon.
    println!("cargo:rerun-if-changed=icons/tray.png");
    println!("cargo:rerun-if-changed=icons/notifications");
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_release_channel",
        "watch_window_shown",
        "unwatch_window_shown",
        "watch_window_frame",
        "unwatch_window_frame",
        "control_window",
        "list_inventory",
        "refresh_inventory",
        "watch_inventory",
        "unwatch_inventory",
        "get_device_snapshot",
        "watch_astro",
        "unwatch_astro",
        "watch_vata",
        "unwatch_vata",
        "refresh_vata",
        "apply_vata",
        "watch_dex",
        "unwatch_dex",
        "refresh_dex",
        "apply_dex",
        "save_dex",
        "set_astro_activity",
        "start_astro_meter",
        "stop_astro_meter",
        "apply_astro",
        "get_session_services",
        "get_theme_preference",
        "set_theme_preference",
        "get_home_view_preference",
        "set_home_view_preference",
        "get_settings",
        "update_settings",
        "personalize_device",
        "watch_device_picture",
        "unwatch_device_picture",
        "choose_device_picture",
        "discard_device_picture",
        "set_device_battery",
        "set_device_keyboard",
        "set_device_highlight_keys",
        "save_device_order",
        "save_session_route",
        "get_desktop_info",
        "copy_autostart_line",
        "reset_settings",
        "export_settings",
        "preview_settings_import",
        "apply_settings_import",
        "discard_settings_import",
        "list_diagnostics",
        "export_diagnostics",
        "report_device_image",
        "list_eq_presets",
        "create_eq_preset",
        "edit_eq_preset",
        "rename_eq_preset",
        "duplicate_eq_preset",
        "delete_eq_preset",
        "preview_astroeq",
        "import_astroeq",
        "export_eq_preset",
        "calculate_eq_response",
        "read_eq_memory",
        "change_eq_memory",
        "simulate_eq_memory",
        "list_eq_slot_names",
        "rename_eq_slot",
        "retry_astro_hardware",
        "save_astro_settings",
        "postpone_astro_save",
        "watch_updates",
        "unwatch_updates",
        "search_updates",
        "cancel_update",
        "set_automatic_updates",
        "dismiss_failed_update",
        "apply_update",
        "open_release_notes",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("falha ao preparar o manifesto Tauri");
}
