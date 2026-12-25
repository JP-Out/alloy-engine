pub(crate) mod audio;
pub(crate) mod autostart;
pub(crate) mod discovery;
pub(crate) mod instance;
pub(crate) mod notifications;
pub(crate) mod safety;
pub(crate) mod shown;
mod sysfs;

use alloy_core::{CommandError, ErrorCode, Theme, settings::CloseAction};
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
                    store.record(entry.level, safety::block_log::COMPONENT, entry.code)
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

const TITLEBAR_CLASS: &str = "alloy-titlebar";
const TITLEBAR_DARK_CLASS: &str = "alloy-titlebar-dark";
// Cores do cabeçalho em `alloy.css`. Borda, sombra, cantos e redimensionamento
// continuam com o compositor.
const TITLEBAR_CSS: &[u8] = b"
window.alloy-titlebar decoration { margin: 0; box-shadow: none; border-radius: 0; }
window.alloy-titlebar headerbar {
  min-height: 32px; padding: 0 6px; border-radius: 0; box-shadow: none;
  border: none; border-bottom: 1px solid rgba(34, 36, 37, 0.1);
  background: #f0f0f0; color: rgba(0, 0, 0, 0.9); text-shadow: none;
}
window.alloy-titlebar-dark headerbar {
  border-bottom-color: rgba(255, 255, 255, 0.1); background: #101113; color: #ffffff;
}
window.alloy-titlebar headerbar .title { font-size: 13px; font-weight: normal; }
window.alloy-titlebar headerbar button.titlebutton {
  min-height: 24px; min-width: 24px; margin: 0; padding: 0; border: none; border-radius: 6px;
  background: none; box-shadow: none; color: inherit; text-shadow: none; -gtk-icon-shadow: none;
}
window.alloy-titlebar headerbar button.titlebutton:hover { background: rgba(34, 36, 37, 0.08); }
window.alloy-titlebar-dark headerbar button.titlebutton:hover { background: rgba(255, 255, 255, 0.09); }
window.alloy-titlebar headerbar button.titlebutton:active { background: rgba(34, 36, 37, 0.16); }
window.alloy-titlebar-dark headerbar button.titlebutton:active { background: rgba(255, 255, 255, 0.18); }
";

/// REF-023: o Hyprland anuncia decoração do servidor, então o GTK 3 deixa de
/// desenhar a barra de título, mas o compositor também não desenha nenhuma. A
/// barra própria precisa existir antes de a janela ser realizada; depois disso,
/// `set_decorated` a mostra ou esconde sem recriar a janela.
pub(super) fn install_titlebar(window: &WebviewWindow) {
    let Ok(window) = window.gtk_window() else {
        return;
    };
    if window.is_realized() || window.titlebar().is_some() {
        return;
    }
    window.set_titlebar(Some(&titlebar(&window.title().unwrap_or_default())));

    let provider = gtk::CssProvider::new();
    if provider.load_from_data(TITLEBAR_CSS).is_ok()
        && let Some(screen) = GtkWindowExt::screen(&window)
    {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        window.style_context().add_class(TITLEBAR_CLASS);
    }
}

/// Acompanha o tema do Alloy. Em Sistema, segue os mesmos sinais do GTK que o
/// WebKitGTK usa em `prefers-color-scheme`.
pub(super) fn style_titlebar(window: &WebviewWindow, theme: Theme) {
    let Ok(window) = window.gtk_window() else {
        return;
    };
    if window.titlebar().is_none() {
        return;
    }
    let dark = match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => window.settings().is_some_and(|settings| {
            settings.is_gtk_application_prefer_dark_theme()
                || settings
                    .gtk_theme_name()
                    .is_some_and(|name| name.to_lowercase().ends_with("-dark"))
        }),
    };
    let style = window.style_context();
    if dark {
        style.add_class(TITLEBAR_DARK_CLASS);
    } else {
        style.remove_class(TITLEBAR_DARK_CLASS);
    }
}

