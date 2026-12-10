pub(crate) mod audio;
pub(crate) mod discovery;
pub(crate) mod safety;
mod sysfs;

use alloy_core::{CommandError, ErrorCode, settings::CloseAction};
use gtk::{gio, glib, prelude::*};
use std::{cell::Cell, path::PathBuf, time::Duration};
use tauri::{Manager, WebviewWindow};

use super::{ClosePolicy, SessionProfile};

pub(super) fn session_profile(window: &WebviewWindow) -> SessionProfile {
    let Ok(window) = window.gtk_window() else {
        return SessionProfile::Unknown;
    };

    let backend = window.display().type_();
    let current = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let session = std::env::var("XDG_SESSION_DESKTOP").unwrap_or_default();
    let login = std::env::var("DESKTOP_SESSION").unwrap_or_default();
    classify(backend.name(), [&current, &session, &login])
}

fn classify(backend: &str, hints: [&str; 3]) -> SessionProfile {
    let mut profiles = hints
        .iter()
        .flat_map(|hint| hint.split(':'))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| match name.to_ascii_lowercase().as_str() {
            "hyprland" | "hyprland-uwsm" => SessionProfile::Tiling,
            "gnome" | "kde" | "plasma" | "xfce" => SessionProfile::Conventional,
            _ => SessionProfile::Unknown,
        });

    let Some(profile) = profiles.next() else {
        return SessionProfile::Unknown;
    };
    if profiles.any(|hint| hint != profile)
        || (profile == SessionProfile::Tiling && backend != "GdkWaylandDisplay")
    {
        return SessionProfile::Unknown;
    }

    profile
}

const TRAY_ID: &str = "alloy-engine";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

thread_local! {
    static TRAY_ENGLISH: Cell<Option<bool>> = const { Cell::new(None) };
}

fn watcher(name: &str) -> Option<glib::Variant> {
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    connection
        .call_sync(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&(WATCHER, name).to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            180,
            gio::Cancellable::NONE,
        )
        .ok()
        .as_ref()
        .and_then(unbox_property)
}

fn unbox_property(reply: &glib::Variant) -> Option<glib::Variant> {
    let boxed = reply.try_child_value(0)?;
    (boxed.type_() == glib::VariantTy::VARIANT)
        .then(|| boxed.as_variant())
        .flatten()
}

fn host_present() -> bool {
    watcher("IsStatusNotifierHostRegistered").and_then(|value| value.get::<bool>()) == Some(true)
}

pub(super) fn service_presence() -> (alloy_core::ServiceStatus, alloy_core::ServiceStatus) {
    use alloy_core::ServiceStatus::{Available, Unavailable, Unknown};
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return (Unknown, Unknown);
    };
    let notifications = match bus
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            Some(&("org.freedesktop.Notifications",).to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            180,
            gio::Cancellable::NONE,
        )
        .ok()
        .and_then(|reply| reply.try_child_get::<bool>(0).ok().flatten())
    {
        Some(true) => Available,
        Some(false) => Unavailable,
        None => Unknown,
    };
    let tray = match watcher("IsStatusNotifierHostRegistered").and_then(|value| value.get::<bool>())
    {
        Some(true) => Available,
        Some(false) => Unavailable,
        None => Unknown,
    };
    (notifications, tray)
}

fn item_registered() -> bool {
    let Some(items) =
        watcher("RegisteredStatusNotifierItems").and_then(|value| value.get::<Vec<String>>())
    else {
        return false;
    };
    let Ok(connection) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    items
        .iter()
        .filter_map(|item| item.split_once('/'))
        .any(|(service, path)| {
            // tray-icon prefixes the configured ID when constructing its AppIndicator.
            path.rsplit('/').next() == Some("tray_icon_tray_app_alloy_engine")
                && connection
                    .call_sync(
                        Some("org.freedesktop.DBus"),
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                        "GetConnectionUnixProcessID",
                        Some(&(service,).to_variant()),
                        None,
                        gio::DBusCallFlags::NO_AUTO_START,
                        180,
                        gio::Cancellable::NONE,
                    )
                    .ok()
                    .and_then(|reply| reply.try_child_get::<u32>(0).ok().flatten())
                    == Some(std::process::id())
        })
}

fn enable_tray(window: &WebviewWindow, use_english: bool) -> tauri::Result<()> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::TrayIconBuilder,
    };

    let existing = window.app_handle().tray_by_id(TRAY_ID);
    if existing.is_some() && TRAY_ENGLISH.get() == Some(use_english) {
        return Ok(());
    }

    let open = MenuItem::with_id(
        window,
        "alloy-open",
        if use_english { "Open" } else { "Abrir" },
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        window,
        "alloy-quit",
        if use_english { "Quit" } else { "Sair" },
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(window, &[&open, &quit])?;
    if let Some(tray) = existing {
        tray.set_menu(Some(menu))?;
        TRAY_ENGLISH.set(Some(use_english));
        return Ok(());
    }
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .title("Alloy Engine")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "alloy-open" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            "alloy-quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = window.app_handle().default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(window)?;
    TRAY_ENGLISH.set(Some(use_english));
    Ok(())
}

