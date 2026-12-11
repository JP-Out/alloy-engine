// Gerado pelo alloy-core. Use npm run contracts:generate.
export const CONTRACT_VERSION = 3 as const;
export const ASTRO_AUDIO_UPDATE_INTERVAL_MS = 50 as const;
export type DeviceId = string;
export type DeviceModel = "astro_a50_gen4_pc_xbox" | "redragon_vata_pro_abnt2" | "unknown";
export type ConnectionState = "connected" | "disconnected" | "unknown";
export type DeviceTransport = "wireless" | "usb";
export type CapabilityOrigin = "hardware" | "system" | "alloy";
export type CapabilityId = "battery" | "lighting_effect" | "game_playback" | "chat_playback" | "microphone";
export type Availability = "available" | "temporarily_unavailable" | "disconnected" | "unknown" | "communication_failure" | "not_supported" | "not_implemented" | "permission_denied" | "inconclusive_identity" | "stale";
export type CapabilityValue = { "kind": "battery_percent", "value": number } | { "kind": "lighting_effect", "value": string };
export type Capability = { id: CapabilityId, origin: CapabilityOrigin, evidence: CapabilityEvidence, freshness: ValueFreshness, availability: Availability, canRead: boolean, canWrite: boolean, value: CapabilityValue | null, };
export type DeviceSnapshot = { id: DeviceId, model: DeviceModel, displayName: string, connection: ConnectionState, headset: ConnectionState | null, recognition: Recognition, access: TransportAccess, persistentIdentity: boolean, transport: DeviceTransport, generation: number, hidGeneration: number | null, revision: number, capabilities: Array<Capability>, };
export type SimulationScenario = "present" | "absent" | "unavailable" | "communication_failure" | "failure";
export type InventorySource = "simulation" | "system";
export type InventorySnapshot = { contractVersion: number, source: InventorySource, scenario: SimulationScenario | null, discovery: DiscoveryState, revision: number, devices: Array<DeviceSnapshot>, };
export type DiscoveryState = "initializing" | "searching" | "available" | "empty" | "degraded" | "failed" | "unavailable";
export type Recognition = "recognized" | "inconclusive" | "unsupported";
export type TransportAccess = "unknown" | "permitted_by_metadata" | "permission_denied" | "missing" | "simulated";
export type CapabilityEvidence = "bench" | "platform" | "simulation";
export type ValueFreshness = "missing" | "current" | "stale";
export type ServiceStatus = "unknown" | "available" | "unavailable" | "permission_denied" | "not_implemented" | "simulated";
export type AudioRole = "game_playback" | "chat_playback" | "microphone";
export type AudioEndpoint = { id: DeviceId, generation: number, role: AudioRole, activeRouteObserved: boolean, routeAvailability: ServiceStatus, };
export type HeadsetState = "on" | "docked" | "off" | "unknown";
export type BatteryPower = "charging" | "discharging" | "docked" | "unknown";
export type AstroBattery = { percent: number, power: BatteryPower, freshness: ValueFreshness, observedAtMs: number, };
export type NoiseGate = "streaming" | "night" | "home" | "tournament";
export type NativePercent = { active: number, saved: number, };
export type NativeNoiseGate = { active: NoiseGate, saved: NoiseGate, };
export type FirmwareReading = { version: string, freshness: ValueFreshness, };
export type AstroAccess = { availability: Availability, canWrite: boolean, };
export type AstroAudioRoute = { role: AudioRole, instance: number, revision: number, channels: Array<number> | null, referencePercent: number | null, muted: boolean | null, access: AstroAccess, muteAccess: AstroAccess, };
export type ReleaseChannel = "stable" | "development";
export type SafetyFailure = "account" | "privileges" | "ownership" | "permissions" | "symbolic_link" | "storage" | "import_conflict" | "unreadable_record" | "runtime_directory";
export type PhysicalSafety = { "state": "not_required" } | { "state": "preparing" } | { "state": "ready" } | { "state": "failed", reason: SafetyFailure, } | { "state": "in_use", owner: ReleaseChannel | null, };
export type AstroSnapshot = { contractVersion: number, source: InventorySource, id: DeviceId, generation: number, hidGeneration: number | null, revision: number, confirmedOperationId: number | null, headset: HeadsetState, usbPort: string | null, baseFirmware: FirmwareReading | null, headsetFirmware: FirmwareReading | null, battery: AstroBattery | null, hidAccess: AstroAccess, sidetone: NativePercent | null, noiseGate: NativeNoiseGate | null, alerts: NativePercent | null, routes: Array<AstroAudioRoute>, balance: number | null, balanceResetExternal: boolean, audioAvailability: Availability, meterAvailable: boolean, sidetoneAccess: AstroAccess, noiseGateAccess: AstroAccess, alertsAccess: AstroAccess, 
/**
 * The release grants the native writes, but the base and current headset
 * firmware read on this instance are not the validated pair (Stable, D7).
 */
firmwareUnvalidated: boolean, physicalSafety: PhysicalSafety, };
export type AstroActivity = { "kind": "hidden" } | { "kind": "home" } | { "kind": "equalizer", id: DeviceId, generation: number, } | { "kind": "device", id: DeviceId, generation: number, controls: boolean, };
export type AstroMeterFrame = { "state": "waiting" } | { "state": "level", dbfs: number, clipped: boolean, } | { "state": "stopped" } | { "state": "unavailable" };
export type AstroIntent = { "kind": "route_gain", role: AudioRole, instance: number, revision: number, percent: number, } | { "kind": "mic_mute", instance: number, revision: number, muted: boolean, } | { "kind": "balance", gameInstance: number, chatInstance: number, position: number, } | { "kind": "sidetone", percent: number, } | { "kind": "noise_gate", preset: NoiseGate, } | { "kind": "alerts", percent: number, };
export type AstroOperation = { contractVersion: number, id: DeviceId, generation: number, hidGeneration: number | null, revision: number, operationId: number, intent: AstroIntent, };
export type AstroOutcome = "confirmed" | "rejected" | "conflict" | "partial" | "unknown";
export type AstroResult = { operationId: number, outcome: AstroOutcome, snapshot: AstroSnapshot | null, };
export type EqFilterKind = "low_shelf" | "peaking" | "high_shelf";
export type EqBand = { index: number, kind: EqFilterKind, gainDb: number, frequencyHz: number, bandwidthRaw: number, };
export type EqBands = [EqBand, EqBand, EqBand, EqBand, EqBand];
export type EqPresetOrigin = "factory" | "custom";
export type EqPreset = { id: string, origin: EqPresetOrigin, name: string, schemaVersion: number, revision: number, bands: EqBands, };
export type EqPresetDraft = { name: string, bands: EqBands, };
export type EqImportPreview = { text: string, draft: EqPresetDraft, };
export type EqPresetKey = { id: string, expectedRevision: number, };
export type EqPresetEdit = { preset: EqPresetKey, bands: EqBands, };
export type EqPresetNamedAction = { preset: EqPresetKey, name: string, };
export type EqResponseRequest = { bands: EqBands, sampleCount: number, };
export type EqResponsePoint = { frequencyHz: number, calculatedGainDb: number, };
export type EqSlotValues = { name: string, bands: EqBands, };
export type EqSlotBanks = { active: EqSlotValues, saved: EqSlotValues, };
export type EqMemory = { activeSlot: number, slots: [EqSlotBanks, EqSlotBanks, EqSlotBanks], };
export type EqMemorySnapshot = { availability: Availability, memory: EqMemory | null, revision: number | null, writable: boolean, savable: boolean, saveBlock: SaveBlock | null, renameableSlots: Array<number>, recovery: EqRecovery | null, recordFailure: EqRecordFailure | null, firmwareUnvalidated: boolean, physicalSafety: PhysicalSafety, };
export type EqMemoryIntent = { "kind": "activate", slot: number, } | { "kind": "apply", slot: number, values: EqSlotValues, } | { "kind": "save", slot: number, } | { "kind": "power_cycle" };
export type EqPhysicalIntent = { "kind": "activate", slot: number, } | { "kind": "apply_bands", slot: number, bands: EqBands, } | { "kind": "rename", slot: number, name: string, } | { "kind": "restore" } | { "kind": "save", slot: number, };
export type EqRecovery = { canRestore: boolean, interrupted: boolean, confirmedWrites: number, pendingWrite: boolean, persistent: boolean, };
export type EqRecordFailure = "backup" | "outcome" | "abort" | "usb_block";
export type SaveBlock = "unstable_read" | "native_pending" | "invalid_target" | "pending_outside_target" | "protected_name" | "nothing_to_save" | "active_slot_changed" | "pending_record";
export type SessionServices = { contractVersion: number, pipewire: ServiceStatus, wireplumber: ServiceStatus, notifications: ServiceStatus, tray: ServiceStatus, appearance: ServiceStatus, autostart: ServiceStatus, graphicalSession: ServiceStatus, audioEndpoints: Array<AudioEndpoint>, };
export type ErrorCode = "invalid_value" | "stale_revision" | "storage_failure" | "incompatible_schema" | "newer_database" | "backup_failure" | "simulation_failure" | "platform_unavailable" | "file_failure";
export type CommandError = { code: ErrorCode, retryable: boolean, };
export type Theme = "system" | "light" | "dark";
export type ThemePreference = { theme: Theme, revision: number, };
export type ThemeUpdate = { theme: Theme, expectedRevision: number, };
export type HomeView = "grid" | "list";
export type HomeViewPreference = { view: HomeView, revision: number, };
export type HomeViewUpdate = { view: HomeView, expectedRevision: number, };
export type Language = "system" | "portuguese" | "english";
export type CloseAction = "quit" | "tray";
export type WindowControls = "automatic" | "always_show" | "hide";
export type DeviceOrder = "name_asc" | "name_desc" | "category" | "last_access" | "custom";
export type KeyboardLayout = "abnt2";
export type KeyboardFormat = "full_size";
export type PreviewRate = "balanced" | "economy" | "high";
export type DevicePage = "controls" | "equalizer" | "lighting" | "settings";
export type GlobalSettings = { theme: Theme, language: Language, autostart: boolean, startMinimized: boolean, closeAction: CloseAction, restoreView: boolean, defaultHomeView: HomeView, animations: boolean, windowControls: WindowControls, detectDevices: boolean, showDisconnected: boolean, showUnsupported: boolean, deviceOrder: DeviceOrder, detectKeyboard: boolean, keyboardLayout: KeyboardLayout, keyboardFormat: KeyboardFormat, animateRgb: boolean, previewRate: PreviewRate, alertBattery: boolean, batteryThreshold: number, alertConnection: boolean, alertCommunication: boolean, };
export type BatteryPreference = { "mode": "global" } | { "mode": "custom", "threshold": number } | { "mode": "disabled" };
export type KeyboardPreference = { "mode": "global" } | { "mode": "custom", layout: KeyboardLayout, format: KeyboardFormat, };
export type SessionRoute = { "kind": "home" } | { "kind": "device", id: DeviceId, view: DevicePage, };
export type LocalDevicePreference = { id: DeviceId, customName: string | null, lastAccess: number | null, battery: BatteryPreference, keyboard: KeyboardPreference, };
export type SettingsSnapshot = { settings: GlobalSettings, revision: number, devices: Array<LocalDevicePreference>, customOrder: Array<DeviceId>, sessionRoute: SessionRoute | null, };
export type SettingsUpdate = { expectedRevision: number, patch: Partial<GlobalSettings>, };
export type PortableException = { reference: string, customName?: string | null, battery?: BatteryPreference, keyboard?: KeyboardPreference, };
export type ImportPreview = { patch: Partial<GlobalSettings>, ignoredFields: Array<string>, exceptions: Array<PortableException>, };
export type ImportAssociation = { reference: string, id: DeviceId, };
export type WindowDecoration = "system" | "compositor" | "fallback";
export type DesktopInfo = { version: string, 
/**
 * Short commit the build came from, or `None` when it is unknown.
 */
commit: string | null, system: string, architecture: string, session: string, decoration: WindowDecoration, trayAvailable: boolean, trayEffective: boolean, };
export type DiagnosticEntry = { occurredAt: number, level: string, component: string, code: string, };
export type PendingImport = { token: number, revision: number, preview: ImportPreview, };
