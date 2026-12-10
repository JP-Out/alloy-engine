use alloy_core::astro::equalizer::memory::*;
use alloy_core::astro::equalizer::*;
use alloy_core::astro::*;
use alloy_core::safety::*;
use alloy_core::settings::*;
use alloy_core::*;
use std::{fmt::Write, fs, path::Path};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut output = format!(
        "// Gerado pelo alloy-core. Use npm run contracts:generate.\nexport const CONTRACT_VERSION = {CONTRACT_VERSION} as const;\n"
    );

    writeln!(
        output,
        "export const ASTRO_AUDIO_UPDATE_INTERVAL_MS = {} as const;",
        audio::COALESCE_INTERVAL.as_millis()
    )?;
    let config = Config::default();
    for declaration in [
        DeviceId::decl(&config),
        DeviceModel::decl(&config),
        ConnectionState::decl(&config),
        DeviceTransport::decl(&config),
        CapabilityOrigin::decl(&config),
        CapabilityId::decl(&config),
        Availability::decl(&config),
        CapabilityValue::decl(&config),
        Capability::decl(&config),
        DeviceSnapshot::decl(&config),
        SimulationScenario::decl(&config),
        InventorySource::decl(&config),
        InventorySnapshot::decl(&config),
        DiscoveryState::decl(&config),
        Recognition::decl(&config),
        TransportAccess::decl(&config),
        CapabilityEvidence::decl(&config),
        ValueFreshness::decl(&config),
        ServiceStatus::decl(&config),
        AudioRole::decl(&config),
        AudioEndpoint::decl(&config),
        HeadsetState::decl(&config),
        BatteryPower::decl(&config),
        AstroBattery::decl(&config),
        NoiseGate::decl(&config),
        NativePercent::decl(&config),
        NativeNoiseGate::decl(&config),
        FirmwareReading::decl(&config),
        AstroAccess::decl(&config),
        AstroAudioRoute::decl(&config),
        ReleaseChannel::decl(&config),
        SafetyFailure::decl(&config),
        PhysicalSafety::decl(&config),
        AstroSnapshot::decl(&config),
        AstroActivity::decl(&config),
        AstroMeterFrame::decl(&config),
        AstroIntent::decl(&config),
        AstroOperation::decl(&config),
        AstroOutcome::decl(&config),
        AstroResult::decl(&config),
        EqFilterKind::decl(&config),
        EqBand::decl(&config),
        EqBands::decl(&config),
        EqPresetOrigin::decl(&config),
        EqPreset::decl(&config),
        EqPresetDraft::decl(&config),
        EqImportPreview::decl(&config),
        EqPresetKey::decl(&config),
        EqPresetEdit::decl(&config),
        EqPresetNamedAction::decl(&config),
        EqResponseRequest::decl(&config),
        EqResponsePoint::decl(&config),
        EqSlotValues::decl(&config),
        EqSlotBanks::decl(&config),
        EqMemory::decl(&config),
        EqMemorySnapshot::decl(&config),
        EqMemoryIntent::decl(&config),
        EqPhysicalIntent::decl(&config),
        EqRecovery::decl(&config),
        EqRecordFailure::decl(&config),
        save_preflight::SaveBlock::decl(&config),
        SessionServices::decl(&config),
        ErrorCode::decl(&config),
        CommandError::decl(&config),
        Theme::decl(&config),
        ThemePreference::decl(&config),
        ThemeUpdate::decl(&config),
        HomeView::decl(&config),
        HomeViewPreference::decl(&config),
        HomeViewUpdate::decl(&config),
        Language::decl(&config),
        CloseAction::decl(&config),
        WindowControls::decl(&config),
        DeviceOrder::decl(&config),
        KeyboardLayout::decl(&config),
        KeyboardFormat::decl(&config),
        PreviewRate::decl(&config),
        DevicePage::decl(&config),
        GlobalSettings::decl(&config),
        BatteryPreference::decl(&config),
        KeyboardPreference::decl(&config),
        SessionRoute::decl(&config),
        LocalDevicePreference::decl(&config),
        SettingsSnapshot::decl(&config),
        SettingsUpdate::decl(&config),
        PortableException::decl(&config),
        ImportPreview::decl(&config),
        ImportAssociation::decl(&config),
        WindowDecoration::decl(&config),
        DesktopInfo::decl(&config),
        DiagnosticEntry::decl(&config),
        PendingImport::decl(&config),
    ] {
        writeln!(output, "export {declaration}")?;
    }

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/contracts.ts");
    match std::env::args().nth(1).as_deref() {
        Some("--write") => fs::write(path, output)?,
        Some("--check") => {
            if fs::read_to_string(path)?.replace("\r\n", "\n") != output {
                return Err("Contratos desatualizados. Execute npm run contracts:generate.".into());
            }
        }
        _ => return Err("Use --write ou --check.".into()),
    }
    Ok(())
}
