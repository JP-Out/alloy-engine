import type {
  DeviceId,
  DeviceModel,
  DeviceSnapshot,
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

export const deviceViewLabels: Record<DeviceView, string> = {
  controls: "Controles",
  lighting: "Iluminação",
  settings: "Configurações do dispositivo",
};

export function deviceRoute(
  device: Pick<DeviceSnapshot, "id" | "model" | "displayName">,
): Route {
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
