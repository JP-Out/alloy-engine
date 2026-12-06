use std::sync::mpsc::SyncSender;

use alloy_core::astro::{
    AstroActivity, AstroOutcome,
    protocol::Request,
    transport::{Context, Gates, NativeChange, NativeState},
};

/// Default release remains read-only. Each production bit requires a separate
/// decision after a successful reversible bench and integrated validation.
const RELEASED: Gates = Gates::READ_ONLY;

pub(super) fn process_gates() -> Gates {
    if std::env::var("ALLOY_ASTRO_HID_NATIVE").is_ok_and(|mode| mode == "enabled") {
        RELEASED
    } else {
        Gates::READ_ONLY
    }
}

pub(crate) struct Edit {
    pub context: Context,
    pub change: NativeChange,
    pub expected: NativeState,
    pub operation: u32,
    pub revision: u32,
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
