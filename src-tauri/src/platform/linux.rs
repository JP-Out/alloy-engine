pub(crate) mod audio;
pub(crate) mod autostart;
pub(crate) mod discovery;
pub(crate) mod engine;
pub(crate) mod frame;
pub(crate) mod instance;
pub(crate) mod notifications;
pub(crate) mod safety;
pub(crate) mod shown;
mod sysfs;

use alloy_core::{CommandError, ErrorCode, settings::CloseAction};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::Cell,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewWindow};

use super::{ClosePolicy, SessionProfile};

/// REF-068: guarda nos registros do aplicativo por que a conexão do A50 foi
/// bloqueada. Fica fora da thread do headset, que não espera pelo banco.
pub(crate) fn record_blocks(app: &AppHandle) {
    let Some(entries) = app.state::<crate::inventory::Inventory>().block_entries() else {
        return;
    };
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("alloy-block-log".into())
        .spawn(move || {
            for entry in entries {
                let stored = app.state::<crate::commands::Preferences>().access(|store| {
                    store.record(entry.level, safety::block_log::COMPONENT, &entry.code)
                });
                if stored.is_none() {
                    eprintln!("Motivo do bloqueio do ASTRO não gravado: {}", entry.code);
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("Registro de bloqueios do ASTRO não iniciado: {error}");
    }
}

/// REF-009: o menu de contexto do Alloy substitui o do WebKitGTK, inclusive
/// nos campos editáveis, e precisa executar Recortar, Copiar e Colar pela
/// página. O wry só libera a área de transferência ao JavaScript quando a
/// janela é criada com esse atributo, e a janela principal vem da
/// configuração; por isso a opção é ligada aqui, só nesta janela, cujo
/// conteúdo é o próprio aplicativo (CSP restrita a `'self'`).
pub(super) fn allow_clipboard(window: &WebviewWindow) {
    let _ = window.with_webview(|webview| {
        use webkit2gtk::{SettingsExt, WebViewExt};
        if let Some(settings) = WebViewExt::settings(&webview.inner()) {
            settings.set_javascript_can_access_clipboard(true);
        }
    });
}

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

/// Tray ID of this channel (`alloy-engine` or `alloy-engine-dev`).
fn tray_id() -> &'static str {
    crate::channel::current().tray_id
}
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

thread_local! {
    static TRAY_ENGLISH: Cell<Option<bool>> = const { Cell::new(None) };
    /// The icon exists and is not hidden by [`disable_tray`].
    static TRAY_SHOWN: Cell<bool> = const { Cell::new(false) };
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
    let item = crate::channel::current().tray_item_name();
    let Some(items) =
        watcher("RegisteredStatusNotifierItems").and_then(|value| value.get::<Vec<String>>())
    else {
        return false;
    };
    let Ok(connection) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    items.iter().any(|registered| {
        is_own_item(registered, &item, |service| {
            connection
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
        })
    })
}

/// `registered` is what the watcher publishes: bus name and object path together.
/// The GNOME extension publishes the path alone, without the owner. The path has
/// the ID of this channel, which only opens once, so it is enough there.
fn is_own_item(registered: &str, item: &str, owner: impl Fn(&str) -> Option<u32>) -> bool {
    let Some((service, path)) = registered.split_once('/') else {
        return false;
    };
    // tray-icon prefixes the configured ID when constructing its AppIndicator.
    path.rsplit('/').next() == Some(item)
        && (service.is_empty() || owner(service) == Some(std::process::id()))
}

/// Tray icon: the white 03B symbol (Figma "03B / Mono claro": the geometry of
/// `src/assets/alloy-03b.svg` filled with `#FFFFFF`, REF-080) with a transparent
/// margin of 1/9 on each side, rendered at 144 px by
/// `packaging/arch/generate-icons.sh`. At the 18 px of the reference Waybar the
/// symbol takes 14 px, like Steam and WhatsApp next to it (REF-021, REF-095).
fn tray_icon() -> tauri::image::Image<'static> {
    tauri::include_image!("icons/tray.png")
}

fn enable_tray(window: &WebviewWindow, use_english: bool) -> tauri::Result<()> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::TrayIconBuilder,
    };

    let existing = window.app_handle().tray_by_id(tray_id());
    if let Some(tray) = &existing
        && !TRAY_SHOWN.get()
    {
        tray.set_visible(true)?;
        TRAY_SHOWN.set(true);
    }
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
    let builder = TrayIconBuilder::with_id(tray_id())
        .menu(&menu)
        .title(crate::channel::current().name)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "alloy-open" => reveal_main_window(app, ""),
            "alloy-quit" => app.exit(0),
            _ => {}
        });
    builder.icon(tray_icon()).build(window)?;
    TRAY_ENGLISH.set(Some(use_english));
    TRAY_SHOWN.set(true);
    Ok(())
}

