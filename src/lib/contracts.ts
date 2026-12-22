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
export type DeviceSnapshot = { id: DeviceId, model: DeviceModel, displayName: string, connection: ConnectionState, headset: ConnectionState | null, batteryPower: BatteryPower | null, recognition: Recognition, access: TransportAccess, persistentIdentity: boolean, transport: DeviceTransport, generation: number, hidGeneration: number | null, revision: number, capabilities: Array<Capability>, };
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
export type AstroSnapshot = { contractVersion: number, source: InventorySource, id: DeviceId, generation: number, hidGeneration: number | null, revision: number, confirmedOperationId: number | null, headset: HeadsetState, usbPort: string | null, 
/**
 * ID USB (`vvvv:pppp`) com que o catálogo reconheceu a unidade conectada;
 * `None` sem sessão física, como a porta (REF-044).
 */
usbId: string | null, baseFirmware: FirmwareReading | null, headsetFirmware: FirmwareReading | null, battery: AstroBattery | null, hidAccess: AstroAccess, sidetone: NativePercent | null, noiseGate: NativeNoiseGate | null, alerts: NativePercent | null, routes: Array<AstroAudioRoute>, balance: number | null, balanceResetExternal: boolean, audioAvailability: Availability, meterAvailable: boolean, 
/**
 * REF-047: the headset output that is the system default output, when
 * observed; `None` when it is another output or unknown.
 */
defaultPlayback: AudioRole | null, sidetoneAccess: AstroAccess, noiseGateAccess: AstroAccess, alertsAccess: AstroAccess, 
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
export type EqMemorySnapshot = { availability: Availability, memory: EqMemory | null, revision: number | null, writable: boolean, savable: boolean, saveBlock: SaveBlock | null, savePending: SavePending | null, recovery: EqRecovery | null, recordFailure: EqRecordFailure | null, firmwareUnvalidated: boolean, physicalSafety: PhysicalSafety, };
export type EqMemoryIntent = { "kind": "activate", slot: number, } | { "kind": "apply", slot: number, values: EqSlotValues, } | { "kind": "save", slot: number, accepted: SavePending, } | { "kind": "power_cycle" };
export type EqPhysicalIntent = { "kind": "activate", slot: number, } | { "kind": "apply_bands", slot: number, bands: EqBands, } | { "kind": "restore" } | { "kind": "save", slot: number, accepted: SavePending, };
export type EqRecovery = { canRestore: boolean, interrupted: boolean, confirmedWrites: number, pendingWrite: boolean, persistent: boolean, };
export type EqRecordFailure = "backup" | "outcome" | "abort" | "usb_block";
export type SaveBlock = "unstable_read" | "native_unread" | "invalid_target" | "confirmation_required" | "protected_name" | "nothing_to_save" | "pending_record" | "not_persisted";
export type NativeSetting = "sidetone" | "alerts" | "noise_gate" | "mic_eq" | "default_balance" | "mic_level" | "chat_level" | "game_level" | "aux_level" | "mic_gain";
export type PendingNative = { setting: NativeSetting, active: number, saved: number, };
export type SavePending = { native: Array<PendingNative>, 
/**
 * Other slots whose active bank differs from the saved one. The global
 * save persisted one of them on the bench of 2026-12-22.
 */
slots: Array<number>, };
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
export type PreferenceScope = "unit" | "model";
export type LocalDevicePreference = { id: DeviceId, 
/**
 * Onde a preferência está guardada: na unidade ou no modelo.
 */
scope: PreferenceScope, customName: string | null, lastAccess: number | null, battery: BatteryPreference, keyboard: KeyboardPreference, };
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
export type DeviceImageOutcome = "load_failed" | "decode_failed" | "frame_incomplete" | "timed_out" | "recovered" | "unavailable";
export type PendingImport = { token: number, revision: number, preview: ImportPreview, };
export type FieldKind = "brightness" | "speed" | "direction" | "color" | "palette";
export type Compatibility = "compatible" | "conditional";
export type DirectionSet = "up_down" | "spread_gather" | "left_right";
export type FieldDomain = { "kind": "stepped", min: number, max: number, step: number, } | { "kind": "direction", set: DirectionSet, first: number, second: number, } | { "kind": "rgb" } | { "kind": "palette", positions: number, };
export type ReadConfirmation = "confirmed" | "unconfirmed";
export type WriteValidation = "validated" | "partial" | "not_validated";
export type FieldSupport = { kind: FieldKind, compatibility: Compatibility, domain: FieldDomain, 
/**
 * Níveis que o controle oferece neste efeito, em ordem crescente
 * ([`control::offered_levels`]). São a escala do controle deslizante:
 * 0% é o primeiro e 100% o último. Vazio: sem níveis liberados.
 */
levels: Array<number>, read: ReadConfirmation, write: WriteValidation, };
export type StaticPreview = "spectrum" | "solid" | "palette" | "unavailable";
export type EffectModel = { id: number, 
/**
 * Nome padronizado da interface, em português do Brasil.
 */
name: string, preview: StaticPreview, 
/**
 * Escrita da seleção do efeito, separada da escrita de cada parâmetro.
 */
selection: WriteValidation, 
/**
 * Campos apresentados. Um campo incompatível não aparece.
 */
fields: Array<FieldSupport>, 
/**
 * O modo tem editor por tecla no configurador (Customizável). O Alloy o
 * identifica, mas o editor continua indisponível.
 */
perKeyEditor: boolean, 
/**
 * Brilho zero apaga a iluminação deste efeito ([`zero_turns_off`]).
 */
zeroTurnsOff: boolean, };
export type ModeFields = { "kind": "known", effect: EffectModel, } | { "kind": "unknown", id: number, };
export type KeyBlock = "main" | "navigation" | "numpad";
export type KeyRect = { x: number, y: number, w: number, h: number, };
export type KeyGeometry = { 
/**
 * Identificador semântico estável (`key.escape`). Não é índice de LED.
 */
id: string, 
/**
 * Nome acessível em português do Brasil.
 */
name: string, legend: string, legendSecondary: string | null, block: KeyBlock, rects: Array<KeyRect>, };
export type KeyboardGeometry = { id: string, revision: number, layout: KeyboardLayout, format: KeyboardFormat, 
/**
 * Largura e altura da união das teclas.
 */
width: number, height: number, paddingX: number, paddingY: number, keys: Array<KeyGeometry>, };
export type VataIdentityVerdict = "compatible" | "inconclusive" | "incompatible_revision" | "incompatible_interface" | "incompatible_descriptor" | "disconnected" | "access_unavailable" | "ambiguous";
export type VataReadFailure = "timeout" | "disconnected" | "permission_denied" | "invalid_response" | "device_status" | "unknown_slot" | "stale" | "busy" | "io";
export type VataEffectReading = { "kind": "known", id: number, } | { "kind": "unknown", id: number, };
export type VataLevelReading = { "kind": "level", value: number, } | { "kind": "out_of_domain", raw: number, };
export type VataDirectionChoice = "first" | "second";
export type VataDirectionReading = { raw: number, 
/**
 * `None` quando o bruto não corresponde a nenhum segmento.
 */
choice: VataDirectionChoice | null, physicalConfirmed: boolean, };
export type VataColorReading = { r: number, g: number, b: number, 
/**
 * Flag de cor variável em `+4`, preservada como lida.
 */
flag: number, };
export type VataLitState = "on" | "off" | "unknown";
export type VataField<T> = { value: T, read: ReadConfirmation, };
export type VataLightingReading = { activeSlot: number, effect: VataEffectReading, brightness: VataField<VataLevelReading>, speed: VataField<VataLevelReading> | null, direction: VataField<VataDirectionReading> | null, 
/**
 * Presente só quando o efeito oferece cor e a leitura foi confirmada.
 */
color: VataField<VataColorReading> | null, lit: VataLitState, 
/**
 * Bytes brutos (hex): bloco `03` e os três registros, para diagnóstico.
 */
rawInfo: string, rawRecords: Array<string>, };
export type VataReadingOrigin = "device" | "bench_fixture";
export type VataLightingSnapshot = { hidGeneration: number, revision: number, origin: VataReadingOrigin, reading: VataLightingReading, };
export type VataReadState = { "kind": "disabled" } | { "kind": "blocked" } | { "kind": "safety_unavailable" } | { "kind": "idle" } | { "kind": "in_use", channel: ReleaseChannel | null, } | { "kind": "reading" } | { "kind": "confirmed", snapshot: VataLightingSnapshot, } | { "kind": "failed", reason: VataReadFailure, } | { "kind": "refused", reason: VataWriteRefusal, } | { "kind": "quarantined" };
export type VataChange = { "kind": "effect", id: number, } | { "kind": "brightness", value: number, } | { "kind": "speed", value: number, } | { "kind": "color", r: number, g: number, b: number, };
export type VataWriteRefusal = "unreadable" | "stale" | "slot" | "unknown_effect" | "not_permitted" | "out_of_domain" | "no_change" | "color_flag" | "identity" | "unavailable" | "ambiguous" | "busy" | "rate_limited" | "no_session" | "environment" | "usage" | "no_restore" | "lighting_off" | "safety_unavailable" | "in_use" | "quarantined" | "record" | "helper_unavailable" | "pending";
export type VataWriteFault = "transport" | "response" | "device_status" | "readback" | "mismatch" | "interrupted";
export type VataIntent = { "kind": "effect", id: number, } | { "kind": "brightness", value: number, } | { "kind": "speed", value: number, } | { "kind": "color", r: number, g: number, b: number, } | { "kind": "lighting", on: boolean, };
export type VataToggleAccess = { 
/**
 * Brilho lido acima de zero.
 */
lit: boolean, 
/**
 * Nível para religar, quando há referência válida.
 */
restore: number | null, };
export type VataWriteAccess = { 
/**
 * Efeitos com seleção validada (inclui o atual, que não gera escrita).
 */
effects: Array<number>, 
/**
 * Níveis de brilho liberados no modo atual. Vazio: indisponível.
 */
brightness: Array<number>, 
/**
 * Níveis de velocidade exibidos, crescentes com a rapidez. Vazio:
 * indisponível.
 */
speed: Array<number>, 
/**
 * Cor global das teclas no Sólido.
 */
color: boolean, toggle: VataToggleAccess | null, 
/**
 * Apagada e religável: só o interruptor está liberado; os demais campos
 * ficam visíveis e desabilitados, com o brilho exibindo a referência.
 */
locked: boolean, };
export type VataWriteResult = { "kind": "confirmed", intent: VataIntent, } | { "kind": "refused", intent: VataIntent, reason: VataWriteRefusal, } | { "kind": "unconfirmed", intent: VataIntent, fault: VataWriteFault, };
export type VataWriteState = { 
/**
 * Este processo tem a capacidade de escrita.
 */
enabled: boolean, 
/**
 * Liberado sobre o snapshot atual; `None` sem snapshot confirmado,
 * com operação pendente ou com a conexão bloqueada.
 */
access: VataWriteAccess | null, pending: VataIntent | null, last: VataWriteResult | null, };
export type VataIdentity = { verdict: VataIdentityVerdict, 
/**
 * `0c45:5004`.
 */
usbId: string, 
/**
 * `1.05`, de `bcdDevice`, quando lido.
 */
revision: string | null, 
/**
 * Interface do nó de controle, quando encontrada.
 */
interface: number | null, 
/**
 * `ff1c:0092`, quando presente no descritor observado.
 */
collection: string | null, 
/**
 * O SHA-256 do descritor da interface 01 confere com o documentado.
 */
fingerprintMatches: boolean, 
/**
 * Caminho físico (`ID_PATH` do udev), só quando inequívoco.
 */
port: string | null, };
export type VataState = { id: DeviceId, generation: number, revision: number, identity: VataIdentity, read: VataReadState, write: VataWriteState, };
export const VATA_LEVEL_MAX = 25 as const;
export const VATA_PALETTE_POSITIONS = 4 as const;
export const VATA_EFFECTS: ReadonlyArray<EffectModel> = [
  {"id":1,"name":"Corredor","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"confirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":2,"name":"A Nuvem","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"direction","compatibility":"compatible","domain":{"kind":"direction","set":"left_right","first":255,"second":0},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":3,"name":"Lâmina Veloz","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"direction","compatibility":"compatible","domain":{"kind":"direction","set":"left_right","first":255,"second":0},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"conditional","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":4,"name":"Spectrum","preview":"spectrum","selection":"validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[1,2,3,4,5],"read":"confirmed","write":"validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[0,1,2,3,4,5],"read":"confirmed","write":"validated"}],"perKeyEditor":false,"zeroTurnsOff":true},
  {"id":5,"name":"Respiração","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"confirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":6,"name":"Sólido","preview":"solid","selection":"validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[1,2,3,4,5],"read":"confirmed","write":"validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"confirmed","write":"validated"}],"perKeyEditor":false,"zeroTurnsOff":true},
  {"id":7,"name":"Reativo","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":8,"name":"Ondular","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"confirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":9,"name":"Reativo (horizontal)","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":10,"name":"Florescer Gélido","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":11,"name":"Rainbow","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":12,"name":"Corrida das Sombras","preview":"unavailable","selection":"validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"direction","compatibility":"compatible","domain":{"kind":"direction","set":"up_down","first":255,"second":0},"levels":[],"read":"confirmed","write":"partial"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":13,"name":"Tornado","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"confirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":14,"name":"Recarregar","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":15,"name":"A Matrix","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"speed","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":16,"name":"Passagem Dupla","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[4,5],"read":"confirmed","write":"partial"},{"kind":"color","compatibility":"compatible","domain":{"kind":"rgb"},"levels":[],"read":"confirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":17,"name":"Surmount","preview":"palette","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"palette","compatibility":"compatible","domain":{"kind":"palette","positions":4},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":18,"name":"Vulto do Espectro","preview":"unavailable","selection":"not_validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"unconfirmed","write":"not_validated"},{"kind":"direction","compatibility":"compatible","domain":{"kind":"direction","set":"spread_gather","first":255,"second":0},"levels":[],"read":"unconfirmed","write":"not_validated"}],"perKeyEditor":false,"zeroTurnsOff":false},
  {"id":20,"name":"Customizável","preview":"unavailable","selection":"validated","fields":[{"kind":"brightness","compatibility":"compatible","domain":{"kind":"stepped","min":0,"max":25,"step":1},"levels":[],"read":"confirmed","write":"not_validated"}],"perKeyEditor":true,"zeroTurnsOff":false},
];
export const ABNT2_FULL_SIZE: KeyboardGeometry = {"id":"abnt2-full-size","revision":1,"layout":"abnt2","format":"full_size","width":824,"height":220,"paddingX":20,"paddingY":19,"keys":[{"id":"key.escape","name":"Esc","legend":"Esc","legendSecondary":null,"block":"main","rects":[{"x":0,"y":0,"w":32,"h":32}]},{"id":"key.f1","name":"F1","legend":"F1","legendSecondary":null,"block":"main","rects":[{"x":72,"y":0,"w":32,"h":32}]},{"id":"key.f2","name":"F2","legend":"F2","legendSecondary":null,"block":"main","rects":[{"x":108,"y":0,"w":32,"h":32}]},{"id":"key.f3","name":"F3","legend":"F3","legendSecondary":null,"block":"main","rects":[{"x":144,"y":0,"w":32,"h":32}]},{"id":"key.f4","name":"F4","legend":"F4","legendSecondary":null,"block":"main","rects":[{"x":180,"y":0,"w":32,"h":32}]},{"id":"key.f5","name":"F5","legend":"F5","legendSecondary":null,"block":"main","rects":[{"x":234,"y":0,"w":32,"h":32}]},{"id":"key.f6","name":"F6","legend":"F6","legendSecondary":null,"block":"main","rects":[{"x":270,"y":0,"w":32,"h":32}]},{"id":"key.f7","name":"F7","legend":"F7","legendSecondary":null,"block":"main","rects":[{"x":306,"y":0,"w":32,"h":32}]},{"id":"key.f8","name":"F8","legend":"F8","legendSecondary":null,"block":"main","rects":[{"x":342,"y":0,"w":32,"h":32}]},{"id":"key.f9","name":"F9","legend":"F9","legendSecondary":null,"block":"main","rects":[{"x":396,"y":0,"w":32,"h":32}]},{"id":"key.f10","name":"F10","legend":"F10","legendSecondary":null,"block":"main","rects":[{"x":432,"y":0,"w":32,"h":32}]},{"id":"key.f11","name":"F11","legend":"F11","legendSecondary":null,"block":"main","rects":[{"x":468,"y":0,"w":32,"h":32}]},{"id":"key.f12","name":"F12","legend":"F12","legendSecondary":null,"block":"main","rects":[{"x":504,"y":0,"w":32,"h":32}]},{"id":"key.print_screen","name":"Print Screen","legend":"Prt","legendSecondary":"Sc","block":"navigation","rects":[{"x":558,"y":0,"w":32,"h":32}]},{"id":"key.scroll_lock","name":"Scroll Lock","legend":"Scr","legendSecondary":"Lk","block":"navigation","rects":[{"x":594,"y":0,"w":32,"h":32}]},{"id":"key.pause","name":"Pause","legend":"Pause","legendSecondary":null,"block":"navigation","rects":[{"x":630,"y":0,"w":32,"h":32}]},{"id":"key.quote","name":"Aspas","legend":"'","legendSecondary":"\"","block":"main","rects":[{"x":0,"y":44,"w":32,"h":32}]},{"id":"key.numero_1","name":"1","legend":"1","legendSecondary":"!","block":"main","rects":[{"x":36,"y":44,"w":32,"h":32}]},{"id":"key.numero_2","name":"2","legend":"2","legendSecondary":"@","block":"main","rects":[{"x":72,"y":44,"w":32,"h":32}]},{"id":"key.numero_3","name":"3","legend":"3","legendSecondary":"#","block":"main","rects":[{"x":108,"y":44,"w":32,"h":32}]},{"id":"key.numero_4","name":"4","legend":"4","legendSecondary":"$","block":"main","rects":[{"x":144,"y":44,"w":32,"h":32}]},{"id":"key.numero_5","name":"5","legend":"5","legendSecondary":"%","block":"main","rects":[{"x":180,"y":44,"w":32,"h":32}]},{"id":"key.numero_6","name":"6","legend":"6","legendSecondary":"¨","block":"main","rects":[{"x":216,"y":44,"w":32,"h":32}]},{"id":"key.numero_7","name":"7","legend":"7","legendSecondary":"&","block":"main","rects":[{"x":252,"y":44,"w":32,"h":32}]},{"id":"key.numero_8","name":"8","legend":"8","legendSecondary":"*","block":"main","rects":[{"x":288,"y":44,"w":32,"h":32}]},{"id":"key.numero_9","name":"9","legend":"9","legendSecondary":"(","block":"main","rects":[{"x":324,"y":44,"w":32,"h":32}]},{"id":"key.numero_0","name":"0","legend":"0","legendSecondary":")","block":"main","rects":[{"x":360,"y":44,"w":32,"h":32}]},{"id":"key.menos","name":"Hífen","legend":"-","legendSecondary":"_","block":"main","rects":[{"x":396,"y":44,"w":32,"h":32}]},{"id":"key.igual","name":"Igual","legend":"=","legendSecondary":"+","block":"main","rects":[{"x":432,"y":44,"w":32,"h":32}]},{"id":"key.backspace","name":"Backspace","legend":"⌫","legendSecondary":null,"block":"main","rects":[{"x":468,"y":44,"w":68,"h":32}]},{"id":"key.insert","name":"Insert","legend":"Ins","legendSecondary":null,"block":"navigation","rects":[{"x":558,"y":44,"w":32,"h":32}]},{"id":"key.home","name":"Home","legend":"Home","legendSecondary":null,"block":"navigation","rects":[{"x":594,"y":44,"w":32,"h":32}]},{"id":"key.page_up","name":"Page Up","legend":"Pg","legendSecondary":"Up","block":"navigation","rects":[{"x":630,"y":44,"w":32,"h":32}]},{"id":"key.num_lock","name":"Num Lock","legend":"Num","legendSecondary":"Lk","block":"numpad","rects":[{"x":684,"y":44,"w":32,"h":32}]},{"id":"key.num_divide","name":"Dividir (numérico)","legend":"/","legendSecondary":null,"block":"numpad","rects":[{"x":720,"y":44,"w":32,"h":32}]},{"id":"key.num_multiply","name":"Multiplicar (numérico)","legend":"*","legendSecondary":null,"block":"numpad","rects":[{"x":756,"y":44,"w":32,"h":32}]},{"id":"key.num_minus","name":"Subtrair (numérico)","legend":"-","legendSecondary":null,"block":"numpad","rects":[{"x":792,"y":44,"w":32,"h":32}]},{"id":"key.tab","name":"Tab","legend":"Tab","legendSecondary":null,"block":"main","rects":[{"x":0,"y":80,"w":50,"h":32}]},{"id":"key.letra_q","name":"Q","legend":"Q","legendSecondary":null,"block":"main","rects":[{"x":54,"y":80,"w":32,"h":32}]},{"id":"key.letra_w","name":"W","legend":"W","legendSecondary":null,"block":"main","rects":[{"x":90,"y":80,"w":32,"h":32}]},{"id":"key.letra_e","name":"E","legend":"E","legendSecondary":null,"block":"main","rects":[{"x":126,"y":80,"w":32,"h":32}]},{"id":"key.letra_r","name":"R","legend":"R","legendSecondary":null,"block":"main","rects":[{"x":162,"y":80,"w":32,"h":32}]},{"id":"key.letra_t","name":"T","legend":"T","legendSecondary":null,"block":"main","rects":[{"x":198,"y":80,"w":32,"h":32}]},{"id":"key.letra_y","name":"Y","legend":"Y","legendSecondary":null,"block":"main","rects":[{"x":234,"y":80,"w":32,"h":32}]},{"id":"key.letra_u","name":"U","legend":"U","legendSecondary":null,"block":"main","rects":[{"x":270,"y":80,"w":32,"h":32}]},{"id":"key.letra_i","name":"I","legend":"I","legendSecondary":null,"block":"main","rects":[{"x":306,"y":80,"w":32,"h":32}]},{"id":"key.letra_o","name":"O","legend":"O","legendSecondary":null,"block":"main","rects":[{"x":342,"y":80,"w":32,"h":32}]},{"id":"key.letra_p","name":"P","legend":"P","legendSecondary":null,"block":"main","rects":[{"x":378,"y":80,"w":32,"h":32}]},{"id":"key.acute","name":"Acento agudo","legend":"´","legendSecondary":"`","block":"main","rects":[{"x":414,"y":80,"w":32,"h":32}]},{"id":"key.bracket_open","name":"Abre colchete","legend":"[","legendSecondary":"{","block":"main","rects":[{"x":450,"y":80,"w":32,"h":32}]},{"id":"key.enter","name":"Enter","legend":"Enter","legendSecondary":null,"block":"main","rects":[{"x":486,"y":80,"w":50,"h":32},{"x":495,"y":112,"w":41,"h":4},{"x":495,"y":116,"w":41,"h":32}]},{"id":"key.delete","name":"Delete","legend":"Del","legendSecondary":null,"block":"navigation","rects":[{"x":558,"y":80,"w":32,"h":32}]},{"id":"key.end","name":"End","legend":"End","legendSecondary":null,"block":"navigation","rects":[{"x":594,"y":80,"w":32,"h":32}]},{"id":"key.page_down","name":"Page Down","legend":"Pg","legendSecondary":"Dn","block":"navigation","rects":[{"x":630,"y":80,"w":32,"h":32}]},{"id":"key.num_7","name":"7 (numérico)","legend":"7","legendSecondary":null,"block":"numpad","rects":[{"x":684,"y":80,"w":32,"h":32}]},{"id":"key.num_8","name":"8 (numérico)","legend":"8","legendSecondary":null,"block":"numpad","rects":[{"x":720,"y":80,"w":32,"h":32}]},{"id":"key.num_9","name":"9 (numérico)","legend":"9","legendSecondary":null,"block":"numpad","rects":[{"x":756,"y":80,"w":32,"h":32}]},{"id":"key.num_plus","name":"Somar (numérico)","legend":"+","legendSecondary":null,"block":"numpad","rects":[{"x":792,"y":80,"w":32,"h":68}]},{"id":"key.caps_lock","name":"Caps Lock","legend":"Caps","legendSecondary":"Lock","block":"main","rects":[{"x":0,"y":116,"w":59,"h":32}]},{"id":"key.letra_a","name":"A","legend":"A","legendSecondary":null,"block":"main","rects":[{"x":63,"y":116,"w":32,"h":32}]},{"id":"key.letra_s","name":"S","legend":"S","legendSecondary":null,"block":"main","rects":[{"x":99,"y":116,"w":32,"h":32}]},{"id":"key.letra_d","name":"D","legend":"D","legendSecondary":null,"block":"main","rects":[{"x":135,"y":116,"w":32,"h":32}]},{"id":"key.letra_f","name":"F","legend":"F","legendSecondary":null,"block":"main","rects":[{"x":171,"y":116,"w":32,"h":32}]},{"id":"key.letra_g","name":"G","legend":"G","legendSecondary":null,"block":"main","rects":[{"x":207,"y":116,"w":32,"h":32}]},{"id":"key.letra_h","name":"H","legend":"H","legendSecondary":null,"block":"main","rects":[{"x":243,"y":116,"w":32,"h":32}]},{"id":"key.letra_j","name":"J","legend":"J","legendSecondary":null,"block":"main","rects":[{"x":279,"y":116,"w":32,"h":32}]},{"id":"key.letra_k","name":"K","legend":"K","legendSecondary":null,"block":"main","rects":[{"x":315,"y":116,"w":32,"h":32}]},{"id":"key.letra_l","name":"L","legend":"L","legendSecondary":null,"block":"main","rects":[{"x":351,"y":116,"w":32,"h":32}]},{"id":"key.c_cedilla","name":"Ç","legend":"Ç","legendSecondary":null,"block":"main","rects":[{"x":387,"y":116,"w":32,"h":32}]},{"id":"key.tilde","name":"Til","legend":"~","legendSecondary":"^","block":"main","rects":[{"x":423,"y":116,"w":32,"h":32}]},{"id":"key.bracket_close","name":"Fecha colchete","legend":"]","legendSecondary":"}","block":"main","rects":[{"x":459,"y":116,"w":32,"h":32}]},{"id":"key.num_4","name":"4 (numérico)","legend":"4","legendSecondary":null,"block":"numpad","rects":[{"x":684,"y":116,"w":32,"h":32}]},{"id":"key.num_5","name":"5 (numérico)","legend":"5","legendSecondary":null,"block":"numpad","rects":[{"x":720,"y":116,"w":32,"h":32}]},{"id":"key.num_6","name":"6 (numérico)","legend":"6","legendSecondary":null,"block":"numpad","rects":[{"x":756,"y":116,"w":32,"h":32}]},{"id":"key.shift_left","name":"Shift esquerdo","legend":"Shift","legendSecondary":null,"block":"main","rects":[{"x":0,"y":152,"w":41,"h":32}]},{"id":"key.backslash","name":"Barra invertida","legend":"\\","legendSecondary":"|","block":"main","rects":[{"x":45,"y":152,"w":32,"h":32}]},{"id":"key.letra_z","name":"Z","legend":"Z","legendSecondary":null,"block":"main","rects":[{"x":81,"y":152,"w":32,"h":32}]},{"id":"key.letra_x","name":"X","legend":"X","legendSecondary":null,"block":"main","rects":[{"x":117,"y":152,"w":32,"h":32}]},{"id":"key.letra_c","name":"C","legend":"C","legendSecondary":null,"block":"main","rects":[{"x":153,"y":152,"w":32,"h":32}]},{"id":"key.letra_v","name":"V","legend":"V","legendSecondary":null,"block":"main","rects":[{"x":189,"y":152,"w":32,"h":32}]},{"id":"key.letra_b","name":"B","legend":"B","legendSecondary":null,"block":"main","rects":[{"x":225,"y":152,"w":32,"h":32}]},{"id":"key.letra_n","name":"N","legend":"N","legendSecondary":null,"block":"main","rects":[{"x":261,"y":152,"w":32,"h":32}]},{"id":"key.letra_m","name":"M","legend":"M","legendSecondary":null,"block":"main","rects":[{"x":297,"y":152,"w":32,"h":32}]},{"id":"key.comma","name":"Vírgula","legend":",","legendSecondary":"<","block":"main","rects":[{"x":333,"y":152,"w":32,"h":32}]},{"id":"key.period","name":"Ponto","legend":".","legendSecondary":">","block":"main","rects":[{"x":369,"y":152,"w":32,"h":32}]},{"id":"key.semicolon","name":"Ponto e vírgula","legend":";","legendSecondary":":","block":"main","rects":[{"x":405,"y":152,"w":32,"h":32}]},{"id":"key.slash_abnt2","name":"Barra e interrogação","legend":"/","legendSecondary":"?","block":"main","rects":[{"x":441,"y":152,"w":32,"h":32}]},{"id":"key.shift_right","name":"Shift direito","legend":"Shift","legendSecondary":null,"block":"main","rects":[{"x":477,"y":152,"w":59,"h":32}]},{"id":"key.arrow_up","name":"Seta para cima","legend":"↑","legendSecondary":null,"block":"navigation","rects":[{"x":594,"y":152,"w":32,"h":32}]},{"id":"key.num_1","name":"1 (numérico)","legend":"1","legendSecondary":null,"block":"numpad","rects":[{"x":684,"y":152,"w":32,"h":32}]},{"id":"key.num_2","name":"2 (numérico)","legend":"2","legendSecondary":null,"block":"numpad","rects":[{"x":720,"y":152,"w":32,"h":32}]},{"id":"key.num_3","name":"3 (numérico)","legend":"3","legendSecondary":null,"block":"numpad","rects":[{"x":756,"y":152,"w":32,"h":32}]},{"id":"key.num_enter","name":"Enter (numérico)","legend":"Enter","legendSecondary":null,"block":"numpad","rects":[{"x":792,"y":152,"w":32,"h":68}]},{"id":"key.control_left","name":"Ctrl esquerdo","legend":"Ctrl","legendSecondary":null,"block":"main","rects":[{"x":0,"y":188,"w":41,"h":32}]},{"id":"key.super_left","name":"Super esquerdo","legend":"Super","legendSecondary":null,"block":"main","rects":[{"x":45,"y":188,"w":41,"h":32}]},{"id":"key.alt_left","name":"Alt esquerdo","legend":"Alt","legendSecondary":null,"block":"main","rects":[{"x":90,"y":188,"w":41,"h":32}]},{"id":"key.space","name":"Barra de espaço","legend":"","legendSecondary":null,"block":"main","rects":[{"x":135,"y":188,"w":221,"h":32}]},{"id":"key.alt_gr","name":"AltGr","legend":"AltGr","legendSecondary":null,"block":"main","rects":[{"x":360,"y":188,"w":41,"h":32}]},{"id":"key.super_right","name":"Super direito","legend":"Super","legendSecondary":null,"block":"main","rects":[{"x":405,"y":188,"w":41,"h":32}]},{"id":"key.menu","name":"Menu","legend":"Menu","legendSecondary":null,"block":"main","rects":[{"x":450,"y":188,"w":41,"h":32}]},{"id":"key.control_right","name":"Ctrl direito","legend":"Ctrl","legendSecondary":null,"block":"main","rects":[{"x":495,"y":188,"w":41,"h":32}]},{"id":"key.arrow_left","name":"Seta para a esquerda","legend":"←","legendSecondary":null,"block":"navigation","rects":[{"x":558,"y":188,"w":32,"h":32}]},{"id":"key.arrow_down","name":"Seta para baixo","legend":"↓","legendSecondary":null,"block":"navigation","rects":[{"x":594,"y":188,"w":32,"h":32}]},{"id":"key.arrow_right","name":"Seta para a direita","legend":"→","legendSecondary":null,"block":"navigation","rects":[{"x":630,"y":188,"w":32,"h":32}]},{"id":"key.num_0","name":"0 (numérico)","legend":"0","legendSecondary":null,"block":"numpad","rects":[{"x":684,"y":188,"w":32,"h":32}]},{"id":"key.num_period","name":"Ponto (numérico)","legend":".","legendSecondary":null,"block":"numpad","rects":[{"x":720,"y":188,"w":32,"h":32}]},{"id":"key.num_comma","name":"Vírgula (numérico)","legend":",","legendSecondary":null,"block":"numpad","rects":[{"x":756,"y":188,"w":32,"h":32}]}]};
