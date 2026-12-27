//! Physical capability profile of each release (06.6.3, D7).
//!
//! The Stable channel takes its physical capabilities only from the typed
//! profile below, compiled into the binary. Environment variables, IPC calls
//! and preferences cannot add a capability to it. The Development channel keeps
//! the per-process opt-ins (`ALLOY_ASTRO_*`), validation modes and device
//! simulation of the earlier stages.
//!
//! A granted capability only says that this release may use the operation.
//! Every operation still checks, at the moment it runs, the identity and
//! firmware of the device, the ACL, the USB/HID generations, the shared
//! physical safety (root, device lock, quarantines and `pending` records) and,
//! for `SAVE_VALUES`, the exact list of what else is pending: accepted by the
//! user in the Equalizer or, for the headset settings alone, everything pending
//! was changed in the Alloy on this connection (REF-058).

use std::sync::OnceLock;

use alloy_core::{DeviceModel, safety::ReleaseChannel};

/// Physical capabilities that a release can grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// HID interface 06: firmware, headset state and battery (GET only).
    HidRead,
    /// Volatile Sidetone, Noise Gate and alert volume on the headset.
    NativeControls,
    /// PipeWire writes of the verified nodes (gains and microphone mute).
    AudioWrite,
    /// Level of the physical microphone source, captured on demand.
    Meter,
    /// GET of the three EQ slots in both banks.
    EqMemoryRead,
    /// Slot activation, volatile bands and names, and their restoration.
    EqVolatileWrite,
    /// `SAVE_VALUES`: persistent save of the active configuration.
    EqPersistentSave,
    /// VATA PRO lighting reading (`03` and `05`), only through the setgid
    /// helper installed by the package (07.4, 07.5).
    VataLightingRead,
    /// VATA PRO lighting writes released in 07.5, only through the helper.
    VataLightingWrite,
    /// Finding the Logitech DEX, by cable or receiver, and reading it.
    DexRead,
    /// Live adjustment of DPI, LOD and report rate, never the mouse memory.
    DexAdjust,
    /// Saving DPI levels, LOD and report rate in the mouse memory, only through
    /// "Gravar no mouse".
    DexSave,
}

/// Firmware combinations under which an operation was verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareScope {
    /// Reading does not depend on a firmware combination.
    Any,
    /// Only base `40372.43` with headset `39964.43`, read on the same USB/HID
    /// instance. The release never widens it.
    Validated,
    /// Redragon VATA PRO revision `0105`, verified by the identity verdict of
    /// the core in the application and again in the helper, and matched by
    /// the udev rule. No other revision reaches the helper.
    VataRevision0105,
    /// Logitech DEX with the USB revisions, report descriptor and Model ID of
    /// the bench. Adjusting and saving also need the known format of its memory,
    /// and saving the firmware versions of the bench, checked by the core before
    /// each gesture.
    DexKnownModel,
}

/// One capability released for product use, with its provenance.
#[derive(Debug, Clone, Copy)]
pub struct Release {
    pub capability: Capability,
    pub models: &'static [DeviceModel],
    pub firmware: FirmwareScope,
    /// Capabilities that must also be granted.
    pub requires: &'static [Capability],
    /// Gate and evidence in ASTRO_A50.md and TESTING.md (documentation).
    #[allow(dead_code)]
    pub evidence: &'static str,
}

const A50: &[DeviceModel] = &[DeviceModel::AstroA50Gen4PcXbox];
const VATA: &[DeviceModel] = &[DeviceModel::RedragonVataProAbnt2];
const DEX: &[DeviceModel] = &[DeviceModel::LogitechSuperlight2Dex];

