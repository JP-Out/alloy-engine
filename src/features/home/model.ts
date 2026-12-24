import type {
  DeviceId,
  DeviceOrder,
  DeviceSnapshot,
  LocalDevicePreference,
  InventorySnapshot,
} from "../../lib/contracts";

const nameOrder = {
  "pt-BR": new Intl.Collator("pt-BR", { sensitivity: "base" }),
  en: new Intl.Collator("en", { sensitivity: "base" }),
};

const category = {
  astro_a50_gen4_pc_xbox: 0,
  redragon_vata_pro_abnt2: 1,
  logitech_superlight2_dex: 2,
  unknown: 3,
} as const;
const idOrder = (left: DeviceId, right: DeviceId) =>
  left === right ? 0 : left < right ? -1 : 1;

export function visibleDevices(
  devices: readonly DeviceSnapshot[],
  showDisconnected = false,
  options?: {
    order: DeviceOrder;
    locale: keyof typeof nameOrder;
    preferences: readonly LocalDevicePreference[];
    customOrder: readonly DeviceId[];
    showUnsupported?: boolean;
  },
): DeviceSnapshot[] {
  const access = new Map(
    options?.preferences.map(({ id, lastAccess }) => [id, lastAccess]),
  );
  const position = new Map(
    options?.customOrder.map((id, index) => [id, index]),
  );
  const collator = nameOrder[options?.locale ?? "pt-BR"];
  return devices
    .filter((device) => device.model !== "unknown" || options?.showUnsupported)
    .filter(
      (device) => showDisconnected || device.connection !== "disconnected",
    )
    .sort((left, right) => {
      const leftRank = position.get(left.id) ?? position.size;
      const rightRank = position.get(right.id) ?? position.size;
      const byName = collator.compare(left.displayName, right.displayName);
      const byCategory = category[left.model] - category[right.model];
      const byId = idOrder(left.id, right.id);
      switch (options?.order) {
        case "name_desc":
          return -byName || byCategory || byId;
        case "category":
          return byCategory || byName || byId;
        case "last_access":
          return (
            (access.get(right.id) ?? 0) - (access.get(left.id) ?? 0) ||
            byName ||
            byCategory ||
            byId
          );
        case "custom":
          return leftRank - rightRank || byName || byCategory || byId;
        default:
          return byName || byCategory || byId;
      }
    });
}

export function moveDevice(
  order: readonly DeviceId[],
  from: DeviceId,
  to: DeviceId,
) {
  const source = order.indexOf(from);
  const target = order.indexOf(to);
  if (source < 0 || target < 0 || source === target) return null;
  const result = [...order];
  result.splice(source, 1);
  result.splice(target, 0, from);
  return result;
}

export function batteryFor(device: DeviceSnapshot) {
  const battery = device.capabilities.find(({ id }) => id === "battery");
  if (!battery) return null;
  // REF-024: desconectado mostra só o estado de conexão, como no Figma.
  if (device.connection === "disconnected") return null;
  if (device.connecting) return null;
  if (battery.availability === "communication_failure")
    return "communication_failure";
  if (
    battery.availability === "temporarily_unavailable" ||
    battery.availability === "disconnected" ||
    battery.availability === "not_implemented" ||
    battery.availability === "permission_denied" ||
    battery.availability === "stale"
  ) {
    return "unavailable";
  }
  if (
    device.connection === "connected" &&
    battery.availability === "available" &&
    battery.canRead &&
    battery.freshness === "current" &&
    battery.value?.kind === "battery_percent" &&
    battery.value.value >= 0 &&
    battery.value.value <= 100
  ) {
    return battery.value.value;
  }
  return "unknown";
}

export function newestInventory(
  previous: InventorySnapshot | null,
  incoming: InventorySnapshot,
) {
  // Every publication is a complete snapshot, including after a skipped revision.
  return previous && previous.revision >= incoming.revision
    ? previous
    : incoming;
}
