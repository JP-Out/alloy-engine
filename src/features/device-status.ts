import type { ConnectionState, DeviceSnapshot } from "../lib/contracts";
import type { Text } from "../lib/i18n";

// REF-055: a conexão USB da base e o estado do headset são independentes.
export function deviceStatus(
  connection: ConnectionState,
  headset: DeviceSnapshot["headset"],
  charging: boolean,
): Text {
  if (connection === "disconnected") return "Desconectado";
  if (connection === "unknown") return "Desconhecida";
  if (headset === "disconnected") return "Desligado";
  if (headset === "unknown") return "Sem resposta";
  if (headset === "connected" && charging) return "Carregando";
  return "Conectado";
}