/// Capabilities of the Stable release. Anything absent stays unavailable.
pub const STABLE_PROFILE: &[Release] = &[
    Release {
        capability: Capability::HidRead,
        models: A50,
        firmware: FirmwareScope::Any,
        requires: &[],
        evidence: "Gates A e B; firmware, estado e bateria (Etapa 05.1)",
    },
    Release {
        capability: Capability::NativeControls,
        models: A50,
        firmware: FirmwareScope::Validated,
        requires: &[Capability::HidRead],
        evidence: "Gates F, G e H (Sidetone, Noise Gate e alertas)",
    },
    Release {
        capability: Capability::AudioWrite,
        models: A50,
        firmware: FirmwareScope::Any,
        requires: &[],
        evidence: "Gates C a E (ganhos Game, Chat e microfone, mute e balanço) e REF-018",
    },
    Release {
        capability: Capability::Meter,
        models: A50,
        firmware: FirmwareScope::Any,
        requires: &[],
        evidence: "Gate I (fonte física exclusiva, captura sob demanda)",
    },
    Release {
        capability: Capability::EqMemoryRead,
        models: A50,
        firmware: FirmwareScope::Any,
        requires: &[Capability::HidRead],
        evidence: "Gates 1 e 2 da memória (dupla leitura concordante)",
    },
    Release {
        capability: Capability::EqVolatileWrite,
        models: A50,
        firmware: FirmwareScope::Validated,
        requires: &[Capability::EqMemoryRead],
        evidence: "Gates 3 a 5 da memória (ativação, bandas, nome e restauração)",
    },
    Release {
        capability: Capability::EqPersistentSave,
        models: A50,
        firmware: FirmwareScope::Validated,
        requires: &[Capability::EqVolatileWrite],
        evidence: "Gates 6A a 6C e 7 (SAVE_VALUES com dois ciclos de energia)",
    },
    Release {
        capability: Capability::VataLightingRead,
        models: VATA,
        firmware: FirmwareScope::VataRevision0105,
        requires: &[],
        evidence: "Leitura real da 07.4 e gates 1 a 6 da 07.5 pelo auxiliar setgid",
    },
    Release {
        capability: Capability::VataLightingWrite,
        models: VATA,
        firmware: FirmwareScope::VataRevision0105,
        requires: &[Capability::VataLightingRead],
        evidence: "Gates 1 a 6 da 07.5 e bancada da velocidade 0-5 do Spectrum",
    },
    Release {
        capability: Capability::DexRead,
        models: DEX,
        firmware: FirmwareScope::DexKnownModel,
        requires: &[],
        evidence: "Leitura pelo app no aparelho, receptor e cabo (25/12/2026)",
    },
    Release {
        capability: Capability::DexAdjust,
        models: DEX,
        firmware: FirmwareScope::DexKnownModel,
        requires: &[Capability::DexRead],
        evidence: "Ajuste pelo app no aparelho, receptor e cabo (26/12/2026)",
    },
    Release {
        capability: Capability::DexSave,
        models: DEX,
        firmware: FirmwareScope::DexKnownModel,
        requires: &[Capability::DexAdjust],
        evidence: "Gravação pelo app no aparelho, receptor e cabo (26/12/2026)",
    },
];

/// Origin of a capability that has modes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Grant {
    #[default]
    Denied,
    /// Released by the profile of this release.
    Profile,
    /// Development opt-in, with the raw mode of its variable.
    Environment(String),
}

impl Grant {
    #[cfg(test)]
    pub fn granted(&self) -> bool {
        *self != Self::Denied
    }
}