pub(super) fn session_info(window: &WebviewWindow) -> (String, bool, bool) {
    let session = match session_profile(window) {
        SessionProfile::Tiling => "Hyprland",
        SessionProfile::Conventional => "Linux",
        SessionProfile::Unknown => "",
    };
    let host = host_present();
    let (action, language) = window.state::<ClosePolicy>().current();
    let effective = if action == CloseAction::Tray && host {
        enable_tray(window, super::language_is_english(language)).is_ok()
    } else {
        if window.app_handle().tray_by_id(TRAY_ID).is_some() {
            // Retirar o ícone somente com a janela principal recuperável.
            if matches!(window.is_visible(), Ok(false)) {
                let _ = window.show();
            }
            let _ = window.app_handle().remove_tray_by_id(TRAY_ID);
        }
        false
    };
    (session.into(), host, effective)
}

pub(super) fn report_tray(
    window: WebviewWindow,
    report: impl FnOnce(String, bool, bool) + 'static,
) {
    let (session, available, configured) = session_info(&window);
    if !configured {
        report(session, available, false);
    } else if window.state::<ClosePolicy>().allows_hide(item_registered) {
        report(session, available, true);
    } else {
        // The main loop must run to register a new icon with the watcher.
        glib::timeout_add_local_once(Duration::from_millis(350), move || {
            let effective = window
                .state::<ClosePolicy>()
                .allows_hide(|| host_present() && item_registered());
            report(session, available, effective);
        });
    }
}

pub(super) fn close_requested(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    if !window.state::<ClosePolicy>().allows_hide(|| {
        window.app_handle().tray_by_id(TRAY_ID).is_some() && host_present() && item_registered()
    }) {
        return;
    }
    api.prevent_close();
    if matches!(window.is_visible(), Ok(false)) || window.hide().is_err() {
        return;
    }
    window
        .state::<crate::inventory::Inventory>()
        .set_astro_activity(alloy_core::astro::AstroActivity::Hidden);
    let window = window.clone();
    glib::timeout_add_local(Duration::from_secs(2), move || {
        if !matches!(window.is_visible(), Ok(false)) {
            return glib::ControlFlow::Break;
        }
        if !window
            .state::<ClosePolicy>()
            .allows_hide(|| host_present() && item_registered())
        {
            let _ = window.show();
            let _ = window.set_focus();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

pub(super) async fn choose_file(
    window: &WebviewWindow,
    filename: Option<&str>,
    english: bool,
    kind: super::FileKind,
) -> Result<Option<PathBuf>, CommandError> {
    let window = window
        .gtk_window()
        .map_err(|_| ErrorCode::PlatformUnavailable)?;
    let (title, accept, action) = match (filename, english) {
        (Some(_), true) => ("Export file", "Save", gtk::FileChooserAction::Save),
        (Some(_), false) => ("Exportar arquivo", "Salvar", gtk::FileChooserAction::Save),
        (None, true) => ("Import settings", "Open", gtk::FileChooserAction::Open),
        (None, false) => (
            "Importar configurações",
            "Abrir",
            gtk::FileChooserAction::Open,
        ),
    };
    let title = match (kind, filename, english) {
        (super::FileKind::AstroEq, None, false) => "Importar preset .astroeq",
        (super::FileKind::AstroEq, None, true) => "Import .astroeq preset",
        _ => title,
    };
    let dialog = gtk::FileChooserNative::new(
        Some(title),
        Some(&window),
        action,
        Some(accept),
        Some(if english { "Cancel" } else { "Cancelar" }),
    );
    let filter = gtk::FileFilter::new();
    let (name, pattern) = match kind {
        super::FileKind::Json => ("JSON", "*.json"),
        super::FileKind::AstroEq => ("ASTRO EQ", "*.[aA][sS][tT][rR][oO][eE][qQ]"),
    };
    filter.set_name(Some(name));
    filter.add_pattern(pattern);
    dialog.add_filter(filter);
    dialog.set_local_only(true);
    dialog.set_modal(true);
    if let Some(filename) = filename {
        dialog.set_current_name(filename);
        dialog.set_do_overwrite_confirmation(true);
    }
    let response = dialog.run_future().await;
    let selected = if response == gtk::ResponseType::Accept {
        dialog
            .filename()
            .map(Some)
            .ok_or(ErrorCode::FileFailure.into())
    } else {
        Ok(None)
    };
    dialog.destroy();
    selected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unexpected_watcher_responses_are_unavailable() {
        let valid = (true.to_variant(),).to_variant();
        assert_eq!(
            unbox_property(&valid).and_then(|value| value.get::<bool>()),
            Some(true)
        );
        assert!(unbox_property(&("bad",).to_variant()).is_none());
        assert!(unbox_property(&().to_variant()).is_none());
    }

    #[test]
    fn classifies_desktop_independently_from_transport() {
        assert_eq!(
            classify("GdkWaylandDisplay", ["Hyprland", "hyprland", ""]),
            SessionProfile::Tiling
        );
        assert_eq!(
            classify("GdkWaylandDisplay", ["GNOME", "", ""]),
            SessionProfile::Conventional
        );
        assert_eq!(
            classify("GdkX11Display", ["XFCE", "", ""]),
            SessionProfile::Conventional
        );
        for hints in [
            ["", "", ""],
            ["custom-hyprland", "", ""],
            ["Hyprland:GNOME", "", ""],
            ["Hyprland", "other-session", ""],
        ] {
            assert_eq!(
                classify("GdkWaylandDisplay", hints),
                SessionProfile::Unknown
            );
        }
        assert_eq!(
            classify("GdkX11Display", ["Hyprland", "", ""]),
            SessionProfile::Unknown
        );
    }
}