/// Hides the icon and keeps it for the next [`enable_tray`]. Removing it left
/// the old item registered with the host, so a new icon with the same ID was
/// never drawn and the window could close into an invisible tray (REF-079).
fn disable_tray(window: &WebviewWindow) {
    if let Some(tray) = window.app_handle().tray_by_id(tray_id())
        && tray.set_visible(false).is_ok()
    {
        TRAY_SHOWN.set(false);
    }
}

/// Shows, restores and focuses the main window, also when it is hidden in the
/// tray. Used by the tray menu and by a second launch of the same channel. The
/// compositor decides whether focus is granted; a startup token from the
/// launcher lets it honour the request (`xdg-activation`).
pub(crate) fn reveal_main_window(app: &tauri::AppHandle, startup_token: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !startup_token.is_empty()
        && let Ok(gtk_window) = window.gtk_window()
    {
        gtk_window.set_startup_id(startup_token);
    }
    STARTED_IN_TRAY.store(false, Ordering::Release);
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// The window is still waiting in the tray since an automatic start. The icon is
/// then the only way to open it, so it stays whatever the close action is.
static STARTED_IN_TRAY: AtomicBool = AtomicBool::new(false);

/// How long an automatic start waits for the tray host, which the session may
/// start after the application, before giving up and showing the window.
const TRAY_PATIENCE: Duration = Duration::from_secs(20);

/// Next step of a window that started in the tray.
#[derive(Debug, PartialEq, Eq)]
enum TrayStart {
    Wait,
    /// The icon is there. From here on the window only opens on request.
    Settled,
    Reveal,
}

fn tray_start(registered: bool, waited: Duration) -> TrayStart {
    if registered {
        TrayStart::Settled
    } else if waited >= TRAY_PATIENCE {
        TrayStart::Reveal
    } else {
        TrayStart::Wait
    }
}

/// Opens only the tray icon (REF-069). If no tray shows up in time, the window
/// appears. A tray that goes away later never opens it (REF-079).
pub(crate) fn start_in_tray(window: &WebviewWindow) {
    STARTED_IN_TRAY.store(true, Ordering::Release);
    watch_tray_start(window.clone(), Instant::now());
}

fn watch_tray_start(window: WebviewWindow, since: Instant) {
    if !STARTED_IN_TRAY.load(Ordering::Acquire) {
        return;
    }
    if host_present() {
        session_info(&window);
    }
    let registered = host_present() && item_registered();
    match tray_start(registered, since.elapsed()) {
        TrayStart::Reveal => reveal_main_window(window.app_handle(), ""),
        TrayStart::Settled => {}
        TrayStart::Wait => {
            glib::timeout_add_local_once(Duration::from_millis(500), move || {
                watch_tray_start(window, since);
            });
        }
    }
}

pub(super) fn session_info(window: &WebviewWindow) -> (String, bool, bool) {
    let session = match session_profile(window) {
        SessionProfile::Tiling => "Hyprland",
        SessionProfile::Conventional => "Linux",
        SessionProfile::Unknown => "",
    };
    let host = host_present();
    let (action, language) = window.state::<ClosePolicy>().current();
    let wanted = action == CloseAction::Tray || STARTED_IN_TRAY.load(Ordering::Acquire);
    // Without a host the icon stays: it registers by itself when the host comes
    // (back), for example after the bar restarts.
    let effective = if wanted {
        enable_tray(window, super::language_is_english(language)).is_ok() && host
    } else {
        if TRAY_SHOWN.get() {
            // Retirar o ícone somente com a janela principal recuperável.
            if matches!(window.is_visible(), Ok(false)) {
                let _ = window.show();
            }
            disable_tray(window);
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
    if !window
        .state::<ClosePolicy>()
        .allows_hide(|| TRAY_SHOWN.get() && host_present() && item_registered())
    {
        return;
    }
    api.prevent_close();
    if matches!(window.is_visible(), Ok(false)) || window.hide().is_err() {
        return;
    }
    notifications::set_window_in_use(false);
    window
        .state::<crate::inventory::Inventory>()
        .set_astro_activity(alloy_core::astro::AstroActivity::Hidden);
    // The window stays hidden even if the tray goes away: closing the bar must
    // not open it (REF-079). The icon returns with the bar, and launching the
    // application again also opens the window.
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
        (super::FileKind::Image, _, false) => "Selecionar imagem",
        (super::FileKind::Image, _, true) => "Select image",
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
        super::FileKind::Image => ("PNG, JPEG, WebP", ""),
        super::FileKind::Json => ("JSON", "*.json"),
        super::FileKind::AstroEq => ("ASTRO EQ", "*.[aA][sS][tT][rR][oO][eE][qQ]"),
    };
    filter.set_name(Some(name));
    if matches!(kind, super::FileKind::Image) {
        for mime in ["image/png", "image/jpeg", "image/webp"] {
            filter.add_mime_type(mime);
        }
    } else {
        filter.add_pattern(pattern);
    }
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
    fn tray_icon_keeps_the_symbol_inside_a_transparent_margin() {
        let icon = tray_icon();
        let (width, height) = (icon.width() as usize, icon.height() as usize);
        assert_eq!((width, height), (144, 144));
        let opaque = |x: usize, y: usize| icon.rgba()[(y * width + x) * 4 + 3] > 0;
        let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
        for y in 0..height {
            for x in (0..width).filter(|&x| opaque(x, y)) {
                (left, top) = (left.min(x), top.min(y));
                (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
            }
        }
        // 1/9 of the canvas on each side: 2 px at the 18 px reference size.
        assert_eq!((left, top, right, bottom), (16, 16, 128, 128));
    }

    #[test]
    fn tray_icon_is_the_white_symbol() {
        let icon = tray_icon();
        assert!(
            icon.rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[3] > 0)
                .all(|pixel| pixel[..3] == [255, 255, 255])
        );
    }

    #[test]
    fn a_start_in_the_tray_opens_the_window_only_if_no_tray_shows_up() {
        let soon = Duration::from_secs(1);
        assert_eq!(tray_start(false, soon), TrayStart::Wait);
        assert_eq!(tray_start(false, TRAY_PATIENCE), TrayStart::Reveal);
        // Found: nothing watches the host any more, so closing it opens nothing.
        assert_eq!(tray_start(true, soon), TrayStart::Settled);
        assert_eq!(tray_start(true, TRAY_PATIENCE * 9), TrayStart::Settled);
    }

    #[test]
    fn recognizes_its_own_tray_item_in_each_watcher() {
        let item = "tray_icon_tray_app_alloy_engine";
        let path = format!("/org/ayatana/NotificationItem/{item}");
        let own = |registered: &str, owner| is_own_item(registered, item, |_| owner);
        // KDE and Waybar publish the bus name too, whose owner has to be this process.
        assert!(own(&format!(":1.24{path}"), Some(std::process::id())));
        assert!(!own(&format!(":1.24{path}"), Some(1)));
        assert!(!own(&format!(":1.24{path}"), None));
        // The GNOME extension publishes only the path.
        assert!(own(&path, None));
        assert!(!own(&format!("{path}_dev"), None));
        assert!(!own(":1.24", None));
    }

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
