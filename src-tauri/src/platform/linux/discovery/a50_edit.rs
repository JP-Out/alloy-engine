use std::sync::mpsc::SyncSender;

use alloy_core::astro::{
    AstroActivity, AstroOutcome, NoiseGate,
    protocol::Request,
    transport::{Context, Gates, NativeChange, NativeState},
};

// The desktop trials (Gates F, G and H) authorize these volatile changes. The
// Stable profile grants them; the Development channel needs its opt-in.
const RELEASED: Gates = Gates {
    sidetone: true,
    noise_gate: true,
    alerts: true,
    ..Gates::READ_ONLY
};

pub(super) fn process_gates() -> Gates {
    select_gates(process_mode())
}

/// `ALLOY_ASTRO_HID_NATIVE` in Development; `enabled` from the Stable profile.
fn process_mode() -> Option<&'static str> {
    let grants = crate::capabilities::process();
    crate::capabilities::Grants::mode(&grants.native, "enabled")
}

fn select_gates(mode: Option<&str>) -> Gates {
    match mode {
        Some("enabled") => RELEASED,
        // Isolate validation of the desktop path to one capability already
        // verified against the device. The caller also needs an authorized ACL.
        Some("validation-sidetone") => Gates {
            sidetone: true,
            ..Gates::READ_ONLY
        },
        Some("validation-noise-gate") => Gates {
            noise_gate: true,
            ..Gates::READ_ONLY
        },
        Some("validation-alerts") => Gates {
            alerts: true,
            ..Gates::READ_ONLY
        },
        _ => Gates::READ_ONLY,
    }
}

pub(crate) struct Edit {
    pub context: Context,
    pub change: NativeChange,
    pub expected: NativeState,
    pub operation: u32,
    pub revision: u32,
}

impl Edit {
    pub(crate) fn permits_process_mode(&self) -> bool {
        self.permits_mode(process_mode())
    }

    fn permits_mode(&self, mode: Option<&str>) -> bool {
        match (mode, self.expected, self.change) {
            (Some("enabled"), _, change) => RELEASED.permits_change(change),
            (
                Some("validation-sidetone"),
                NativeState::Sidetone(previous),
                NativeChange::Sidetone(next),
            ) => previous.saved == 0 && matches!((previous.active, next), (0, 1) | (1, 0)),
            (
                Some("validation-noise-gate"),
                NativeState::NoiseGate(previous),
                NativeChange::NoiseGate(next),
            ) => {
                previous.saved == NoiseGate::Home
                    && matches!(
                        (previous.active, next),
                        (NoiseGate::Home, NoiseGate::Tournament)
                            | (NoiseGate::Tournament, NoiseGate::Home)
                    )
            }
            (
                Some("validation-alerts"),
                NativeState::Alerts(previous),
                NativeChange::Alerts(next),
            ) => previous.saved == 35 && matches!((previous.active, next), (35, 34) | (34, 35)),
            _ => false,
        }
    }
}

pub(super) struct Job {
    pub edit: Edit,
    pub view_epoch: u64,
    pub response: SyncSender<AstroOutcome>,
}

pub(super) struct Active {
    pub context: Context,
    pub change: NativeChange,
    pub view_epoch: u64,
}

pub(super) fn visible(activity: &AstroActivity, context: &Context, change: NativeChange) -> bool {
    matches!(activity, AstroActivity::Device {id, generation, controls}
        if *id == context.device && *generation == context.usb_generation
            && *controls != matches!(change, NativeChange::Alerts(_)))
}

pub(super) fn matches_command(change: NativeChange, request: Request) -> bool {
    matches!((change, request),
        (NativeChange::Sidetone(expected), Request::SetSidetone(value)) if expected == value)
        || matches!((change, request),
        (NativeChange::NoiseGate(expected), Request::SetNoiseGate(value)) if expected == value)
        || matches!((change, request),
        (NativeChange::Alerts(expected), Request::SetAlerts(value)) if expected == value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::DeviceId;

    #[test]
    fn pending_write_authorizes_only_its_value_view_and_current_device() {
        let device = DeviceId::from_verified_key("a50-a").unwrap();
        let context = Context {
            device: device.clone(),
            usb_generation: 3,
            hid_generation: 2,
        };
        let controls = AstroActivity::Device {
            id: device.clone(),
            generation: context.usb_generation,
            controls: true,
        };
        let settings = AstroActivity::Device {
            id: device,
            generation: context.usb_generation,
            controls: false,
        };
        let change = NativeChange::NoiseGate(NoiseGate::Tournament);
        assert!(visible(&controls, &context, change));
        assert!(!visible(&settings, &context, change));
        assert!(!visible(&AstroActivity::Hidden, &context, change));
        assert!(visible(&settings, &context, NativeChange::Alerts(4)));
        let replacement = Context {
            usb_generation: 4,
            ..context
        };
        assert!(!visible(&controls, &replacement, change));
        assert!(matches_command(
            change,
            Request::SetNoiseGate(NoiseGate::Tournament)
        ));
        assert!(!matches_command(
            change,
            Request::SetNoiseGate(NoiseGate::Home)
        ));
        assert!(!matches_command(change, Request::SetSidetone(1)));
    }

    #[test]
    fn trials_only_enable_one_capability_with_confirmed_bench_evidence() {
        for default in [None, Some("unknown")] {
            let gates = select_gates(default);
            assert!(gates.read && !gates.sidetone && !gates.noise_gate && !gates.alerts);
        }
        let sidetone = select_gates(Some("validation-sidetone"));
        assert!(sidetone.permits_change(NativeChange::Sidetone(1)));
        assert!(!sidetone.permits_change(NativeChange::NoiseGate(NoiseGate::Tournament)));
        let gate = select_gates(Some("validation-noise-gate"));
        assert!(gate.permits_change(NativeChange::NoiseGate(NoiseGate::Tournament)));
        assert!(!gate.permits_change(NativeChange::Sidetone(1)));
        assert!(!gate.permits_change(NativeChange::Alerts(34)));
        let alerts = select_gates(Some("validation-alerts"));
        assert!(alerts.permits_change(NativeChange::Alerts(34)));
        assert!(!alerts.permits_change(NativeChange::Sidetone(1)));
        assert!(!alerts.permits_change(NativeChange::NoiseGate(NoiseGate::Home)));
        let released = select_gates(Some("enabled"));
        assert!(released.permits_change(NativeChange::Sidetone(1)));
        assert!(released.permits_change(NativeChange::NoiseGate(NoiseGate::Tournament)));
        assert!(released.permits_change(NativeChange::Alerts(34)));
    }

    #[test]
    fn alert_trial_only_accepts_the_verified_round_trip() {
        let edit = |active, saved, next| Edit {
            context: Context {
                device: DeviceId::from_verified_key("a50-a").unwrap(),
                usb_generation: 3,
                hid_generation: 2,
            },
            change: NativeChange::Alerts(next),
            expected: NativeState::Alerts(alloy_core::astro::NativePercent { active, saved }),
            revision: 1,
            operation: 1,
        };
        let trial = Some("validation-alerts");
        assert!(edit(35, 35, 34).permits_mode(trial));
        assert!(edit(34, 35, 35).permits_mode(trial));
        assert!(!edit(34, 34, 35).permits_mode(trial));
        assert!(!edit(35, 35, 36).permits_mode(trial));
        assert!(!edit(35, 35, 34).permits_mode(None));
    }
}
