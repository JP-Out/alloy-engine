//! Release channel of this build (06.6.1, D1).
//!
//! The channel comes only from the Tauri configuration compiled into the
//! binary: `tauri.conf.json` for Stable and the `tauri.dev.conf.json` overlay
//! for Development. No environment variable, frontend argument or editable
//! preference can change it. Every component that depends on the channel
//! (window title, tray, single instance, safety records and the Dev badge)
//! reads the identity installed here.

use std::sync::OnceLock;

use alloy_core::safety::ReleaseChannel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelIdentity {
    pub channel: ReleaseChannel,
    /// Tauri identifier. Selects the data directory and the WebKit storage, and
    /// is the GTK program name, hence the Wayland `app_id` and Hyprland class.
    pub identifier: &'static str,
    /// Product name and window title.
    pub name: &'static str,
    /// StatusNotifier tray ID.
    pub tray_id: &'static str,
}

pub const STABLE: ChannelIdentity = ChannelIdentity {
    channel: ReleaseChannel::Stable,
    identifier: "com.alloyengine.desktop",
    name: "Alloy Engine",
    tray_id: "alloy-engine",
};

pub const DEVELOPMENT: ChannelIdentity = ChannelIdentity {
    channel: ReleaseChannel::Development,
    identifier: "com.alloyengine.desktop.dev",
    name: "Alloy Engine Dev",
    tray_id: "alloy-engine-dev",
};

/// Interface and object exported by the primary instance of each channel.
pub const INSTANCE_INTERFACE: &str = "com.alloyengine.desktop.Instance";
pub const INSTANCE_PATH: &str = "/com/alloyengine/desktop/Instance";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownChannel;

impl std::fmt::Display for UnknownChannel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("configuração sem canal aprovado (identifier ou productName)")
    }
}

impl ChannelIdentity {
    /// Accepts only the approved pairs of identifier and product name. A
    /// misconfigured overlay must not start with a mixed identity.
    pub fn from_config(
        identifier: &str,
        product_name: Option<&str>,
    ) -> Result<Self, UnknownChannel> {
        [STABLE, DEVELOPMENT]
            .into_iter()
            .find(|identity| {
                identity.identifier == identifier && product_name == Some(identity.name)
            })
            .ok_or(UnknownChannel)
    }

    /// Script run in the main frame before the frontend loads. It gives the
    /// page the channel synchronously, so it never has to guess; the value is
    /// read-only and comes from this identity, not from the page.
    pub fn init_script(self) -> String {
        format!(
            "Object.defineProperty(window,\"__ALLOY_RELEASE_CHANNEL__\",{{value:\"{}\",writable:false,configurable:false}});",
            self.channel.as_str()
        )
    }

    /// Well-known D-Bus name held by the running instance of this channel.
    pub fn instance_bus_name(self) -> String {
        format!("{}.Instance", self.identifier)
    }

    /// Last component of the StatusNotifierItem object path. `tray-icon`
    /// prefixes the ID and libappindicator replaces other characters by `_`.
    pub fn tray_item_name(self) -> String {
        format!("tray-icon tray app {}", self.tray_id)
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    }
}

static CURRENT: OnceLock<ChannelIdentity> = OnceLock::new();

/// Installs the identity of this process once, before any component uses it.
pub fn install(identity: ChannelIdentity) {
    let _ = CURRENT.set(identity);
}

/// Identity of this process. Stable when nothing was installed (unit tests).
pub fn current() -> ChannelIdentity {
    CURRENT.get().copied().unwrap_or(STABLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = include_str!("../tauri.conf.json");
    const OVERLAY: &str = include_str!("../tauri.dev.conf.json");

    fn field<'a>(document: &'a serde_json::Value, name: &str) -> Option<&'a str> {
        document.get(name).and_then(serde_json::Value::as_str)
    }

    #[test]
    fn configurations_resolve_to_the_approved_identities() {
        let base: serde_json::Value = serde_json::from_str(BASE).unwrap();
        let overlay: serde_json::Value = serde_json::from_str(OVERLAY).unwrap();
        let stable = ChannelIdentity::from_config(
            field(&base, "identifier").unwrap(),
            field(&base, "productName"),
        );
        assert_eq!(stable, Ok(STABLE));
        let development = ChannelIdentity::from_config(
            field(&overlay, "identifier").unwrap(),
            field(&overlay, "productName"),
        );
        assert_eq!(development, Ok(DEVELOPMENT));
        // The overlay changes only the channel identity: the window list,
        // security policy and build commands come from the base file.
        let keys: Vec<_> = overlay.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["$schema", "identifier", "productName"]);
        // `enableGTKAppId` does not change the Wayland app_id under GTK 3 and
        // makes a second GtkApplication re-run the Tauri setup (06.6.1).
        assert_eq!(base.pointer("/app/enableGTKAppId"), None);
    }

    #[test]
    fn mixed_or_unknown_configurations_are_refused() {
        for (identifier, name) in [
            (STABLE.identifier, Some(DEVELOPMENT.name)),
            (DEVELOPMENT.identifier, Some(STABLE.name)),
            (DEVELOPMENT.identifier, None),
            ("com.alloyengine.desktop.pre-v0.1.0", Some(STABLE.name)),
            ("com.example.dev", Some(DEVELOPMENT.name)),
        ] {
            assert_eq!(
                ChannelIdentity::from_config(identifier, name),
                Err(UnknownChannel)
            );
        }
    }

    #[test]
    fn channels_never_share_an_identity_resource() {
        assert_ne!(STABLE.identifier, DEVELOPMENT.identifier);
        assert_ne!(STABLE.tray_id, DEVELOPMENT.tray_id);
        assert_ne!(STABLE.instance_bus_name(), DEVELOPMENT.instance_bus_name());
        assert_ne!(STABLE.tray_item_name(), DEVELOPMENT.tray_item_name());
        assert_eq!(STABLE.tray_item_name(), "tray_icon_tray_app_alloy_engine");
        assert_eq!(
            DEVELOPMENT.tray_item_name(),
            "tray_icon_tray_app_alloy_engine_dev"
        );
        assert_eq!(
            DEVELOPMENT.init_script(),
            "Object.defineProperty(window,\"__ALLOY_RELEASE_CHANNEL__\",{value:\"development\",writable:false,configurable:false});"
        );
        assert!(STABLE.init_script().contains("value:\"stable\""));
        assert_eq!(STABLE.channel, ReleaseChannel::Stable);
        assert_eq!(DEVELOPMENT.channel, ReleaseChannel::Development);
    }
}