/// Capabilities that this process may use, before the per-operation checks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Grants {
    pub channel: Option<ReleaseChannel>,
    pub hid_read: bool,
    pub native: Grant,
    /// PipeWire writes: gains, microphone mute and balance.
    pub audio: Grant,
    pub meter: Grant,
    pub eq_read: bool,
    pub eq_write: bool,
    pub eq_save: bool,
    /// Native and volatile EQ writes also need the validated firmware pair.
    /// `SAVE_VALUES` always needs it, in every channel.
    pub validated_firmware_writes: bool,
    /// Device simulation (`ALLOY_SIMULATION_SCENARIO`, `ALLOY_ASTRO_DEMO`,
    /// simulated EQ memory). Development only (D3).
    pub simulation: bool,
    /// Reading of the VATA PRO lighting (07.4). Stable (07.6): only through
    /// the setgid helper of the package, never the direct node access.
    pub vata_read: crate::inventory::vata::ReadMode,
    /// Lighting writes of the VATA PRO (07.5), only through the setgid helper
    /// or, in Development, the labelled bench fixture.
    pub vata_write: bool,
    /// Finding and reading the Logitech DEX.
    pub dex_read: bool,
    /// Live adjustment of the real DEX, never its memory.
    pub dex_adjust: bool,
    /// "Gravar no mouse" on the real DEX, never automatic.
    pub dex_save: bool,
    /// Development variables that this Stable process ignored, by name only.
    pub ignored: Vec<&'static str>,
}

/// Variables of the Development channel: physical opt-ins, validation modes,
/// device simulation. Bench variables only exist in ignored test binaries.
pub const DEVELOPMENT_VARIABLES: &[&str] = &[
    "ALLOY_ASTRO_HID_READ",
    "ALLOY_ASTRO_HID_NATIVE",
    "ALLOY_ASTRO_AUDIO_WRITE",
    "ALLOY_ASTRO_METER",
    "ALLOY_ASTRO_EQ_READ",
    "ALLOY_ASTRO_EQ_WRITE",
    "ALLOY_ASTRO_EQ_SAVE",
    "ALLOY_ASTRO_DEMO",
    "ALLOY_SIMULATION_SCENARIO",
    "ALLOY_VATA_READ",
    "ALLOY_VATA_WRITE",
    "ALLOY_DEX_READ",
    "ALLOY_DEX_ADJUST",
    "ALLOY_DEX_SAVE",
];

/// Released in Stable for the catalog models of its entry. Each capability
/// belongs to the protocol of one model: the ASTRO A50 Gen 4, the VATA PRO or
/// the Logitech DEX.
fn released(capability: Capability) -> bool {
    let Some(entry) = STABLE_PROFILE
        .iter()
        .find(|entry| entry.capability == capability && !entry.models.is_empty())
    else {
        return false;
    };
    entry.requires.iter().all(|&required| released(required))
}

fn vata_read(env: &impl Fn(&str) -> Option<String>) -> crate::inventory::vata::ReadMode {
    use crate::inventory::vata::ReadMode;
    match env("ALLOY_VATA_READ").as_deref() {
        Some("read-only") => ReadMode::Device,
        Some("helper") => ReadMode::Helper,
        Some("bench-fixture") => ReadMode::BenchFixture,
        _ => ReadMode::Disabled,
    }
}

impl Grants {
    /// Resolves the grants of a channel. `env` reads a variable; the Stable
    /// channel only uses it to record what it ignored.
    pub fn resolve(channel: ReleaseChannel, env: impl Fn(&str) -> Option<String>) -> Self {
        match channel {
            ReleaseChannel::Stable => Self::stable(&env),
            ReleaseChannel::Development => Self::development(&env),
        }
    }

    fn stable(env: &impl Fn(&str) -> Option<String>) -> Self {
        let grant = |capability| {
            if released(capability) {
                Grant::Profile
            } else {
                Grant::Denied
            }
        };
        Self {
            channel: Some(ReleaseChannel::Stable),
            hid_read: released(Capability::HidRead),
            native: grant(Capability::NativeControls),
            audio: grant(Capability::AudioWrite),
            meter: grant(Capability::Meter),
            eq_read: released(Capability::EqMemoryRead),
            eq_write: released(Capability::EqVolatileWrite),
            eq_save: released(Capability::EqPersistentSave),
            validated_firmware_writes: STABLE_PROFILE
                .iter()
                .any(|entry| entry.firmware == FirmwareScope::Validated),
            simulation: false,
            vata_read: if released(Capability::VataLightingRead) {
                crate::inventory::vata::ReadMode::Helper
            } else {
                crate::inventory::vata::ReadMode::Disabled
            },
            vata_write: released(Capability::VataLightingWrite),
            dex_read: released(Capability::DexRead),
            dex_adjust: released(Capability::DexAdjust),
            dex_save: released(Capability::DexSave),
            ignored: DEVELOPMENT_VARIABLES
                .iter()
                .copied()
                .filter(|name| env(name).is_some())
                .collect(),
        }
    }

