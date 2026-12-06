use std::sync::mpsc::SyncSender;

use alloy_core::astro::{
    AstroActivity, AstroOutcome, NoiseGate,
    protocol::Request,
    transport::{Context, Gates, NativeChange, NativeState},
};

// Only the two capabilities confirmed in the integrated desktop trial are
// released. The explicit process opt-in still controls whether either is writable.
const RELEASED: Gates = Gates {
    sidetone: true,
    noise_gate: true,
    ..Gates::READ_ONLY
};

pub(super) fn process_gates() -> Gates {
    select_gates(std::env::var("ALLOY_ASTRO_HID_NATIVE").ok().as_deref())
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
        let mode = std::env::var("ALLOY_ASTRO_HID_NATIVE");
        match (mode.as_deref(), self.expected, self.change) {
            (Ok("enabled"), _, _) => true,
            (
                Ok("validation-sidetone"),
                NativeState::Sidetone(previous),
                NativeChange::Sidetone(next),
            ) => previous.saved == 0 && matches!((previous.active, next), (0, 1) | (1, 0)),
            (
                Ok("validation-noise-gate"),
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
        for default in [None, Some("validation-alerts"), Some("unknown")] {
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
        let released = select_gates(Some("enabled"));
        assert!(released.permits_change(NativeChange::Sidetone(1)));
        assert!(released.permits_change(NativeChange::NoiseGate(NoiseGate::Tournament)));
        assert!(!released.permits_change(NativeChange::Alerts(34)));
    }
}
