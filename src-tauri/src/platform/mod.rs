#[cfg(target_os = "linux")]
pub(crate) mod linux;

use std::sync::Mutex;

use alloy_core::{
    CommandError, ErrorCode,
    settings::{AutostartSupport, CloseAction, DesktopInfo, GlobalSettings, Language},
    window::WindowAction,
};
use tauri::{Manager, WebviewWindow};

// Updated with committed preferences while writes are serialized. Desktop effects
// read this separately so a close event never has to wait for SQLite.
pub struct ClosePolicy(Mutex<(CloseAction, Language)>);

impl ClosePolicy {
    pub fn new(settings: &GlobalSettings) -> Self {
        Self(Mutex::new((settings.close_action, settings.language)))
    }

    pub fn publish(&self, settings: &GlobalSettings) -> bool {
        let mut policy = self.0.lock().expect("close policy state");
        let next = (settings.close_action, settings.language);
        let changed = policy.0 != next.0 || (next.0 == CloseAction::Tray && policy.1 != next.1);
        *policy = next;
        changed
    }

    #[cfg(any(target_os = "linux", test))]
    fn current(&self) -> (CloseAction, Language) {
        self.0.lock().map(|policy| *policy).unwrap_or_default()
    }

    #[cfg(any(target_os = "linux", test))]
    pub(super) fn allows_hide(&self, ready: impl FnOnce() -> bool) -> bool {
        self.current().0 == CloseAction::Tray && ready() && self.current().0 == CloseAction::Tray
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionProfile {
    Tiling,
    Conventional,
    Unknown,
}

/// Who draws the window controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlsOwner {
    /// The bar of the system or of the toolkit.
    System,
    /// Nobody: the compositor closes the window.
    Compositor,
    /// The header of the application, in place of the system bar (REF-074).
    Alloy,
}

/// Hyprland draws no controls and the window manager closes the window, so the
/// application asks for none there. In a recognized desktop the header has the
/// controls. An unknown session keeps the system bar, because there may be no
/// other way to close the window. The saved `window_controls` no longer takes
/// part: the field stays only so that existing databases and exported files
/// remain readable.
fn controls_owner(profile: SessionProfile) -> ControlsOwner {
    match profile {
        SessionProfile::Tiling => ControlsOwner::Compositor,
        SessionProfile::Conventional => ControlsOwner::Alloy,
        SessionProfile::Unknown => ControlsOwner::System,
    }
}

/// Resolved once, before the window is first shown.
struct WindowControls(ControlsOwner);

/// Whether the header has the window controls.
fn owns_controls(window: &WebviewWindow) -> bool {
    window
        .try_state::<WindowControls>()
        .is_some_and(|controls| controls.0 == ControlsOwner::Alloy)
}

pub fn prepare_window(window: &WebviewWindow, settings: &GlobalSettings) {
    window.manage(WindowControls(decorate(window)));
    #[cfg(target_os = "linux")]
    linux::allow_clipboard(window);
    #[cfg(target_os = "linux")]
    if settings.close_action == CloseAction::Tray {
        linux::session_info(window);
    }
}

fn decorate(window: &WebviewWindow) -> ControlsOwner {
    #[cfg(target_os = "linux")]
    let profile = linux::session_profile(window);
    #[cfg(not(target_os = "linux"))]
    let profile = SessionProfile::Unknown;

    let owner = controls_owner(profile);
    let decorated = owner == ControlsOwner::System;
    if !matches!(window.is_decorated(), Ok(current) if current == decorated)
        && window.set_decorations(decorated).is_err()
    {
        let _ = window.set_decorations(true);
        return ControlsOwner::System;
    }
    #[cfg(target_os = "linux")]
    if owner == ControlsOwner::Alloy {
        linux::frame::refuse_server_decoration(window);
    }
    owner
}

/// Runs an action of the header. Closing takes the same path as the system bar,
/// so **Ao fechar a janela** still decides between quitting and the tray.
pub fn control_window(window: &WebviewWindow, action: WindowAction) -> Result<(), CommandError> {
    if !owns_controls(window) {
        return Err(ErrorCode::PlatformUnavailable.into());
    }
    match action {
        WindowAction::Minimize => window.minimize(),
        WindowAction::ToggleMaximize => match window.is_maximized() {
            Ok(true) => window.unmaximize(),
            Ok(false) => window.maximize(),
            Err(error) => Err(error),
        },
        WindowAction::Close => window.close(),
        WindowAction::Move => window.start_dragging(),
    }
    .map_err(|_| ErrorCode::PlatformUnavailable.into())
}

/// The commit embedded by `build.rs`, if the build knew it.
pub fn source_commit() -> Option<String> {
    Some(env!("ALLOY_SOURCE_COMMIT"))
        .filter(|commit| !commit.is_empty())
        .map(str::to_owned)
}

pub async fn desktop_info(window: WebviewWindow) -> Result<DesktopInfo, CommandError> {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let target = window.clone();
    let app = window.app_handle().clone();
    window
        .run_on_main_thread(move || {
            let version = target.app_handle().package_info().version.to_string();
            let send_info = move |session, tray_available, tray_effective| {
                let _ = sender.try_send(DesktopInfo {
                    version,
                    commit: source_commit(),
                    system: std::env::consts::OS.into(),
                    architecture: std::env::consts::ARCH.into(),
                    session,
                    tray_available,
                    tray_effective,
                    autostart: AutostartSupport::Unavailable,
                    autostart_enabled: false,
                });
            };
            #[cfg(target_os = "linux")]
            linux::report_tray(target, send_info);
            #[cfg(not(target_os = "linux"))]
            send_info(String::new(), false, false);
        })
        .map_err(|_| ErrorCode::PlatformUnavailable)?;
    let mut info = receiver
        .recv()
        .await
        .ok_or(ErrorCode::PlatformUnavailable)?;
    info.autostart = autostart_support(&app).await?;
    #[cfg(target_os = "linux")]
    {
        info.autostart_enabled = info.autostart != AutostartSupport::Unavailable
            && linux::autostart::enabled(crate::channel::current());
    }
    Ok(info)
}

async fn autostart_support(app: &tauri::AppHandle) -> Result<AutostartSupport, CommandError> {
    #[cfg(target_os = "linux")]
    {
        let data = app.path().app_local_data_dir().ok();
        tauri::async_runtime::spawn_blocking(move || linux::autostart::support(data.as_deref()))
            .await
            .map_err(|_| ErrorCode::PlatformUnavailable.into())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Ok(AutostartSupport::Unavailable)
    }
}

pub async fn autostart_status(
    app: &tauri::AppHandle,
) -> Result<alloy_core::ServiceStatus, CommandError> {
    use alloy_core::ServiceStatus;
    Ok(match autostart_support(app).await? {
        AutostartSupport::Ready => ServiceStatus::Available,
        AutostartSupport::Unavailable => ServiceStatus::Unavailable,
        AutostartSupport::Hyprland | AutostartSupport::Unconfirmed => ServiceStatus::Unknown,
    })
}

/// Whether the session starts this application now, whatever the preference says.
pub fn autostart_registered() -> bool {
    #[cfg(target_os = "linux")]
    return linux::autostart::enabled(crate::channel::current());
    #[cfg(not(target_os = "linux"))]
    false
}

/// Registers or removes this application from the session autostart. Without an
/// installed Stable there is nothing to change and the intent is only stored.
pub fn set_autostart(enabled: bool) -> Result<(), CommandError> {
    #[cfg(target_os = "linux")]
    if linux::autostart::available() {
        linux::autostart::set(enabled).map_err(|_| ErrorCode::AutostartFailure)?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = enabled;
    Ok(())
}

/// Copies the line that makes Hyprland start the application.
pub fn copy_autostart_line(window: &WebviewWindow) -> Result<(), CommandError> {
    #[cfg(target_os = "linux")]
    return window
        .run_on_main_thread(|| {
            gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD)
                .set_text(&linux::autostart::hyprland_line());
        })
        .map_err(|_| ErrorCode::PlatformUnavailable.into());
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        Err(ErrorCode::PlatformUnavailable.into())
    }
}

