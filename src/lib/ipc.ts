import { Channel, invoke } from "@tauri-apps/api/core";
import {
  CONTRACT_VERSION,
  type DesktopInfo,
  type BatteryPreference,
  type DeviceAppearance,
  type DeviceId,
  type DeviceImageOutcome,
  type DeviceModel,
  type DevicePicture,
  type DevicePictureEvent,
  type DiagnosticEntry,
  type ImportAssociation,
  type KeyboardPreference,
  type LocalDevicePreference,
  type PendingImport,
  type SessionRoute,
  type SettingsSnapshot,
  type SettingsUpdate,
  type HomeViewPreference,
  type HomeViewUpdate,
  type InventorySnapshot,
  type DeviceSnapshot,
  type SessionServices,
  type UpdateStatus,
  type WindowAction,
  type WindowFrame,
} from "./contracts";

function verifyInventory(snapshot: InventorySnapshot) {
  if (snapshot.contractVersion !== CONTRACT_VERSION) {
    throw new Error("Inventário incompatível.");
  }
  return snapshot;
}

export const loadInventory = () =>
  invoke<InventorySnapshot>("list_inventory").then(verifyInventory);

export const refreshInventory = () =>
  invoke<InventorySnapshot>("refresh_inventory").then(verifyInventory);

export function watchInventory(
  onChange: (snapshot: InventorySnapshot) => void,
  onError: (reason: unknown) => void,
) {
  let changes: Channel<InventorySnapshot> | undefined;
  const ready = (async () => {
    changes = new Channel<InventorySnapshot>((snapshot) => {
      try {
        onChange(verifyInventory(snapshot));
      } catch (reason) {
        onError(reason);
      }
    });
    return verifyInventory(
      await invoke<InventorySnapshot>("watch_inventory", { changes }),
    );
  })();
  return {
    ready,
    close() {
      if (!changes) return;
      changes.onmessage = () => {};
      const { id } = changes;
      void ready
        .catch(() => {})
        .then(() => invoke("unwatch_inventory", { id }))
        .catch(() => {});
    },
  };
}

/**
 * Avisa quando a janela sai de vista ou volta sem a página perceber, como em
 * outra área de trabalho. Começa em "à vista".
 */
export function watchWindowShown(onChange: (shown: boolean) => void) {
  const changes = new Channel<boolean>(onChange);
  void invoke("watch_window_shown", { changes }).catch(() => undefined);
  return {
    close() {
      changes.onmessage = () => {};
      void invoke("unwatch_window_shown", { id: changes.id }).catch(
        () => undefined,
      );
    },
  };
}

/**
 * Avisa se os botões da janela são do Alloy e se ela está maximizada. Fica em
 * silêncio onde o sistema ou o compositor cuida da janela.
 */
export function watchWindowFrame(onChange: (frame: WindowFrame) => void) {
  const changes = new Channel<WindowFrame>(onChange);
  void invoke("watch_window_frame", { changes }).catch(() => undefined);
  return {
    close() {
      changes.onmessage = () => {};
      void invoke("unwatch_window_frame", { id: changes.id }).catch(
        () => undefined,
      );
    },
  };
}

/** Estado da atualização, agora e a cada mudança (REF-089). */
export function watchUpdates(onChange: (status: UpdateStatus) => void) {
  const changes = new Channel<UpdateStatus>(onChange);
  void invoke("watch_updates", { changes }).catch(() => undefined);
  return {
    close() {
      changes.onmessage = () => {};
      void invoke("unwatch_updates", { id: changes.id }).catch(() => undefined);
    },
  };
}

export const searchUpdates = () => invoke<void>("search_updates");
export const cancelUpdate = () => invoke<void>("cancel_update");
export const setAutomaticUpdates = (automatic: boolean) =>
  invoke<void>("set_automatic_updates", { automatic });
export const dismissFailedUpdate = () => invoke<void>("dismiss_failed_update");
export const applyUpdate = () => invoke<void>("apply_update");
export const openReleaseNotes = () => invoke<void>("open_release_notes");

/** Uma recusa não muda nada: a janela continua como está. */
export function controlWindow(action: WindowAction) {
  void invoke("control_window", { action }).catch(() => undefined);
}

export const loadDeviceSnapshot = (id: DeviceId, generation: number) =>
  invoke<DeviceSnapshot | null>("get_device_snapshot", { id, generation });

