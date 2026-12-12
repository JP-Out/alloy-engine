/**
 * Estado e regras da Iluminação do Redragon VATA PRO (Etapa 07.2).
 *
 * Catálogo, campos, domínios e geometria vêm do núcleo Rust (`contracts.ts`).
 * Nada aqui fala com o teclado: o rascunho abaixo é uma demonstração local e
 * nunca é apresentado como estado do hardware.
 */
import {
  VATA_EFFECTS,
  VATA_LEVEL_MAX,
  VATA_PALETTE_POSITIONS,
  type DirectionSet,
  type EffectModel,
  type FieldKind,
  type FieldSupport,
  type GlobalSettings,
  type KeyboardFormat,
  type KeyboardLayout,
  type KeyboardPreference,
  type ModeFields,
} from "../../lib/contracts.ts";
import type { Text } from "../../lib/i18n.ts";
import { choices } from "../settings/options.ts";
import { hslToRgb, type Rgb } from "./color.ts";

const effects = new Map<number, EffectModel>(
  VATA_EFFECTS.map((effect) => [effect.id, effect]),
);

/** Campos, domínio e validação do modo. Códigos fora do catálogo são desconhecidos. */
export function fieldsFor(mode: number): ModeFields {
  const effect = effects.get(mode);
  return effect ? { kind: "known", effect } : { kind: "unknown", id: mode };
}

export function fieldOf(mode: number, kind: FieldKind): FieldSupport | null {
  const fields = fieldsFor(mode);
  return (
    (fields.kind === "known" &&
      fields.effect.fields.find((field) => field.kind === kind)) ||
    null
  );
}

/** Nome do efeito. Um código desconhecido continua legível. */
export function effectName(mode: number, unknown: string) {
  const fields = fieldsFor(mode);
  return fields.kind === "known" ? fields.effect.name : `${unknown} (${mode})`;
}

export type DirectionChoice = "first" | "second";

/** `0xff` é a primeira opção e `0x00` a segunda (MATRIZ_EFEITOS.md). */
export const directionLabels = {
  up_down: ["Para cima", "Para baixo"],
  spread_gather: ["Espalhar", "Convergir"],
  left_right: ["Para a esquerda", "Para a direita"],
} as const satisfies Record<DirectionSet, readonly [Text, Text]>;

export const paletteChoices = [
  { name: "Vermelho", color: { r: 255, g: 0, b: 0 } },
  { name: "Amarelo", color: { r: 255, g: 255, b: 0 } },
  { name: "Verde", color: { r: 0, g: 255, b: 0 } },
  { name: "Azul", color: { r: 0, g: 0, b: 255 } },
] as const satisfies ReadonlyArray<{ name: Text; color: Rgb }>;

export interface LightingDraft {
  on: boolean;
  mode: number;
  brightness: number;
  speed: number;
  direction: DirectionChoice;
  color: Rgb;
  palette: number;
}

/** Ponto de partida de demonstração: Spectrum com brilho 5 e velocidade 3 (exemplo de bancada). */
export const initialDraft: LightingDraft = {
  on: true,
  mode: 4,
  brightness: 5,
  speed: 3,
  direction: "first",
  color: { r: 255, g: 0, b: 0 },
  palette: 0,
};

export function clampLevel(value: number) {
  return Math.min(VATA_LEVEL_MAX, Math.max(0, Math.round(value)));
}

export function clampPalette(value: number) {
  return Math.min(VATA_PALETTE_POSITIONS - 1, Math.max(0, Math.round(value)));
}

/** Só efeitos do catálogo podem ser escolhidos. */
export function selectEffect(draft: LightingDraft, mode: number) {
  return effects.has(mode) ? { ...draft, mode } : draft;
}

export const catalog = VATA_EFFECTS;

/**
 * Emissão da prévia estática. É um cálculo visual local: sem ritmo, ordem nem
 * distribuição confirmados do firmware.
 */
export type Emission =
  | { kind: "off" }
  | { kind: "unavailable" }
  | { kind: "uniform"; color: Rgb }
  | { kind: "spectrum" };

export function emissionFor(draft: LightingDraft): Emission {
  if (!draft.on) return { kind: "off" };
  const fields = fieldsFor(draft.mode);
  if (fields.kind !== "known") return { kind: "unavailable" };
  switch (fields.effect.preview) {
    case "spectrum":
      return { kind: "spectrum" };
    case "solid":
      return { kind: "uniform", color: draft.color };
    case "palette":
      return {
        kind: "uniform",
        color: (paletteChoices[draft.palette] ?? paletteChoices[0]).color,
      };
    case "unavailable":
      return { kind: "unavailable" };
  }
}

/** Faixas do Spectrum: magenta à esquerda, passando por azul, ciano e verde, até laranja. */
export function spectrumColor(position: number): Rgb {
  const t = Math.min(1, Math.max(0, position));
  return hslToRgb(320 - t * 290, 0.95, 0.55);
}

/**
 * Par de layout e formato exibido na prévia. A preferência individual
 * prevalece; em herança, vale a detecção do modelo quando ativada e, sem ela,
 * o padrão global (`KeyboardPreference::effective`, no Rust).
 */
export function effectiveKeyboard(
  preference: KeyboardPreference | undefined,
  global: Pick<
    GlobalSettings,
    "detectKeyboard" | "keyboardLayout" | "keyboardFormat"
  > | null,
  detected: { layout: KeyboardLayout; format: KeyboardFormat },
): { layout: KeyboardLayout; format: KeyboardFormat } {
  if (preference?.mode === "custom") {
    return { layout: preference.layout, format: preference.format };
  }
  if (global && !global.detectKeyboard) {
    return { layout: global.keyboardLayout, format: global.keyboardFormat };
  }
  return detected;
}

/** Variante física do VATA PRO ABNT2 identificada pelo catálogo. */
export const detectedKeyboard = {
  layout: "abnt2",
  format: "full_size",
} as const;

/** Nome exibido sob a prévia e nas Configurações, por exemplo "ABNT2 Full Size". */
export function keyboardName(layout: KeyboardLayout, format: KeyboardFormat) {
  return `${choices.keyboardLayout[layout]} ${choices.keyboardFormat[format]}`;
}

/**
 * Os controles de demonstração só existem no inventário explicitamente
 * simulado (canal Dev). Qualquer outra origem mostra a tela indisponível.
 */
export function isDemoInventory(
  snapshot: { source: string } | null | undefined,
) {
  return snapshot?.source === "simulation";
}
