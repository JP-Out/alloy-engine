import { LoaderCircle, Radio, Unlink } from "lucide-react";
import type { ReactNode } from "react";
import type { AstroSnapshot, DeviceSnapshot } from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { deviceStatus, inventoryStatus } from "../device-status";
import { DeviceHeaderItem } from "../navigation/device-header";
import { useAstro } from "./client";
import { BatteryIndicator } from "./controls";

export const statuses = {
  on: "Fora da base",
  docked: "Na base",
  off: "Desligado",
  unknown: "Sem resposta",
} as const satisfies Record<string, Text>;

/**
 * REF-035/036: estado do headset e bateria no cabeçalho global, a partir da
 * leitura publicada. Uma bateria que deixou de ser atualizada aparece como
 * último valor, com o horário (`BatteryIndicator`).
 */
export function AstroHeaderStatus({
  snapshot,
  device,
}: {
  snapshot: AstroSnapshot | null;
  device: DeviceSnapshot;
}) {
  const t = useText();
  const general = snapshot
    ? deviceStatus(
        device.connection,
        snapshot.headset === "off"
          ? "disconnected"
          : snapshot.headset === "unknown"
            ? "unknown"
            : "connected",
        snapshot.battery?.freshness === "current" &&
          snapshot.battery.power === "charging",
        snapshot.connecting,
      )
    : inventoryStatus(device);
  return (
    <>
      <DeviceHeaderItem>
        {general === "Conectando…" ? (
          <LoaderCircle size={16} className="eq-saving" aria-hidden />
        ) : device.connection === "disconnected" ? (
          <Unlink size={16} aria-hidden />
        ) : (
          <Radio size={16} aria-hidden />
        )}
        {t(general)}
      </DeviceHeaderItem>
      {device.connection === "connected" && snapshot?.battery && (
        <BatteryIndicator sample={snapshot.battery} />
      )}
    </>
  );
}

/**
 * Para telas que não controlam o headset (Equalizador): só acompanha a
 * leitura publicada e a entrega a `children`. Sem visão de controle, nada é
 * enviado ao dispositivo; o backend lê estado e bateria no ritmo esparso da
 * Home enquanto o Equalizador da unidade está aberto (REF-053).
 */
export function AstroWatched({
  device,
  children,
}: {
  device: DeviceSnapshot;
  children: (snapshot: AstroSnapshot | null) => ReactNode;
}) {
  const { snapshot } = useAstro(device.id, device.generation, null);
  return <>{children(snapshot)}</>;
}