export const loadSessionServices = () =>
  invoke<SessionServices>("get_session_services");

export function loadHomeView() {
  return invoke<HomeViewPreference>("get_home_view_preference");
}

export function saveHomeView(request: HomeViewUpdate) {
  return invoke<HomeViewPreference>("set_home_view_preference", { request });
}

export function isStaleRevision(error: unknown) {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    error.code === "stale_revision"
  );
}

export const loadSettings = () => invoke<SettingsSnapshot>("get_settings");
export const updateSettings = (request: SettingsUpdate) =>
  invoke<SettingsSnapshot>("update_settings", { request });
export type Personalization = {
  name: string | null;
  appearance: DeviceAppearance | null;
  picture: Omit<DevicePicture, "name"> | null;
};

/** Nome, desenho e imagem gravados juntos (REFs 065 e 066); `null` volta ao inicial. */
export const personalizeDevice = (
  id: DeviceId,
  { name, appearance, picture }: Personalization,
  expectedRevision: number,
) =>
  invoke<SettingsSnapshot>("personalize_device", {
    request: { id, name, appearance, picture, expectedRevision },
  });

type PictureHandler = (event: DevicePictureEvent) => void;

/** Aceita arquivos soltos na janela até `close`. O caminho não chega aqui. */
export function watchDevicePicture(onEvent: PictureHandler) {
  const events = new Channel<DevicePictureEvent>(onEvent);
  void invoke("watch_device_picture", { events }).catch(() => undefined);
  return {
    close() {
      events.onmessage = () => {};
      void invoke("unwatch_device_picture").catch(() => undefined);
    },
  };
}

/** Abre o seletor de arquivos; o andamento chega por `onEvent`. */
export const chooseDevicePicture = (onEvent: PictureHandler) =>
  invoke("choose_device_picture", {
    events: new Channel<DevicePictureEvent>(onEvent),
  });

/** Descarta a imagem não confirmada e interrompe a importação. */
export const discardDevicePicture = () => invoke("discard_device_picture");
export const saveDeviceOrder = (order: DeviceId[], expectedRevision: number) =>
  invoke<SettingsSnapshot>("save_device_order", {
    request: { order, expectedRevision },
  });
export const saveRoute = (route: SessionRoute, accessed: boolean) =>
  invoke<LocalDevicePreference[]>("save_session_route", { route, accessed });
export const loadDesktopInfo = () => invoke<DesktopInfo>("get_desktop_info");
export const copyAutostartLine = () => invoke<void>("copy_autostart_line");
export const resetSettings = (expectedRevision: number) =>
  invoke<SettingsSnapshot>("reset_settings", {
    expectedRevision,
    confirmed: true,
  });
export const exportSettings = () => invoke<boolean>("export_settings");
export const previewSettingsImport = () =>
  invoke<PendingImport | null>("preview_settings_import");
export const applySettingsImport = (
  token: number,
  associations: ImportAssociation[],
) =>
  invoke<SettingsSnapshot>("apply_settings_import", {
    request: { token, associations },
  });
export const discardSettingsImport = (token: number) =>
  invoke<void>("discard_settings_import", { token });
export const listDiagnostics = (days: number) =>
  invoke<DiagnosticEntry[]>("list_diagnostics", { days });
export const reportDeviceImage = (
  model: DeviceModel,
  outcome: DeviceImageOutcome,
) => invoke<void>("report_device_image", { model, outcome });
export const exportDiagnostics = (days: number) =>
  invoke<boolean>("export_diagnostics", { days });

export const saveDeviceBattery = (
  id: DeviceId,
  battery: BatteryPreference,
  expectedRevision: number,
) =>
  invoke<SettingsSnapshot>("set_device_battery", {
    id,
    battery,
    expectedRevision,
  });

export const saveDeviceKeyboard = (
  id: DeviceId,
  keyboard: KeyboardPreference,
  expectedRevision: number,
) =>
  invoke<SettingsSnapshot>("set_device_keyboard", {
    id,
    keyboard,
    expectedRevision,
  });

export const saveDeviceHighlightKeys = (
  id: DeviceId,
  enabled: boolean,
  expectedRevision: number,
) =>
  invoke<SettingsSnapshot>("set_device_highlight_keys", {
    id,
    enabled,
    expectedRevision,
  });