    /// Same opt-ins as the earlier stages, with their dependencies explicit.
    fn development(env: &impl Fn(&str) -> Option<String>) -> Self {
        let is = |name, value: &str| env(name).as_deref() == Some(value);
        let mode = |name| env(name).map_or(Grant::Denied, Grant::Environment);
        let hid_read = is("ALLOY_ASTRO_HID_READ", "read-only");
        let eq_read = hid_read && is("ALLOY_ASTRO_EQ_READ", "validation");
        let eq_write = eq_read && is("ALLOY_ASTRO_EQ_WRITE", "enabled");
        let dex_read = is("ALLOY_DEX_READ", "read-only");
        let dex_adjust = dex_read && is("ALLOY_DEX_ADJUST", "enabled");
        Self {
            channel: Some(ReleaseChannel::Development),
            hid_read,
            native: if hid_read {
                mode("ALLOY_ASTRO_HID_NATIVE")
            } else {
                Grant::Denied
            },
            audio: mode("ALLOY_ASTRO_AUDIO_WRITE"),
            meter: mode("ALLOY_ASTRO_METER"),
            eq_read,
            eq_write,
            eq_save: eq_write && is("ALLOY_ASTRO_EQ_SAVE", "enabled"),
            validated_firmware_writes: false,
            simulation: true,
            vata_read: vata_read(env),
            // Writes never use the direct node access of `read-only`: only the
            // helper, which validates on its own, or the bench fixture.
            vata_write: matches!(
                vata_read(env),
                crate::inventory::vata::ReadMode::Helper
                    | crate::inventory::vata::ReadMode::BenchFixture
            ) && is("ALLOY_VATA_WRITE", "enabled"),
            dex_read,
            dex_adjust,
            dex_save: dex_adjust && is("ALLOY_DEX_SAVE", "enabled"),
            ignored: Vec::new(),
        }
    }

    /// Mode string of a grant for the selectors of the earlier stages.
    pub fn mode<'a>(grant: &'a Grant, released: &'a str) -> Option<&'a str> {
        match grant {
            Grant::Denied => None,
            Grant::Profile => Some(released),
            Grant::Environment(mode) => Some(mode),
        }
    }

    /// The meter diagnostic of Gate I. Development only.
    pub fn meter_validation(&self) -> bool {
        self.meter == Grant::Environment("validation".into())
    }

    /// Whether native and volatile EQ writes need the validated firmware pair.
    /// Fails closed: only a resolved Development process lifts the lock, so a
    /// session created before `install` or without a channel never skips it.
    pub fn firmware_locked(&self) -> bool {
        self.validated_firmware_writes || self.channel != Some(ReleaseChannel::Development)
    }
}

/// Firmware of a device, as the interface and the worker both judge it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareCheck {
    /// The base and a current headset reading are the pair of the evidence.
    Validated,
    /// Both were read and at least one differs: a specific refusal reason.
    Unvalidated,
    /// The base or a current headset reading is missing (headset away, stale
    /// reading after a loss of communication, or not read yet).
    Unknown,
}

