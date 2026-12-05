import type {
  DeviceId,
  DeviceModel,
  DeviceSnapshot,
  SessionRoute,
} from "../../lib/contracts";

export type DeviceView = "controls" | "lighting" | "settings";

export type Route =
  | { kind: "home" }
  | {
      kind: "device";
      id: DeviceId;
      model: DeviceModel;
      displayName: string;
      view: DeviceView;
    };

export const homeRoute: Route = { kind: "home" };

export const primaryDeviceView = {
  astro_a50_gen4_pc_xbox: "controls",
  redragon_vata_pro_abnt2: "lighting",
} as const satisfies Record<DeviceModel, DeviceView>;

export const deviceViewLabels = {
  controls: "Controles",
  lighting: "Iluminação",
  settings: "Configurações do dispositivo",
} as const;

export function deviceRoute(
  device: Pick<DeviceSnapshot, "id" | "model" | "displayName">,
): Extract<Route, { kind: "device" }> {
  return {
    kind: "device",
    id: device.id,
    model: device.model,
    displayName: device.displayName,
    view: primaryDeviceView[device.model],
  };
}

export function allowsView(model: DeviceModel, view: DeviceView) {
  return view === "settings" || view === primaryDeviceView[model];
}

export function restoredRoute(
  session: SessionRoute | null | undefined,
  devices: readonly DeviceSnapshot[],
): Route {
  if (session?.kind !== "device") return homeRoute;
  const device = devices.find(
    ({ id, connection }) => id === session.id && connection === "connected",
  );
  return device && allowsView(device.model, session.view)
    ? { ...deviceRoute(device), view: session.view }
    : homeRoute;
}
