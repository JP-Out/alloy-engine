use alloy_core::astro::equalizer::memory::*;
use alloy_core::astro::equalizer::*;
use alloy_core::astro::*;
use alloy_core::keyboard::*;
use alloy_core::safety::*;
use alloy_core::settings::*;
use alloy_core::vata::*;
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
        settings_save::SettingsSaveState::decl(&config),
        settings_save::SettingsSave::decl(&config),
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
        EqPreview::decl(&config),
        EqRecordFailure::decl(&config),
        save_preflight::SaveBlock::decl(&config),
        save_preflight::NativeSetting::decl(&config),
        save_preflight::PendingNative::decl(&config),
        save_preflight::SavePending::decl(&config),
        dex::DexLink::decl(&config),
        dex::DpiRange::decl(&config),
        dex::DexLevel::decl(&config),
        dex::DexSettings::decl(&config),
        dex::DexSave::decl(&config),
        dex::DexIdentity::decl(&config),
        dex::DexSnapshot::decl(&config),
        dex::DexIntent::decl(&config),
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
        PreferenceScope::decl(&config),
        Finish::decl(&config),
        DeviceAppearance::decl(&config),
        PictureFraming::decl(&config),
        DevicePicture::decl(&config),
        DevicePictureRefusal::decl(&config),
        DevicePictureEvent::decl(&config),
        LocalDevicePreference::decl(&config),
        SettingsSnapshot::decl(&config),
        SettingsUpdate::decl(&config),
        PortableException::decl(&config),
        ImportPreview::decl(&config),
        ImportAssociation::decl(&config),
        AutostartSupport::decl(&config),
        DesktopInfo::decl(&config),
        update::UpdatePhase::decl(&config),
        update::UpdateStatus::decl(&config),
        window::WindowFrame::decl(&config),
        window::WindowAction::decl(&config),
        DiagnosticEntry::decl(&config),
        DeviceImageOutcome::decl(&config),
        PendingImport::decl(&config),
        FieldKind::decl(&config),
        DirectionSet::decl(&config),
        FieldDomain::decl(&config),
        ReadConfirmation::decl(&config),
        WriteValidation::decl(&config),
        FieldSupport::decl(&config),
        StaticPreview::decl(&config),
        EffectModel::decl(&config),
        ModeFields::decl(&config),
        KeyBlock::decl(&config),
        KeyRect::decl(&config),
        KeyGeometry::decl(&config),
        KeyboardGeometry::decl(&config),
        identity::IdentityVerdict::decl(&config),
        reading::ReadFailure::decl(&config),
        reading::EffectReading::decl(&config),
        reading::LevelReading::decl(&config),
        reading::DirectionChoice::decl(&config),
        reading::DirectionReading::decl(&config),
        reading::ColorReading::decl(&config),
        reading::PaletteReading::decl(&config),
        reading::LitState::decl(&config),
        reading::Field::<()>::decl(&config),
        reading::LightingReading::decl(&config),
        reading::ReadingOrigin::decl(&config),
        reading::LightingSnapshot::decl(&config),
        reading::ReadState::decl(&config),
        writing::Change::decl(&config),
        writing::Refusal::decl(&config),
        writing::Fault::decl(&config),
        control::Intent::decl(&config),
        control::ToggleAccess::decl(&config),
        control::WriteAccess::decl(&config),
        control::WriteResult::decl(&config),
        control::WriteState::decl(&config),
        reading::VataIdentity::decl(&config),
        reading::VataState::decl(&config),
    ] {
        writeln!(output, "export {declaration}")?;
    }

    // Dados estáticos do VATA PRO e da geometria universal, gerados do Rust
    // para que o TypeScript não duplique catálogo, domínios nem coordenadas.
    writeln!(
        output,
        "export const VATA_LEVEL_MAX = {LEVEL_MAX} as const;"
    )?;
    writeln!(
        output,
        "export const VATA_PALETTE_POSITIONS = {PALETTE_POSITIONS} as const;"
    )?;
    write_list(&mut output, "VATA_EFFECTS", "EffectModel", &catalog())?;
    write_list(
        &mut output,
        "KEYBOARD_GEOMETRIES",
        "KeyboardGeometry",
        &keyboard_geometries(),
    )?;
    writeln!(
        output,
        "export const VATA_KEYBOARD_GEOMETRY: KeyboardGeometry = {};",
        serde_json::to_string(&vata_keyboard_geometry())?
    )?;

    writeln!(
        output,
        "/** Cores de demonstração do Customizável, na ordem de VATA_KEYBOARD_GEOMETRY. */"
    )?;
    writeln!(
        output,
        "export const VATA_SAMPLE_KEYS = \"{}\" as const;",
        keys::sample().text()
    )?;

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

fn write_list<T: serde::Serialize>(
    output: &mut String,
    name: &str,
    kind: &str,
    items: &[T],
) -> Result<(), Box<dyn std::error::Error>> {
    writeln!(output, "export const {name}: ReadonlyArray<{kind}> = [")?;
    for item in items {
        writeln!(output, "  {},", serde_json::to_string(item)?)?;
    }
    writeln!(output, "];")?;
    Ok(())
}