impl FirmwareCheck {
    /// Native writes: the base read on this USB/HID instance and a headset
    /// reading taken since it last became reachable (`Current`). A stale
    /// headset reading never authorizes, because another headset may have
    /// been paired with the same base since then.
    pub fn native(
        base: Option<&alloy_core::astro::FirmwareReading>,
        headset: Option<&alloy_core::astro::FirmwareReading>,
    ) -> Self {
        let headset =
            headset.filter(|headset| headset.freshness == alloy_core::ValueFreshness::Current);
        match (base, headset) {
            (Some(base), Some(headset)) => Self::of(validated_firmware(
                Some(&base.version),
                Some(&headset.version),
            )),
            _ => Self::Unknown,
        }
    }

    pub fn of(validated: bool) -> Self {
        if validated {
            Self::Validated
        } else {
            Self::Unvalidated
        }
    }

    /// Whether a write under `locked` may proceed with this firmware.
    pub fn permits(self, locked: bool) -> bool {
        !locked || self == Self::Validated
    }
}

/// True for the firmware pair of the evidence, as the telemetry formats it.
pub fn validated_firmware(base: Option<&str>, headset: Option<&str>) -> bool {
    use alloy_core::astro::equalizer::save_preflight::{
        VALIDATED_BASE_FIRMWARE as BASE, VALIDATED_HEADSET_FIRMWARE as HEADSET,
    };
    base == Some(format!("{}.{}", BASE.0, BASE.1).as_str())
        && headset == Some(format!("{}.{}", HEADSET.0, HEADSET.1).as_str())
}

static PROCESS: OnceLock<Grants> = OnceLock::new();

/// Resolves the grants of this process once, after the channel identity.
/// Records ignored Development variables in the diagnostic, by name only.
pub fn install(channel: ReleaseChannel) {
    let grants = Grants::resolve(channel, |name| std::env::var(name).ok());
    if !grants.ignored.is_empty() {
        eprintln!(
            "Alloy Engine: variáveis do canal Development ignoradas na Stable: {}",
            grants.ignored.join(", ")
        );
    }
    let _ = PROCESS.set(grants);
}

