import type {
  DeviceSnapshot,
  LocalDevicePreference,
} from "../../lib/contracts";

/**
 * REF-020: nome e preferências de apresentação podem ser gravados quando a
 * unidade tem identidade persistente ou quando o backend as resolve pelo
 * modelo (unidade de modelo reconhecido sem identificador único).
 */
export function personalizable(
  device: DeviceSnapshot,
  preference: LocalDevicePreference | undefined,
): boolean {
  return device.persistentIdentity || preference?.scope === "model";
}

/**
 * Nome efetivo de cada dispositivo, ponto único para todas as telas: o
 * personalizado, quando houver, ou o original. Unidades que compartilham as
 * preferências do mesmo modelo recebem uma numeração temporária, na ordem em
 * que se conectaram nesta sessão, só para diferenciá-las na tela.
 */
export function effectiveDevices(
  devices: readonly DeviceSnapshot[],
  preferences: readonly LocalDevicePreference[] | undefined,
): DeviceSnapshot[] {
  const byId = new Map(preferences?.map((item) => [item.id, item]));
  const shared = new Map<string, DeviceSnapshot[]>();
  for (const device of devices) {
    if (byId.get(device.id)?.scope !== "model") continue;
    shared.set(device.model, [...(shared.get(device.model) ?? []), device]);
  }
  const numbers = new Map<string, number>();
  for (const group of shared.values()) {
    if (group.length < 2) continue;
    [...group]
      .sort((a, b) => a.generation - b.generation)
      .forEach((device, index) => numbers.set(device.id, index + 1));
  }
  return devices.map((device) => {
    const name = byId.get(device.id)?.customName ?? device.displayName;
    const number = numbers.get(device.id);
    const displayName = number ? `${name} (${number})` : name;
    return displayName === device.displayName
      ? device
      : { ...device, displayName };
  });
}