/// Só Fechar: o Hyprland não anuncia Minimizar, e Maximizar não tem efeito com a
/// regra `suppress_event = maximize`, que vem no arquivo de exemplo dele. O
/// layout é fixo porque a preferência global do GTK pode omitir o botão.
fn titlebar(title: &str) -> gtk::HeaderBar {
    let bar = gtk::HeaderBar::new();
    // `set_titlebar` copia o título da barra para a janela.
    bar.set_title(Some(title));
    bar.set_has_subtitle(false);
    bar.set_show_close_button(true);
    bar.set_decoration_layout(Some(":close"));
    bar.show();
    bar
}

pub(super) fn has_titlebar(window: &WebviewWindow) -> bool {
    window
        .gtk_window()
        .is_ok_and(|window| window.titlebar().is_some())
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
    items
        .iter()
        .filter_map(|item| item.split_once('/'))
        .any(|(service, path)| {
            // tray-icon prefixes the configured ID when constructing its AppIndicator.
            path.rsplit('/').next() == Some(item.as_str())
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

/// Tray icon: the 03B symbol (`src/assets/alloy-03b.svg`, unchanged) with a
/// transparent margin of 1/18 on each side (viewBox `-1.5 -1.5 27 27`,
/// rendered at 144 px). The window icon fills its whole canvas, so the tray
/// host drew it 1–2 px larger than its neighbours (REF-021); at the 18 px of
/// the reference Waybar the symbol now takes 16 px.
fn tray_icon() -> tauri::image::Image<'static> {
    tauri::include_image!("icons/tray.png")
}

fn enable_tray(window: &WebviewWindow, use_english: bool) -> tauri::Result<()> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::TrayIconBuilder,
    };

    let existing = window.app_handle().tray_by_id(tray_id());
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
    Ok(())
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
    /// The icon is there; keep watching the host.
    Settled,
    Reveal,
}

fn tray_start(registered: bool, settled: bool, waited: Duration) -> TrayStart {
    if registered {
        TrayStart::Settled
    } else if settled || waited >= TRAY_PATIENCE {
        TrayStart::Reveal
    } else {
        TrayStart::Wait
    }
}

/// Opens only the tray icon (REF-069). Without a tray, or if it goes away, the
/// window appears.
pub(crate) fn start_in_tray(window: &WebviewWindow) {
    STARTED_IN_TRAY.store(true, Ordering::Release);
    watch_tray_start(window.clone(), false, Instant::now());
}

fn watch_tray_start(window: WebviewWindow, settled: bool, since: Instant) {
    if !STARTED_IN_TRAY.load(Ordering::Acquire) {
        return;
    }
    if host_present() {
        session_info(&window);
    }
    let registered = host_present() && item_registered();
    let interval = match tray_start(registered, settled, since.elapsed()) {
        TrayStart::Reveal => return reveal_main_window(window.app_handle(), ""),
        TrayStart::Settled => Duration::from_secs(2),
        TrayStart::Wait => Duration::from_millis(500),
    };
    glib::timeout_add_local_once(interval, move || {
        watch_tray_start(window, settled || registered, since);
    });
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
    let effective = if wanted && host {
        enable_tray(window, super::language_is_english(language)).is_ok()
    } else {
        if window.app_handle().tray_by_id(tray_id()).is_some() {
            // Retirar o ícone somente com a janela principal recuperável.
            if matches!(window.is_visible(), Ok(false)) {
                STARTED_IN_TRAY.store(false, Ordering::Release);
                let _ = window.show();
            }
            let _ = window.app_handle().remove_tray_by_id(tray_id());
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
        window.app_handle().tray_by_id(tray_id()).is_some() && host_present() && item_registered()
    }) {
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
        // 1/18 of the canvas on each side: 1 px at the 18 px reference size.
        assert_eq!((left, top, right, bottom), (8, 8, 136, 136));
    }

    #[test]
    fn a_start_in_the_tray_never_leaves_the_app_unreachable() {
        let soon = Duration::from_secs(1);
        assert_eq!(tray_start(false, false, soon), TrayStart::Wait);
        assert_eq!(tray_start(true, false, soon), TrayStart::Settled);
        // No tray in time, or the host went away.
        assert_eq!(tray_start(false, false, TRAY_PATIENCE), TrayStart::Reveal);
        assert_eq!(tray_start(false, true, soon), TrayStart::Reveal);
        // An icon that is still there keeps the window closed for as long as needed.
        assert_eq!(
            tray_start(true, true, TRAY_PATIENCE * 9),
            TrayStart::Settled
        );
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
