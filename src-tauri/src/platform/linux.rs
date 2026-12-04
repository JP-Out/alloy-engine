use gtk::prelude::*;
use tauri::WebviewWindow;

use super::SessionProfile;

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

#[cfg(test)]
mod tests {
    use super::*;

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
