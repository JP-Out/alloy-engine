#[cfg(target_os = "linux")]
mod linux;

use alloy_core::{
    CommandError, ErrorCode,
    settings::{DesktopInfo, GlobalSettings, Language, WindowControls, WindowDecoration},
};
use tauri::{Manager, WebviewWindow};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionProfile {
    Tiling,
    Conventional,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decoration {
    Compositor,
    SystemDefault,
}

fn decoration(profile: SessionProfile, requested: WindowControls) -> Decoration {
    match (profile, requested) {
        (SessionProfile::Tiling, WindowControls::Automatic | WindowControls::Hide) => {
            Decoration::Compositor
        }
        _ => Decoration::SystemDefault,
    }
}

pub fn prepare_window(window: &WebviewWindow, settings: &GlobalSettings) {
    apply(window, settings);
}

fn apply(window: &WebviewWindow, settings: &GlobalSettings) -> WindowDecoration {
    #[cfg(target_os = "linux")]
    let profile = linux::session_profile(window);
    #[cfg(not(target_os = "linux"))]
    let profile = SessionProfile::Unknown;

    let requested = settings.window_controls;
    let decoration = decoration(profile, requested);
    let native = decoration == Decoration::SystemDefault;
    if !matches!(window.is_decorated(), Ok(current) if current == native)
        && window.set_decorations(native).is_err()
    {
        let _ = window.set_decorations(true);
        WindowDecoration::Fallback
    } else if native
        && (requested == WindowControls::Hide
            || (requested == WindowControls::AlwaysShow && profile != SessionProfile::Conventional))
    {
        WindowDecoration::Fallback
    } else if native {
        WindowDecoration::System
    } else {
        WindowDecoration::Compositor
    }
}

pub async fn desktop_info(
    window: WebviewWindow,
    settings: GlobalSettings,
) -> Result<DesktopInfo, CommandError> {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let target = window.clone();
    window
        .run_on_main_thread(move || {
            let decoration = apply(&target, &settings);
            #[cfg(target_os = "linux")]
            let (session, tray_available, tray_configured) =
                linux::session_info(&target, &settings);
            #[cfg(not(target_os = "linux"))]
            let (session, tray_available) = (String::new(), false);
            let info = DesktopInfo {
                version: target.app_handle().package_info().version.to_string(),
                system: std::env::consts::OS.into(),
                architecture: std::env::consts::ARCH.into(),
                session,
                decoration,
                tray_available,
                tray_effective: false,
            };
            #[cfg(target_os = "linux")]
            if tray_configured {
                if linux::item_registered() {
                    let _ = sender.try_send(DesktopInfo {
                        tray_effective: true,
                        ..info
                    });
                } else {
                    // The GTK main loop must run to register the item with the watcher.
                    gtk::glib::timeout_add_local_once(
                        std::time::Duration::from_millis(350),
                        move || {
                            let _ = sender.try_send(DesktopInfo {
                                tray_effective: linux::item_registered(),
                                ..info
                            });
                        },
                    );
                }
                return;
            }
            let _ = sender.try_send(info);
        })
        .map_err(|_| ErrorCode::PlatformUnavailable)?;
    receiver
        .recv()
        .await
        .ok_or(ErrorCode::PlatformUnavailable.into())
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
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, filename, english);
        Err(ErrorCode::PlatformUnavailable.into())
    }
    #[cfg(target_os = "linux")]
    {
        let (sender, mut receiver) = tauri::async_runtime::channel(1);
        let target = window.clone();
        window
            .run_on_main_thread(move || {
                gtk::glib::MainContext::default().spawn_local(async move {
                    let _ = sender.try_send(linux::choose_json(&target, filename, english).await);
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
    fn window_policy_keeps_a_safe_fallback() {
        assert_eq!(
            decoration(SessionProfile::Tiling, WindowControls::Automatic),
            Decoration::Compositor
        );
        assert_eq!(
            decoration(SessionProfile::Tiling, WindowControls::AlwaysShow),
            Decoration::SystemDefault
        );
        assert_eq!(
            decoration(SessionProfile::Tiling, WindowControls::Hide),
            Decoration::Compositor
        );
        for profile in [SessionProfile::Conventional, SessionProfile::Unknown] {
            for preference in [
                WindowControls::Automatic,
                WindowControls::AlwaysShow,
                WindowControls::Hide,
            ] {
                assert_eq!(decoration(profile, preference), Decoration::SystemDefault);
            }
        }
    }
}
