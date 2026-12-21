import { Radio } from "lucide-react";
import type { ReactNode } from "react";
import type { AstroSnapshot, DeviceSnapshot } from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { DeviceHeaderItem } from "../navigation/device-header";
import { useAstro } from "./client";
import { BatteryIndicator } from "./controls";

export const statuses = {
  on: "Ligado · Fora da base",
  docked: "Na base",
  off: "Desligado",
  unknown: "Desconhecido",
} as const satisfies Record<string, Text>;

/**
 * REF-035/036: estado do headset e bateria no cabeçalho global, a partir da
 * leitura publicada. Uma bateria que deixou de ser atualizada aparece como
 * último valor, com o horário (`BatteryIndicator`).
 */
export function AstroHeaderStatus({
  snapshot,
}: {
  snapshot: AstroSnapshot | null;
}) {
  const t = useText();
  return (
    <>
      <DeviceHeaderItem>
        <Radio size={16} aria-hidden />
        {t(statuses[snapshot?.headset ?? "unknown"])}
      </DeviceHeaderItem>
      {snapshot?.battery && <BatteryIndicator sample={snapshot.battery} />}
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