/// Grants of this process. Nothing is granted before `install` (unit tests).
pub fn process() -> &'static Grants {
    static NONE: OnceLock<Grants> = OnceLock::new();
    PROCESS
        .get()
        .unwrap_or_else(|| NONE.get_or_init(Grants::default))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    const ALL_OPT_INS: &[(&str, &str)] = &[
        ("ALLOY_ASTRO_HID_READ", "read-only"),
        ("ALLOY_ASTRO_HID_NATIVE", "validation-alerts"),
        ("ALLOY_ASTRO_AUDIO_WRITE", "validation"),
        ("ALLOY_ASTRO_METER", "validation"),
        ("ALLOY_ASTRO_EQ_READ", "validation"),
        ("ALLOY_ASTRO_EQ_WRITE", "enabled"),
        ("ALLOY_ASTRO_EQ_SAVE", "enabled"),
        ("ALLOY_ASTRO_DEMO", "diverged"),
        ("ALLOY_SIMULATION_SCENARIO", "\"populated\""),
        ("ALLOY_VATA_READ", "read-only"),
        ("ALLOY_VATA_WRITE", "enabled"),
        ("ALLOY_DEX_READ", "read-only"),
        ("ALLOY_DEX_ADJUST", "enabled"),
        ("ALLOY_DEX_SAVE", "enabled"),
    ];

    #[test]
    fn stable_grants_released_capabilities_without_variables() {
        let grants = Grants::resolve(ReleaseChannel::Stable, |_| None);
        assert!(grants.hid_read && grants.eq_read && grants.eq_write && grants.eq_save);
        assert_eq!(grants.native, Grant::Profile);
        assert_eq!(grants.audio, Grant::Profile);
        assert_eq!(grants.meter, Grant::Profile);
        assert!(grants.validated_firmware_writes);
        assert!(!grants.simulation && grants.ignored.is_empty());
        // VATA PRO (07.6): only the helper of the package, never direct access
        // or the bench fixture.
        assert_eq!(grants.vata_read, crate::inventory::vata::ReadMode::Helper);
        assert!(grants.vata_write);
        assert!(grants.dex_read && grants.dex_adjust && grants.dex_save);
    }

    #[test]
    fn variables_never_change_the_stable_grants() {
        let clean = Grants::resolve(ReleaseChannel::Stable, |_| None);
        let mut noisy = Grants::resolve(ReleaseChannel::Stable, env(ALL_OPT_INS));
        assert_eq!(noisy.ignored.len(), DEVELOPMENT_VARIABLES.len());
        // Only the names are recorded, never the values.
        assert!(noisy.ignored.iter().all(|name| !name.contains('=')));
        noisy.ignored.clear();
        assert_eq!(noisy, clean);
        // Disabling values cannot narrow the profile either: it is not an opt-in.
        let off = Grants::resolve(
            ReleaseChannel::Stable,
            env(&[
                ("ALLOY_ASTRO_HID_READ", "off"),
                ("ALLOY_ASTRO_EQ_SAVE", "no"),
            ]),
        );
        assert_eq!(off.hid_read, clean.hid_read);
    }

    #[test]
    fn vata_modes_are_development_opt_ins_and_stable_uses_the_helper() {
        use crate::inventory::vata::ReadMode;
        for (value, write) in [
            ("read-only", "enabled"),
            ("bench-fixture", "enabled"),
            ("", ""),
        ] {
            let stable = Grants::resolve(ReleaseChannel::Stable, move |name| match name {
                "ALLOY_VATA_READ" => Some(value.to_owned()),
                "ALLOY_VATA_WRITE" => Some(write.to_owned()),
                _ => None,
            });
            assert_eq!(stable.vata_read, ReadMode::Helper, "{value}");
            assert!(stable.vata_write);
            assert_eq!(stable.ignored, ["ALLOY_VATA_READ", "ALLOY_VATA_WRITE"]);
        }
        let dev = |value: &'static str| {
            Grants::resolve(ReleaseChannel::Development, move |name| {
                (name == "ALLOY_VATA_READ").then(|| value.to_owned())
            })
            .vata_read
        };
        assert_eq!(dev("read-only"), ReadMode::Device);
        assert_eq!(dev("helper"), ReadMode::Helper);
        assert_eq!(dev("bench-fixture"), ReadMode::BenchFixture);
        for other in ["", "enabled", "write", "READ-ONLY"] {
            assert_eq!(dev(other), ReadMode::Disabled, "{other}");
        }
        assert_eq!(
            Grants::resolve(ReleaseChannel::Development, |_| None).vata_read,
            ReadMode::Disabled
        );
    }

    #[test]
    fn the_dex_needs_an_opt_in_in_development_and_none_in_stable() {
        let grants = |channel, value: &'static str| {
            Grants::resolve(channel, move |name| {
                (name == "ALLOY_DEX_READ").then(|| value.to_owned())
            })
            .dex_read
        };
        assert!(grants(ReleaseChannel::Development, "read-only"));
        for other in ["", "enabled", "write", "READ-ONLY"] {
            assert!(!grants(ReleaseChannel::Development, other), "{other}");
        }
        // The Stable profile grants it, and no value of the variable narrows it.
        for value in ["read-only", "", "off"] {
            assert!(grants(ReleaseChannel::Stable, value), "{value}");
        }
    }

    #[test]
    fn adjusting_the_dex_needs_its_own_opt_in_over_the_reading() {
        let adjusts = |channel, variables| Grants::resolve(channel, env(variables)).dex_adjust;
        const READ: (&str, &str) = ("ALLOY_DEX_READ", "read-only");
        const ADJUST: (&str, &str) = ("ALLOY_DEX_ADJUST", "enabled");
        let dev = ReleaseChannel::Development;
        assert!(adjusts(dev, &[READ, ADJUST]));
        assert!(!adjusts(dev, &[READ]));
        assert!(!adjusts(dev, &[ADJUST]));
        assert!(!adjusts(dev, &[READ, ("ALLOY_DEX_ADJUST", "1")]));
        assert!(adjusts(ReleaseChannel::Stable, &[]));
        assert!(adjusts(
            ReleaseChannel::Stable,
            &[("ALLOY_DEX_ADJUST", "off")]
        ));
    }

    #[test]
    fn saving_on_the_dex_needs_its_own_opt_in_over_the_adjustment() {
        let saves = |channel, variables| Grants::resolve(channel, env(variables)).dex_save;
        const ALL: &[(&str, &str)] = &[
            ("ALLOY_DEX_READ", "read-only"),
            ("ALLOY_DEX_ADJUST", "enabled"),
            ("ALLOY_DEX_SAVE", "enabled"),
        ];
        let dev = ReleaseChannel::Development;
        assert!(saves(dev, ALL));
        assert!(!saves(dev, &ALL[..2]) && !saves(dev, &ALL[1..]));
        const WITHOUT_ADJUST: &[(&str, &str)] = &[ALL[0], ALL[2]];
        assert!(!saves(dev, WITHOUT_ADJUST));
        let stable = ReleaseChannel::Stable;
        assert!(saves(stable, &[]) && saves(stable, ALL));
        assert!(saves(stable, &[("ALLOY_DEX_SAVE", "off")]));
    }

    #[test]
    fn development_keeps_the_opt_ins_and_their_dependencies() {
        let none = Grants::resolve(ReleaseChannel::Development, |_| None);
        assert_eq!(
            none,
            Grants {
                channel: Some(ReleaseChannel::Development),
                simulation: true,
                ..Grants::default()
            }
        );
        let all = Grants::resolve(ReleaseChannel::Development, env(ALL_OPT_INS));
        assert!(all.hid_read && all.eq_read && all.eq_write && all.eq_save);
        assert_eq!(all.native, Grant::Environment("validation-alerts".into()));
        assert!(all.meter_validation() && !all.validated_firmware_writes);
        // Each opt-in needs its dependency, as before.
        let orphan = Grants::resolve(
            ReleaseChannel::Development,
            env(&[
                ("ALLOY_ASTRO_HID_NATIVE", "enabled"),
                ("ALLOY_ASTRO_EQ_READ", "validation"),
                ("ALLOY_ASTRO_EQ_WRITE", "enabled"),
                ("ALLOY_ASTRO_EQ_SAVE", "enabled"),
            ]),
        );
        assert!(!orphan.native.granted() && !orphan.eq_read && !orphan.eq_write);
        let no_write = Grants::resolve(
            ReleaseChannel::Development,
            env(&[
                ("ALLOY_ASTRO_HID_READ", "read-only"),
                ("ALLOY_ASTRO_EQ_READ", "validation"),
                ("ALLOY_ASTRO_EQ_SAVE", "enabled"),
            ]),
        );
        assert!(no_write.eq_read && !no_write.eq_save);
    }

    #[test]
    fn the_profile_is_closed_under_its_dependencies() {
        for entry in STABLE_PROFILE {
            assert!([A50, VATA, DEX].contains(&entry.models));
            // The VATA PRO and DEX entries only cover their own verified
            // identity, and the A50 entries never use them.
            for (models, scope) in [
                (VATA, FirmwareScope::VataRevision0105),
                (DEX, FirmwareScope::DexKnownModel),
            ] {
                assert_eq!(
                    entry.models == models,
                    entry.firmware == scope,
                    "{:?}",
                    entry.capability
                );
            }
            assert!(!entry.evidence.is_empty());
            for required in entry.requires {
                assert!(
                    STABLE_PROFILE.iter().any(|e| e.capability == *required),
                    "{:?} requires {required:?}",
                    entry.capability
                );
            }
        }
        // Every write runs only on the firmware it was verified with.
        for capability in [
            Capability::NativeControls,
            Capability::EqVolatileWrite,
            Capability::EqPersistentSave,
        ] {
            let entry = STABLE_PROFILE
                .iter()
                .find(|entry| entry.capability == capability)
                .unwrap();
            assert_eq!(entry.firmware, FirmwareScope::Validated);
        }
    }

    #[test]
    fn only_the_evidence_firmware_is_validated() {
        assert!(validated_firmware(Some("40372.43"), Some("39964.43")));
        assert!(!validated_firmware(Some("40372.43"), Some("39964.44")));
        assert!(!validated_firmware(Some("40373.43"), Some("39964.43")));
        assert!(!validated_firmware(Some("40372.43"), None));
        assert!(!validated_firmware(None, Some("39964.43")));
    }

    #[test]
    fn nothing_is_granted_before_install() {
        assert_eq!(process(), &Grants::default());
        assert!(!process().simulation);
        // A session created before the channel is resolved keeps the lock.
        assert!(process().firmware_locked());
    }

    #[test]
    fn only_a_resolved_development_process_lifts_the_firmware_lock() {
        assert!(Grants::resolve(ReleaseChannel::Stable, |_| None).firmware_locked());
        assert!(Grants::resolve(ReleaseChannel::Stable, env(ALL_OPT_INS)).firmware_locked());
        assert!(Grants::default().firmware_locked());
        assert!(!Grants::resolve(ReleaseChannel::Development, env(ALL_OPT_INS)).firmware_locked());
    }

    #[test]
    fn the_interface_and_the_worker_share_one_firmware_judgment() {
        use alloy_core::{ValueFreshness::*, astro::FirmwareReading};
        let reading = |version: &str, freshness| FirmwareReading {
            version: version.into(),
            freshness,
        };
        let (base, headset) = (reading("40372.43", Stale), reading("39964.43", Current));
        assert_eq!(
            FirmwareCheck::native(Some(&base), Some(&headset)),
            FirmwareCheck::Validated
        );
        let other = reading("39964.44", Current);
        assert_eq!(
            FirmwareCheck::native(Some(&base), Some(&other)),
            FirmwareCheck::Unvalidated
        );
        // A stale headset reading may belong to another headset of the base.
        for (base, headset) in [
            (Some(&base), Some(&reading("39964.43", Stale))),
            (None, Some(&headset)),
            (Some(&base), None),
        ] {
            assert_eq!(FirmwareCheck::native(base, headset), FirmwareCheck::Unknown);
        }
        for check in [FirmwareCheck::Unvalidated, FirmwareCheck::Unknown] {
            assert!(!check.permits(true) && check.permits(false));
        }
        assert!(FirmwareCheck::Validated.permits(true));
    }

    #[test]
    fn vata_writes_need_the_helper_or_the_fixture_and_an_explicit_opt_in() {
        let grants = |read: &'static str, write: &'static str| {
            Grants::resolve(ReleaseChannel::Development, move |name| match name {
                "ALLOY_VATA_READ" => Some(read.to_owned()),
                "ALLOY_VATA_WRITE" => Some(write.to_owned()),
                _ => None,
            })
            .vata_write
        };
        assert!(grants("helper", "enabled"));
        assert!(grants("bench-fixture", "enabled"));
        // Nunca pelo acesso direto ao nó, nem sem o opt-in exato.
        assert!(!grants("read-only", "enabled"));
        assert!(!grants("helper", "1"));
        assert!(!grants("", "enabled"));
        // Stable (07.6): the profile, never the variables, and only the helper.
        for (read, write) in [("read-only", ""), ("bench-fixture", "no")] {
            let stable = Grants::resolve(ReleaseChannel::Stable, move |name| match name {
                "ALLOY_VATA_READ" => Some(read.into()),
                "ALLOY_VATA_WRITE" => Some(write.into()),
                _ => None,
            });
            assert!(stable.vata_write);
            assert_eq!(stable.vata_read, crate::inventory::vata::ReadMode::Helper);
        }
    }
}
