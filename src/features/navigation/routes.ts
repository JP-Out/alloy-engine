import type {
  DeviceId,
  DeviceModel,
  DeviceSnapshot,
  SessionRoute,
} from "../../lib/contracts";

type KnownModel = Exclude<DeviceModel, "unknown">;

export type DeviceView = Extract<SessionRoute, { kind: "device" }>["view"];

export type Route =
  | { kind: "home" }
  | {
      kind: "device";
      id: DeviceId;
      model: KnownModel;
      displayName: string;
      view: DeviceView;
    };

export const homeRoute: Route = { kind: "home" };

export const primaryDeviceView = {
  astro_a50_gen4_pc_xbox: "controls",
  redragon_vata_pro_abnt2: "lighting",
  logitech_superlight2_dex: "controls",
} as const satisfies Record<KnownModel, DeviceView>;

export const deviceViewLabels = {
  controls: "Controles",
  equalizer: "Equalizador",
  lighting: "Iluminação",
  settings: "Configurações do dispositivo",
} as const;

export function deviceRoute(
  device: Pick<DeviceSnapshot, "id" | "model" | "displayName">,
): Extract<Route, { kind: "device" }> | null {
  if (device.model === "unknown") return null;
  return {
    kind: "device",
    id: device.id,
    model: device.model,
    displayName: device.displayName,
    view: primaryDeviceView[device.model],
  };
}

export function allowsView(model: DeviceModel, view: DeviceView) {
  return (
    model !== "unknown" &&
    (view === "settings" ||
      view === primaryDeviceView[model] ||
      (model === "astro_a50_gen4_pc_xbox" && view === "equalizer"))
  );
}

export function restoredRoute(
  session: SessionRoute | null | undefined,
  devices: readonly DeviceSnapshot[],
): Route {
  if (session?.kind !== "device") return homeRoute;
  const device = devices.find(
    ({ id, connection }) => id === session.id && connection === "connected",
  );
  const route =
    device && device.persistentIdentity ? deviceRoute(device) : null;
  return route && allowsView(route.model, session.view)
    ? { ...route, view: session.view }
    : homeRoute;
}
