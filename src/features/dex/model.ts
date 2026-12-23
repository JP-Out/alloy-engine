import type {
  DeviceSnapshot,
  DexSave,
  DexSnapshot,
  DpiRange,
} from "../../lib/contracts";
import type { Text } from "../../lib/i18n";

/** Todo DPI que o mouse aceita, em ordem. As faixas vizinhas dividem a ponta. */
export function dpiValues(ranges: readonly DpiRange[]): number[] {
  const values = new Set<number>();
  for (const { from, to, step } of ranges)
    for (let value = from; value <= to; value += step) values.add(value);
  return [...values];
}

/**
 * Posição do DPI no trilho. Os valores ficam à mesma distância uns dos outros:
 * o passo do mouse cresce com o DPI, e a escala acompanha.
 */
export function dpiIndex(value: number, values: readonly number[]) {
  const index = values.findIndex((item) => item >= value);
  return index < 0 ? values.length - 1 : index;
}

/** "1.650 DPI"; com eixos diferentes, "1.650 / 1.700 DPI". */
export function dpiText(x: number, y: number, format: Intl.NumberFormat) {
  return `${x === y ? format.format(x) : `${format.format(x)} / ${format.format(y)}`} DPI`;
}

export type MouseState = "connected" | "disconnected" | "unanswered";

/** Estado do cabeçalho: o da leitura e, antes dela, o do inventário. */
export function mouseState(
  device: Pick<DeviceSnapshot, "connection" | "headset">,
  snapshot: DexSnapshot | null,
): MouseState {
  if (device.connection === "disconnected") return "disconnected";
  const answers = snapshot
    ? snapshot.link !== null
    : device.connection === "connected" && device.headset === "connected";
  return answers ? "connected" : "unanswered";
}

export type SaveView = {
  state: "unsaved" | "saving" | "saved" | "failed" | "unconfirmed" | null;
  allowed: boolean;
  /** Por que o que está pendente não pode ser gravado agora. */
  blocked: Text | null;
};

/** O que a barra "Memória do mouse" mostra ao lado do botão. */
export function saveView(
  snapshot: Pick<DexSnapshot, "settings" | "save"> | null,
  saved: boolean,
): SaveView {
  const settings = snapshot?.settings;
  if (!settings) return { state: null, allowed: false, blocked: null };
  const save: DexSave = snapshot.save;
  if (save === "saving")
    return { state: "saving", allowed: false, blocked: null };
  if (save === "unconfirmed")
    return {
      state: "unconfirmed",
      allowed: false,
      blocked: "Operação bloqueada por segurança.",
    };
  const pending =
    settings.ratePending || settings.levels.some((level) => level.pending);
  return {
    state: !pending
      ? saved
        ? "saved"
        : null
      : save === "failed"
        ? "failed"
        : "unsaved",
    allowed: settings.savable,
    blocked: pending && !settings.savable ? "Operação em validação." : null,
  };
}
