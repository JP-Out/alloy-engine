import type { ConnectionState, DeviceSnapshot } from "../lib/contracts";
import type { Text } from "../lib/i18n";
import { batteryFor } from "./home/model";

// REF-055: a conexão USB da base e o estado do headset são independentes.
export function deviceStatus(
  connection: ConnectionState,
  headset: DeviceSnapshot["headset"],
  charging: boolean,
  connecting: boolean,
): Text {
  if (connection === "disconnected") return "Desconectado";
  if (connection === "unknown") return "Desconhecida";
  // REF-064: a base recém-conectada ainda não respondeu à primeira leitura.
  if (connecting) return "Conectando…";
  if (headset === "disconnected") return "Desligado";
  if (headset === "unknown") return "Sem resposta";
  if (headset === "connected" && charging) return "Carregando";
  return "Conectado";
}

// A Home e o cabeçalho usam a mesma leitura até chegar o detalhe do A50.
export function inventoryStatus(
  device: DeviceSnapshot,
  battery = batteryFor(device),
): Text {
  return deviceStatus(
    device.connection,
    device.headset,
    typeof battery === "number" && device.batteryPower === "charging",
    device.connecting,
  );
}