pub async fn session_services()
-> Result<(alloy_core::ServiceStatus, alloy_core::ServiceStatus), CommandError> {
    #[cfg(target_os = "linux")]
    return tauri::async_runtime::spawn_blocking(linux::service_presence)
        .await
        .map_err(|_| ErrorCode::PlatformUnavailable.into());
    #[cfg(not(target_os = "linux"))]
    Ok((
        alloy_core::ServiceStatus::Unknown,
        alloy_core::ServiceStatus::Unknown,
    ))
}

#[cfg(target_os = "linux")]
pub async fn reconcile_close_policy(window: WebviewWindow) {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let target = window.clone();
    if window
        .run_on_main_thread(move || {
            linux::report_tray(target, move |_, _, _| {
                let _ = sender.try_send(());
            });
        })
        .is_ok()
    {
        receiver.recv().await;
    }
}

pub fn language_is_english(language: Language) -> bool {
    match language {
        Language::English => true,
        Language::Portuguese => false,
        Language::System => ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
            .is_some_and(|value| {
                value
                    .split(['-', '_', '.'])
                    .next()
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("en"))
            }),
    }
}

pub async fn choose_json(
    window: WebviewWindow,
    filename: Option<&'static str>,
    english: bool,
) -> Result<Option<std::path::PathBuf>, CommandError> {
    choose_file(window, filename, english, FileKind::Json).await
}

