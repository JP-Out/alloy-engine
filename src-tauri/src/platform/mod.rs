#[cfg(target_os = "linux")]
mod linux;

use tauri::WebviewWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionProfile {
    Tiling,
    Conventional,
    Unknown,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum WindowControls {
    #[default]
    Automatic,
    #[allow(
        dead_code,
        reason = "Opção reservada para a futura preferência de Aparência"
    )]
    AlwaysShow,
    #[allow(
        dead_code,
        reason = "Opção reservada para a futura preferência de Aparência"
    )]
    Hide,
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

pub fn prepare_window(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    let profile = linux::session_profile(window);
    #[cfg(not(target_os = "linux"))]
    let profile = SessionProfile::Unknown;

    let requested = WindowControls::default();
    if decoration(profile, requested) == Decoration::Compositor
        && let Err(error) = window.set_decorations(false)
    {
        eprintln!("Decoração do compositor indisponível, mantendo decoração padrão: {error}");
        window.set_decorations(true)?;
    }
    Ok(())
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
