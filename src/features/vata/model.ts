/**
 * Estado e regras da Iluminação do Redragon VATA PRO (Etapa 07.2).
 *
 * Catálogo, campos, domínios e geometria vêm do núcleo Rust (`contracts.ts`).
 * Nada aqui fala com o teclado: o rascunho abaixo é uma demonstração local e
 * nunca é apresentado como estado do hardware.
 */
import {
  ABNT2_FULL_SIZE,
  VATA_EFFECTS,
  VATA_LEVEL_MAX,
  VATA_PALETTE_POSITIONS,
  type DirectionSet,
  type EffectModel,
  type FieldKind,
  type DeviceSnapshot,
  type FieldSupport,
  type GlobalSettings,
  type KeyboardGeometry,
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
  /** Último brilho positivo, usado para restaurar depois de zerar. */
  restoreBrightness: number;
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
  restoreBrightness: 5,
  speed: 3,
  direction: "first",
  color: { r: 255, g: 0, b: 0 },
  palette: 0,
};

/**
 * Só onde a bancada confirmou, a olho, que brilho 0 apaga a iluminação (a
 * escrita do brilho é `validated`: Spectrum). Nos demais efeitos o zero é só um
 * nível e a prévia não afirma que o teclado apaga.
 */
export function zeroTurnsOff(mode: number) {
  return fieldOf(mode, "brightness")?.write === "validated";
}

/** Iluminação acesa na prévia: ligada e, onde validado, com brilho acima de zero. */
export function isLit(draft: LightingDraft) {
  return draft.on && !(zeroTurnsOff(draft.mode) && draft.brightness === 0);
}

/**
 * Altera o brilho. O último brilho positivo é preservado para restauração. Sem
 * curva de intensidade: a prévia só distingue aceso de apagado.
 */
export function withBrightness(draft: LightingDraft, value: number) {
  const brightness = clampLevel(value);
  return {
    ...draft,
    brightness,
    restoreBrightness: brightness > 0 ? brightness : draft.restoreBrightness,
  };
}

/**
 * Interruptor da iluminação. Apagada por brilho zero (Spectrum), religar
 * restaura o último brilho positivo; apagada pelo interruptor, religar apenas
 * volta a ligar.
 */
export function toggleLighting(draft: LightingDraft): LightingDraft {
  if (isLit(draft)) return { ...draft, on: false };
  if (!draft.on) return { ...draft, on: true };
  return { ...draft, brightness: draft.restoreBrightness };
}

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
  /** Sem leitura do teclado: nada é afirmado sobre o estado. */
  | { kind: "unknown" }
  | { kind: "unavailable" }
  | { kind: "uniform"; color: Rgb }
  | { kind: "spectrum" };

export function emissionFor(draft: LightingDraft): Emission {
  if (!isLit(draft)) return { kind: "off" };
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

/** Renderizadores implementados. Cada par de layout e formato tem a sua geometria. */
const renderers: ReadonlyArray<KeyboardGeometry> = [ABNT2_FULL_SIZE];

export const supportedKeyboards = renderers.map(({ layout, format }) => ({
  layout,
  format,
}));

export function geometryFor(layout: KeyboardLayout, format: KeyboardFormat) {
  return (
    renderers.find(
      (geometry) => geometry.layout === layout && geometry.format === format,
    ) ?? null
  );
}

/**
 * Representação a desenhar. O valor pedido (armazenado) é preservado; quando
 * não há renderizador para ele, a prévia usa o par detectado e `limited` avisa.
 */
export function keyboardView(
  preference: KeyboardPreference | undefined,
  global: Parameters<typeof effectiveKeyboard>[1],
  detected: { layout: KeyboardLayout; format: KeyboardFormat },
) {
  const requested = effectiveKeyboard(preference, global, detected);
  const exact = geometryFor(requested.layout, requested.format);
  const geometry = exact ?? geometryFor(detected.layout, detected.format);
  if (!geometry) throw new Error("sem renderizador para o teclado detectado");
  return {
    requested,
    geometry,
    name: keyboardName(geometry.layout, geometry.format),
    limited: exact === null,
  };
}

/**
 * Tela de Iluminação: o que é afirmado, o que é controlável e o que é
 * desconhecido. Sem demonstração não há leitura do teclado.
 */
export function lightingView(
  draft: LightingDraft,
  state: { demo: boolean; connected: boolean },
) {
  const available = state.demo && state.connected;
  const fields = fieldsFor(draft.mode);
  const effect = fields.kind === "known" ? fields.effect : null;
  const has = (kind: FieldKind) =>
    available && !!effect?.fields.some((field) => field.kind === kind);
  return {
    available,
    /** `unknown` não afirma ligado nem desligado. */
    toggle: !available ? ("unknown" as const) : isLit(draft) ? "on" : "off",
    locked: !available || !draft.on,
    emission: available ? emissionFor(draft) : ({ kind: "unknown" } as const),
    shows: {
      brightness: has("brightness"),
      speed: has("speed"),
      direction: has("direction"),
      color:
        has("color") &&
        effect?.fields.find((field) => field.kind === "color")
          ?.compatibility === "compatible",
      colorPending:
        has("color") &&
        effect?.fields.find((field) => field.kind === "color")
          ?.compatibility === "conditional",
      palette: has("palette"),
      perKeyEditor: available && !!effect?.perKeyEditor,
    },
  };
}

export type IdentificationRow = {
  title: Text;
  /** `null` quando o dado não é lido nesta versão. */
  value: string | null;
  source: "catalog" | "inventory" | "unavailable";
};

/**
 * Identificação em Configurações. Fabricante, modelo e layout vêm do catálogo
 * do Alloy; a conexão, do inventário. ID e revisão USB só serão exibidos quando
 * lidos do dispositivo (07.3): hoje constam como indisponíveis.
 */
export function identificationRows(
  device: Pick<DeviceSnapshot, "transport">,
): IdentificationRow[] {
  return [
    { title: "Fabricante", value: "Redragon", source: "catalog" },
    { title: "Modelo", value: "K580RGB-PRO", source: "catalog" },
    {
      title: "Layout",
      value: choices.keyboardLayout[detectedKeyboard.layout],
      source: "catalog",
    },
    {
      title: "Conexão",
      value: device.transport === "usb" ? "USB" : null,
      source: device.transport === "usb" ? "inventory" : "unavailable",
    },
    { title: "ID USB", value: null, source: "unavailable" },
    { title: "Revisão USB", value: null, source: "unavailable" },
  ];
}