#[derive(Clone, Copy)]
pub enum FileKind {
    Json,
    AstroEq,
    Image,
}

pub async fn choose_file(
    window: WebviewWindow,
    filename: Option<&'static str>,
    english: bool,
    kind: FileKind,
) -> Result<Option<std::path::PathBuf>, CommandError> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, filename, english, kind);
        Err(ErrorCode::PlatformUnavailable.into())
    }
    #[cfg(target_os = "linux")]
    {
        let (sender, mut receiver) = tauri::async_runtime::channel(1);
        let target = window.clone();
        window
            .run_on_main_thread(move || {
                gtk::glib::MainContext::default().spawn_local(async move {
                    let _ =
                        sender.try_send(linux::choose_file(&target, filename, english, kind).await);
                });
            })
            .map_err(|_| ErrorCode::PlatformUnavailable)?;
        receiver
            .recv()
            .await
            .ok_or(ErrorCode::PlatformUnavailable)?
    }
}

pub fn close_requested(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    #[cfg(target_os = "linux")]
    linux::close_requested(window, api);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, api);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_tray_cannot_override_quit() {
        let mut settings = GlobalSettings {
            close_action: CloseAction::Tray,
            ..Default::default()
        };
        let policy = ClosePolicy::new(&settings);
        assert!(policy.allows_hide(|| true));
        assert!(!policy.allows_hide(|| false));

        settings.close_action = CloseAction::Quit;
        assert!(policy.publish(&settings));
        assert!(!policy.allows_hide(|| panic!("Quit must not probe the tray")));
    }

    #[test]
    fn close_rechecks_the_policy_after_a_slow_tray_probe() {
        let settings = GlobalSettings {
            close_action: CloseAction::Tray,
            ..Default::default()
        };
        let policy = ClosePolicy::new(&settings);
        assert!(!policy.allows_hide(|| {
            policy.publish(&GlobalSettings::default());
            true
        }));
    }

    #[test]
    fn the_header_has_the_controls_only_in_a_recognized_desktop() {
        assert_eq!(
            controls_owner(SessionProfile::Tiling),
            ControlsOwner::Compositor
        );
        assert_eq!(
            controls_owner(SessionProfile::Conventional),
            ControlsOwner::Alloy
        );
        assert_eq!(
            controls_owner(SessionProfile::Unknown),
            ControlsOwner::System
        );
    }
}
