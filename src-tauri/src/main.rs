#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capabilities;
mod channel;
mod commands;
mod device_images;
mod inventory;
mod persistence;
mod platform;
mod simulation;
#[cfg(target_os = "linux")]
mod update;

use tauri::Manager;

/// Handle used by a later launch of the same channel to reveal the window.
#[cfg(target_os = "linux")]
static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

/// Activations received before the main window is shown wait here.
#[cfg(target_os = "linux")]
static ACTIVATIONS: platform::linux::instance::ActivationGate =
    platform::linux::instance::ActivationGate::new();

/// Claims the single instance of the channel before anything else starts. A
/// second launch reveals the running window and exits without opening the
/// database, workers or physical transport.
#[cfg(target_os = "linux")]
fn claim_instance(
    identity: channel::ChannelIdentity,
    automatic: bool,
) -> Option<platform::linux::instance::Primary> {
    use platform::linux::instance::{Outcome, acquire};
    match acquire(identity, !automatic, |token| {
        if let Some(token) = ACTIVATIONS.request(token)
            && let Some(app) = APP.get()
        {
            platform::linux::reveal_main_window(app, &token);
        }
    }) {
        Ok(Outcome::Primary(primary)) => Some(primary),
        Ok(Outcome::Forwarded) => None,
        Err(failure) => {
            eprintln!("{}: {failure}", identity.name);
            std::process::exit(1);
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    platform::linux::engine::prefer_system();
    let context = tauri::generate_context!();
    let identity = match channel::ChannelIdentity::from_config(
        &context.config().identifier,
        context.config().product_name.as_deref(),
    ) {
        Ok(identity) => identity,
        Err(error) => {
            eprintln!("Alloy Engine: {error}");
            std::process::exit(2);
        }
    };
    channel::install(identity);
    // Physical capabilities: release profile in Stable, opt-ins in Dev (D7).
    capabilities::install(identity.channel);
    // GTK 3 on Wayland takes the `xdg_toplevel` app_id (the Hyprland class)
    // from the program name, not from `app.enableGTKAppId`. Measured in 06.6.1.
    #[cfg(target_os = "linux")]
    {
        gtk::glib::set_prgname(Some(identity.identifier));
        gtk::glib::set_application_name(identity.name);
    }
    // The session started the app. The line in the Hyprland configuration stays
    // there when the preference is off, so the entry decides (REF-069).
    #[cfg(target_os = "linux")]
    let automatic = std::env::args_os()
        .skip(1)
        .any(|argument| argument == platform::linux::autostart::ARGUMENT);
    #[cfg(target_os = "linux")]
    if automatic && !platform::linux::autostart::enabled(identity) {
        return;
    }
    #[cfg(target_os = "linux")]
    let Some(_instance) = claim_instance(identity, automatic) else {
        return;
    };

    tauri::Builder::default()
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("alloy-channel")
                .js_init_script(identity.init_script())
                .build(),
        )
        .register_uri_scheme_protocol("alloy-image", |context, request| {
            commands::device_images::serve(context.app_handle(), request.uri().path())
        })
        .setup(move |app| {
            #[cfg(target_os = "linux")]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            #[cfg(target_os = "linux")]
            let _ = APP.set(app.handle().clone());
            let directory = app
                .path()
                .app_local_data_dir()
                .map_err(|_| alloy_core::ErrorCode::StorageFailure.into());
            let recovery_directory = directory.as_ref().ok().cloned();
            let images = device_images::DeviceImages::new(recovery_directory.as_deref());
            #[cfg(target_os = "linux")]
            let data_directory = recovery_directory.clone();
            #[cfg(target_os = "linux")]
            platform::linux::safety::set_process_channel(identity.channel);
            let preferences = commands::Preferences::new(directory);
            let initial = preferences.initial_settings();
            preferences.record_ignored_variables(&capabilities::process().ignored);
            #[cfg(target_os = "linux")]
            let _ = preferences.access(|store| {
                commands::settings::sweep_images(store, &images);
                Ok(())
            });
            app.manage(images);
            app.manage(commands::device_images::PictureTarget::default());
            app.manage(preferences);
            app.manage(platform::ClosePolicy::new(&initial));
            app.manage(commands::settings::ImportDraft::default());
            // Device simulation exists only in the Development channel (D3).
            let scenario = capabilities::process()
                .simulation
                .then(|| std::env::var_os("ALLOY_SIMULATION_SCENARIO"))
                .flatten()
                .map(|raw| {
                    raw.into_string()
                        .ok()
                        .and_then(|raw| {
                            alloy_core::decode_request(serde_json::Value::String(raw)).ok()
                        })
                        .unwrap_or(alloy_core::SimulationScenario::Failure)
                });
            app.manage(inventory::Inventory::new(
                scenario,
                initial.detect_devices,
                recovery_directory,
            ));

            #[cfg(target_os = "linux")]
            {
                let updates = update::Updates::new(&app.package_info().version.to_string());
                updates.start(app.handle());
                app.manage(updates);
            }
            #[cfg(target_os = "linux")]
            platform::linux::notifications::start(app.handle());
            #[cfg(target_os = "linux")]
            platform::linux::record_blocks(app.handle());

            let window = app
                .get_webview_window("main")
                .ok_or("janela principal ausente")?;
            window.set_title(identity.name)?;
            platform::prepare_window(&window, &initial);
            #[cfg(target_os = "linux")]
            if automatic && let Some(directory) = data_directory {
                platform::linux::autostart::note_launch(directory);
            }
            #[cfg(target_os = "linux")]
            let in_tray = automatic && initial.start_minimized;
            #[cfg(not(target_os = "linux"))]
            let in_tray = false;
            if !in_tray {
                window.show()?;
            }
            #[cfg(target_os = "linux")]
            if in_tray {
                platform::linux::start_in_tray(&window);
            }
            #[cfg(target_os = "linux")]
            if let Some(token) = ACTIVATIONS.open() {
                platform::linux::reveal_main_window(app.handle(), &token);
            }
            Ok(())
        })
        .on_page_load(|webview, payload| {
            // A reload starts without the state of the previous document: its
            // view ends here, and with it a preview in progress (REF-060).
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started)
                && let Some(inventory) = webview.try_state::<inventory::Inventory>()
            {
                inventory.set_astro_activity(alloy_core::astro::AstroActivity::Hidden);
            }
        })
        .on_window_event(|window, event| {
            #[cfg(target_os = "linux")]
            if let tauri::WindowEvent::Focused(focused) = event {
                platform::linux::notifications::set_window_in_use(*focused);
            }
            if let tauri::WindowEvent::DragDrop(event) = event {
                commands::device_images::dragged(window.app_handle(), event);
            }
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
            commands::get_release_channel,
            commands::watch_window_shown,
            commands::unwatch_window_shown,
            commands::watch_window_frame,
            commands::unwatch_window_frame,
            commands::control_window,
            commands::inventory::list_inventory,
            commands::inventory::refresh_inventory,
            commands::inventory::watch_inventory,
            commands::inventory::unwatch_inventory,
            commands::inventory::get_device_snapshot,
            commands::inventory::watch_astro,
            commands::inventory::unwatch_astro,
            commands::inventory::watch_vata,
            commands::inventory::unwatch_vata,
            commands::inventory::refresh_vata,
            commands::inventory::apply_vata,
            commands::inventory::watch_dex,
            commands::inventory::unwatch_dex,
            commands::inventory::refresh_dex,
            commands::inventory::apply_dex,
            commands::inventory::save_dex,
            commands::inventory::set_astro_activity,
            commands::inventory::start_astro_meter,
            commands::inventory::stop_astro_meter,
            commands::inventory::apply_astro,
            commands::inventory::save_astro_settings,
            commands::inventory::postpone_astro_save,
            commands::inventory::retry_astro_hardware,
            commands::inventory::get_session_services,
            commands::get_theme_preference,
            commands::set_theme_preference,
            commands::get_home_view_preference,
            commands::set_home_view_preference,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::personalize_device,
            commands::settings::set_device_battery,
            commands::settings::set_device_keyboard,
            commands::settings::set_device_highlight_keys,
            commands::settings::save_device_order,
            commands::settings::save_session_route,
            commands::settings::get_desktop_info,
            commands::settings::copy_autostart_line,
            commands::settings::reset_settings,
            commands::settings::export_settings,
            commands::settings::preview_settings_import,
            commands::settings::apply_settings_import,
            commands::settings::discard_settings_import,
            commands::settings::list_diagnostics,
            commands::settings::export_diagnostics,
            commands::settings::report_device_image,
            commands::device_images::watch_device_picture,
            commands::device_images::unwatch_device_picture,
            commands::device_images::choose_device_picture,
            commands::device_images::discard_device_picture,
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
            commands::equalizer::list_eq_slot_names,
            commands::equalizer::rename_eq_slot,
            update::watch_updates,
            update::unwatch_updates,
            update::search_updates,
            update::cancel_update,
            update::set_automatic_updates,
            update::dismiss_failed_update,
            update::apply_update,
            update::open_release_notes,
        ])
        .build(context)
        .expect("falha ao executar Alloy Engine")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<inventory::Inventory>().shutdown();
            }
        });
}
