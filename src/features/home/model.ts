import type { DeviceSnapshot } from "../../lib/contracts";

const nameOrder = new Intl.Collator("pt-BR", { sensitivity: "base" });

export function visibleDevices(
  devices: readonly DeviceSnapshot[],
  showDisconnected = false,
): DeviceSnapshot[] {
  return devices
    .filter(
      (device) => showDisconnected || device.connection !== "disconnected",
    )
    .sort((left, right) => {
      const byName = nameOrder.compare(left.displayName, right.displayName);
      if (byName !== 0) return byName;
      if (left.id === right.id) return 0;
      return left.id < right.id ? -1 : 1;
    });
}

export function batteryFor(device: DeviceSnapshot) {
  const battery = device.capabilities.find(({ id }) => id === "battery");
  if (!battery) return null;
  if (device.connection === "disconnected") return "unavailable";
  if (battery.availability === "communication_failure")
    return "communication_failure";
  if (
    battery.availability === "temporarily_unavailable" ||
    battery.availability === "disconnected"
  ) {
    return "unavailable";
  }
  if (
    device.connection === "connected" &&
    battery.availability === "available" &&
    battery.canRead &&
    battery.value?.kind === "battery_percent" &&
    battery.value.value >= 0 &&
    battery.value.value <= 100
  ) {
    return battery.value.value;
  }
  return "unknown";
}
