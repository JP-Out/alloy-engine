/**
 * Estado e regras da Iluminação do Redragon VATA PRO (Etapa 07.2).
 *
 * Catálogo, campos, domínios e geometria vêm do núcleo Rust (`contracts.ts`).
 * Nada aqui fala com o teclado: o rascunho abaixo é uma demonstração local e
 * nunca é apresentado como estado do hardware.
 */
import {
  KEYBOARD_GEOMETRIES,
  VATA_EFFECTS,
  VATA_KEYBOARD_GEOMETRY,
  VATA_LEVEL_MAX,
  VATA_SAMPLE_KEYS,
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
  type PreviewRate,
  type VataIdentity,
  type VataIntent,
  type VataLevelReading,
  type VataLightingSnapshot,
  type VataReadFailure,
  type VataState,
  type VataWriteFault,
  type VataWriteRefusal,
} from "../../lib/contracts.ts";
import type { Text } from "../../lib/i18n.ts";
import { deviceCatalog } from "../../lib/device-catalog.ts";
import { nearestLevel } from "../../lib/level-scale.ts";
import { choices } from "../settings/options.ts";
import { hslToRgb, hsvToRgb, sameColor, type Rgb } from "./color.ts";
import { MOTIONS, motionStepMs } from "./motion.ts";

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

/**
 * Escala do controle de nível: os níveis que o núcleo oferece no efeito. Sem
 * nenhum liberado, o domínio documentado do campo, só para situar o valor.
 */
export function levelsFor(
  mode: number,
  kind: "brightness" | "speed",
): readonly number[] {
  const field = fieldOf(mode, kind);
  if (field?.levels.length) return field.levels;
  const { min, max, step } =
    field?.domain.kind === "stepped"
      ? field.domain
      : { min: 0, max: VATA_LEVEL_MAX, step: 1 };
  return Array.from(
    { length: Math.floor((max - min) / step) + 1 },
    (_, index) => min + index * step,
  );
}

/** Nome do efeito. Um código desconhecido continua legível. */
export function effectName(mode: number, unknown: string) {
  const fields = fieldsFor(mode);
  return fields.kind === "known" ? fields.effect.name : `${unknown} (${mode})`;
}

export type DirectionChoice = "first" | "second";

/** `0xff` é a primeira opção e `0x00` a segunda, como visto no teclado. */
export const directionLabels = {
  up_down: ["Para cima", "Para baixo"],
  gather_spread: ["Convergir", "Espalhar"],
  left_right: ["Para a esquerda", "Para a direita"],
  right_left: ["Para a direita", "Para a esquerda"],
} as const satisfies Record<DirectionSet, readonly [Text, Text]>;

/**
 * Ordem dos botões. A posição na tela não muda de um efeito para o outro, mesmo
 * quando o byte de cada sentido é o contrário.
 */
export function directionOrder(set: DirectionSet): readonly DirectionChoice[] {
  return set === "right_left" || set === "gather_spread"
    ? ["second", "first"]
    : ["first", "second"];
}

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
 * Brilho 0 apaga a iluminação onde isso foi observado nesta unidade: todos os
 * efeitos do catálogo do núcleo (`zeroTurnsOff`). Num efeito desconhecido, a
 * prévia não afirma que o teclado apaga.
 */
export function zeroTurnsOff(mode: number) {
  return effects.get(mode)?.zeroTurnsOff ?? false;
}

/** Iluminação acesa na prévia: ligada e, onde validado, com brilho acima de zero. */
export function isLit(draft: LightingDraft) {
  return draft.on && !(zeroTurnsOff(draft.mode) && draft.brightness === 0);
}

/**
 * Altera o brilho. O último brilho positivo é preservado para restauração.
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

/**
 * Só efeitos do catálogo podem ser escolhidos. Os níveis da demonstração vão
 * ao mais próximo entre os que o efeito oferece.
 */
export function selectEffect(draft: LightingDraft, mode: number) {
  if (!effects.has(mode)) return draft;
  const brightness = levelsFor(mode, "brightness");
  const fit = (value: number, levels: readonly number[]) =>
    nearestLevel(value, levels) ?? value;
  return {
    ...draft,
    mode,
    brightness: fit(draft.brightness, brightness),
    restoreBrightness: fit(draft.restoreBrightness, brightness),
    speed: fit(draft.speed, levelsFor(mode, "speed")),
  };
}

export const catalog = VATA_EFFECTS;

/** Na demonstração, o ritmo de um efeito sem controle de velocidade. */
const VATA_SPEED_DEFAULT = 5;

/**
 * Emissão da prévia. É um cálculo visual local, com os parâmetros lidos; não
 * acompanha a fase em que o teclado está.
 */
export type Emission =
  | { kind: "off" }
  /** Leitura ausente ou incompleta para o modelo visual. */
  | { kind: "unknown" }
  | { kind: "unavailable" }
  | { kind: "uniform"; color: Rgb; gain: number }
  /**
   * `stepMs`: tempo em cada cor do ciclo; `null` sem velocidade conhecida.
   * `reverse`: do vermelho para o magenta, em vez do amarelo.
   */
  | { kind: "spectrum"; gain: number; stepMs: number | null; reverse: boolean }
  /** Surmount: a cor muda com a digitação (`surmount.ts`). */
  | { kind: "palette"; position: number; gain: number }
  /** Customizável: a cor de cada tecla (`keys.ts`). */
  | { kind: "keys"; colors: string; gain: number }
  /** Movimento calculado tecla a tecla (`motion.ts`); `mode` é o efeito. */
  | {
      kind: "motion";
      mode: number;
      color: Rgb;
      gain: number;
      stepMs: number | null;
      reverse: boolean;
    };

/**
 * Tabela de brilho do firmware 0105 para o Spectrum e o Sólido, por nível
 *.
 */
const FIRMWARE_BRIGHTNESS = [0, 32, 64, 128, 190, 255];

/**
 * Intensidade relativa da prévia, de 0 a 1. A tabela é o ciclo do LED; a raiz
 * aproxima a claridade percebida e é uma escolha visual, não uma medição. Sem
 * tabela conhecida para o efeito ou o nível, a prévia não varia.
 */
export function emissionGain(mode: number, brightness: number) {
  const duty = zeroTurnsOff(mode) ? FIRMWARE_BRIGHTNESS[brightness] : undefined;
  return duty === undefined ? 1 : (duty / 255) ** (1 / 2.2);
}

/** Há luz desenhada. */
export function isEmitting(
  emission: Emission,
): emission is Extract<Emission, { gain: number }> {
  return (
    emission.kind === "uniform" ||
    emission.kind === "spectrum" ||
    emission.kind === "palette" ||
    emission.kind === "keys" ||
    emission.kind === "motion"
  );
}

/** Duração das transições da prévia, em ms (protótipo da REF-042). */
export const POWER_MS = 300;
export const CHANGE_MS = 200;

const sameRhythm = (
  a: { stepMs: number | null; reverse: boolean },
  b: { stepMs: number | null; reverse: boolean },
) => a.stepMs === b.stepMs && a.reverse === b.reverse;

/** Mesma luz, a menos do ritmo e do sentido do movimento. */
function sameLight(a: Emission, b: Emission) {
  if (a.kind === "spectrum" && b.kind === "spectrum") return a.gain === b.gain;
  return (
    a.kind === "motion" &&
    b.kind === "motion" &&
    a.mode === b.mode &&
    a.gain === b.gain &&
    sameColor(a.color, b.color)
  );
}

/**
 * Ligar e apagar esmaece mais devagar do que trocar cor ou brilho. Mudar só a
 * velocidade ou o sentido de um movimento não altera a luz atual e não tem
 * transição.
 */
export function transitionMs(from: Emission, to: Emission) {
  if (sameLight(from, to)) return 0;
  return isEmitting(from) === isEmitting(to) ? CHANGE_MS : POWER_MS;
}

export function sameEmission(a: Emission, b: Emission) {
  if (a.kind === "spectrum" || a.kind === "motion")
    return b.kind === a.kind && sameLight(a, b) && sameRhythm(a, b);
  if (a.kind === "palette")
    return (
      b.kind === "palette" && a.position === b.position && a.gain === b.gain
    );
  if (a.kind === "keys")
    return b.kind === "keys" && a.colors === b.colors && a.gain === b.gain;
  if (a.kind !== b.kind) return false;
  return (
    a.kind !== "uniform" ||
    b.kind !== "uniform" ||
    (a.gain === b.gain && sameColor(a.color, b.color))
  );
}

/** Emissão em movimento de um efeito, ou `null` se ele não tem modelo. */
function motionFor(
  mode: number,
  color: Rgb,
  gain: number,
  speed: number | null,
  reverse: boolean,
): Emission | null {
  const motion = MOTIONS[mode];
  return motion
    ? {
        kind: "motion",
        mode,
        color,
        gain,
        stepMs: motionStepMs(motion, speed),
        reverse,
      }
    : null;
}

export function emissionFor(draft: LightingDraft): Emission {
  if (!isLit(draft)) return { kind: "off" };
  const fields = fieldsFor(draft.mode);
  if (fields.kind !== "known") return { kind: "unavailable" };
  const gain = emissionGain(draft.mode, draft.brightness);
  switch (fields.effect.preview) {
    case "spectrum":
      return {
        kind: "spectrum",
        gain,
        stepMs: spectrumStepMs(draft.speed),
        reverse: false,
      };
    case "solid":
      return { kind: "uniform", color: draft.color, gain };
    case "palette":
      return { kind: "palette", position: draft.palette, gain };
    case "keys":
      return { kind: "keys", colors: VATA_SAMPLE_KEYS, gain };
    case "motion":
      return (
        motionFor(
          draft.mode,
          draft.color,
          gain,
          fieldOf(draft.mode, "speed") ? draft.speed : VATA_SPEED_DEFAULT,
          !!fieldOf(draft.mode, "direction") && draft.direction === "second",
        ) ?? { kind: "unavailable" }
      );
    case "unavailable":
      return { kind: "unavailable" };
  }
}

/**
 * Ciclo do Spectrum no firmware 0105: o teclado
 * inteiro numa cor só, que percorre 192 passos. Cada passo dura
 * `40 × (byte + 1)` tiques, e o nível é `5 − byte`. A duração vem da volta
 * cronometrada no teclado no nível 5, 6,8 s; os outros níveis seguem a
 * proporção do firmware e não foram medidos.
 */
export const SPECTRUM_STEPS = 192;
const SPECTRUM_STEP_MS = 35.5;
const SPECTRUM_SPEED_MAX = 5;

export function spectrumStepMs(level: number | null) {
  return level === null || level < 0 || level > SPECTRUM_SPEED_MAX
    ? null
    : SPECTRUM_STEP_MS * (SPECTRUM_SPEED_MAX + 1 - level);
}

/**
 * Cor do passo, no sentido `ff`: vermelho, amarelo, verde, ciano, azul e
 * magenta. O firmware curva a potência do LED dentro de cada trecho; matiz em ritmo constante
 * aproxima o que se percebe, como em `emissionGain`.
 */
export function spectrumCycleColor(step: number): Rgb {
  return hsvToRgb({
    h: (step % SPECTRUM_STEPS) * (360 / SPECTRUM_STEPS),
    s: 1,
    v: 1,
  });
}

/** Teto de atualizações por segundo de "Fluidez da prévia" (APP_SETTINGS.md). */
export const previewFps = {
  economy: 24,
  balanced: 30,
  high: 60,
} as const satisfies Record<PreviewRate, number>;

/**
 * Quadro parado do Spectrum, sem animação: faixas de magenta a laranja, como
 * no protótipo. Identificam o efeito; o teclado não mostra faixas.
 */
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
export const detectedKeyboard = deviceCatalog.redragon_vata_pro_abnt2.keyboard;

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
const renderers: ReadonlyArray<KeyboardGeometry> = KEYBOARD_GEOMETRIES;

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
 * Representação a desenhar. O par do próprio VATA usa o desenho do modelo, que
 * não tem a tecla "," do bloco numérico; os demais, o desenho genérico. O valor
 * pedido (armazenado) é preservado; quando não há renderizador para ele, a
 * prévia usa o desenho do modelo e `limited` avisa.
 */
export function keyboardView(
  preference: KeyboardPreference | undefined,
  global: Parameters<typeof effectiveKeyboard>[1],
  detected: { layout: KeyboardLayout; format: KeyboardFormat },
) {
  const requested = effectiveKeyboard(preference, global, detected);
  const exact = geometryFor(requested.layout, requested.format);
  const own =
    requested.layout === detected.layout &&
    requested.format === detected.format;
  const geometry = exact && !own ? exact : VATA_KEYBOARD_GEOMETRY;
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
      color: has("color"),
      palette: has("palette"),
      perKeyEditor: available && !!effect?.perKeyEditor,
    },
  };
}

/**
 * Controles desenhados à espera da primeira leitura, sem valor. Com o efeito
 * lido por último, os dele. Sem ele, só o brilho, que todo efeito tem: os
 * outros entram depois dele e não tiram nada do lugar (REF-093).
 */
export function waitingShows(draft: LightingDraft, modeKnown: boolean) {
  const { shows } = lightingView(draft, { demo: true, connected: true });
  return modeKnown
    ? shows
    : {
        brightness: true,
        speed: false,
        direction: false,
        color: false,
        palette: false,
        perKeyEditor: false,
      };
}

/** Nível lido: `null` quando fora do domínio documentado (mostrado em bruto). */
function level(reading: VataLevelReading) {
  return reading.kind === "level" ? reading.value : null;
}

/**
 * Tela de Iluminação a partir de uma leitura confirmada do teclado. Tudo fica
 * somente leitura: a escrita física não existe nesta versão. Campos ausentes
 * na leitura não aparecem e nenhum valor é inventado para completá-los.
 */
export function readingView(snapshot: VataLightingSnapshot) {
  const { reading } = snapshot;
  const known = reading.effect.kind === "known";
  const mode = reading.effect.id;
  const brightness = level(reading.brightness.value);
  const speed = reading.speed ? level(reading.speed.value) : null;
  const direction = reading.direction?.value ?? null;
  const color = reading.color?.value ?? null;
  const palette = reading.palette?.value ?? null;
  const draft: LightingDraft = {
    on: reading.lit !== "off",
    mode,
    brightness: brightness ?? 0,
    restoreBrightness: brightness && brightness > 0 ? brightness : 0,
    speed: speed ?? 0,
    direction: direction?.choice ?? "first",
    color: color
      ? { r: color.r, g: color.g, b: color.b }
      : { r: 0, g: 0, b: 0 },
    palette: palette?.position ?? 0,
  };
  const fields = fieldsFor(mode);
  const preview = fields.kind === "known" ? fields.effect.preview : null;
  // A prévia só usa parâmetros lidos. Brilho zero sem equivalência validada,
  // brilho fora do domínio e cor ou paleta não reconhecidas não são desenhados.
  let emission: Emission = { kind: "unknown" };
  if (reading.lit === "off") {
    emission = { kind: "off" };
  } else if (!known || preview === null || preview === "unavailable") {
    emission = { kind: "unavailable" };
  } else if (
    brightness !== null &&
    (brightness > 0 || reading.lit !== "unknown")
  ) {
    const gain = emissionGain(mode, brightness);
    if (preview === "spectrum")
      emission = {
        kind: "spectrum",
        gain,
        stepMs: spectrumStepMs(speed),
        reverse: reading.motionReversed,
      };
    // Com a flag de cor variável, o teclado ignora a cor lida e usa uma tabela
    // própria, que a prévia não conhece.
    const varied = !!fieldOf(mode, "color") && !!color?.flag;
    if (preview === "motion" && varied) emission = { kind: "unavailable" };
    else if (preview === "motion" && (color || !fieldOf(mode, "color")))
      emission = motionFor(
        mode,
        draft.color,
        gain,
        level(reading.motionSpeed),
        reading.motionReversed,
      ) ?? { kind: "unavailable" };
    if (preview === "solid" && color)
      emission = { kind: "uniform", color: draft.color, gain };
    if (preview === "palette" && palette && palette.position !== null)
      emission = { kind: "palette", position: palette.position, gain };
    // Um auxiliar anterior à cor por tecla não informa as cores.
    if (preview === "keys")
      emission = reading.keys
        ? { kind: "keys", colors: reading.keys, gain }
        : { kind: "unavailable" };
  }
  return {
    draft,
    known,
    origin: snapshot.origin,
    toggle: reading.lit,
    emission,
    /** Cores das teclas lidas; `null` fora do Customizável. */
    keys: reading.keys ?? null,
    shows: {
      brightness: brightness !== null,
      speed: reading.speed !== null && speed !== null,
      direction: direction !== null,
      color: color !== null,
      palette: palette !== null,
      perKeyEditor:
        known && fields.kind === "known" && fields.effect.perKeyEditor,
    },
    /** Valores fora do domínio documentado, exibidos em bruto. */
    raw: {
      brightness:
        reading.brightness.value.kind === "out_of_domain"
          ? reading.brightness.value.raw
          : null,
      speed:
        reading.speed?.value.kind === "out_of_domain"
          ? reading.speed.value.raw
          : null,
      direction: direction && direction.choice === null ? direction.raw : null,
      palette: palette && palette.position === null ? palette.raw : null,
    },
    /** Campos cuja leitura ainda não foi confirmada para este efeito. */
    unconfirmed: {
      brightness: reading.brightness.read === "unconfirmed",
      speed: reading.speed?.read === "unconfirmed",
      direction: reading.direction?.read === "unconfirmed",
    },
  };
}

const failures = {
  timeout: "O teclado não respondeu a tempo.",
  disconnected: "Teclado desconectado durante a leitura.",
  permission_denied: "Sem permissão para ler a iluminação.",
  invalid_response: "Resposta inesperada do teclado. Nenhum valor exibido.",
  device_status: "Resposta inesperada do teclado. Nenhum valor exibido.",
  unknown_slot: "Slot ativo desconhecido. Nenhum valor exibido.",
  stale: "A conexão mudou durante a leitura.",
  busy: "Outro programa está usando a interface de iluminação.",
  io: "Falha de comunicação com o teclado.",
} as const satisfies Record<VataReadFailure, Text>;

const verdicts = {
  compatible: null,
  inconclusive: "Identificação inconclusiva. Leitura bloqueada.",
  incompatible_revision: "Revisão USB incompatível. Leitura bloqueada.",
  incompatible_interface: "Interface USB incompatível. Leitura bloqueada.",
  incompatible_descriptor: "Descritor HID incompatível. Leitura bloqueada.",
  disconnected: "Dispositivo indisponível.",
  access_unavailable:
    "Sem permissão para ler a iluminação. Acesso físico aguarda aprovação.",
  ambiguous:
    "Deixe apenas um teclado compatível conectado para liberar a leitura.",
} as const satisfies Record<VataIdentity["verdict"], Text | null>;

/**
 * Mensagem da leitura física e se cabe "Ler novamente". `null` quando há
 * leitura confirmada da unidade real, sem nada a avisar.
 */
export function readStatus(
  state: VataState | null,
): { text: Text; retry: boolean; notSent?: boolean } | null {
  if (!state) {
    return {
      text: "Leitura da iluminação desativada nesta versão.",
      retry: false,
    };
  }
  const read = state.read;
  switch (read.kind) {
    case "disabled":
      return {
        text: "Leitura da iluminação desativada nesta versão.",
        retry: false,
      };
    case "blocked":
      return {
        text: verdicts[state.identity.verdict] ?? "Dispositivo indisponível.",
        retry: false,
      };
    case "safety_unavailable":
      return {
        text: "Leitura bloqueada por segurança.",
        retry: true,
      };
    case "in_use":
      return {
        text: "Outra instância do Alloy Engine está usando o teclado.",
        retry: true,
      };
    case "idle":
      return { text: "A iluminação ainda não foi lida.", retry: true };
    case "reading":
      return { text: "Lendo…", retry: false };
    case "failed":
      return { text: failures[read.reason], retry: true };
    case "refused":
      return { ...refusal(read.reason), retry: true };
    case "quarantined":
      return {
        text: "Alteração sem confirmação. Reconecte o teclado para ler ou alterar a iluminação.",
        retry: false,
      };
    case "confirmed":
      return read.snapshot.origin === "bench_fixture"
        ? {
            text: "Leitura simulada com dados de bancada.",
            retry: true,
          }
        : null;
  }
}

const refusals = {
  unreadable: "Falha ao ler o estado do teclado.",
  stale: "O estado mudou. A iluminação será lida novamente.",
  slot: "Alteração disponível apenas no perfil 1.",
  unknown_effect: "Alterações não validadas para o efeito atual.",
  not_permitted: "Alteração indisponível para este efeito.",
  out_of_domain: "Valor indisponível para este efeito.",
  no_change: "O teclado já usa esse valor.",
  color_flag: "Alterações não validadas para este modo de cor.",
  identity: "O teclado não corresponde à unidade validada.",
  unavailable: "Dispositivo indisponível.",
  ambiguous: "Há mais de um teclado compatível conectado.",
  busy: "Outra operação está usando o teclado.",
  rate_limited: "Limite de alterações atingido. Aguarde um instante.",
  no_session: "É preciso uma sessão local ativa.",
  environment: "O auxiliar de acesso recusou o ambiente de execução.",
  usage: "Pedido inválido para o auxiliar de acesso.",
  no_restore: "Sem brilho anterior confirmado. Escolha um nível.",
  lighting_off: "Ligue a iluminação para alterar.",
  safety_unavailable: "Verificação de segurança indisponível.",
  in_use: "Outra instância do Alloy Engine está usando o teclado.",
  quarantined: "Alteração anterior sem confirmação. Reconecte o teclado.",
  record: "Falha ao gravar o registro de segurança.",
  helper_unavailable: "Auxiliar de acesso ao teclado não instalado.",
  pending: "Outra alteração está em andamento.",
} as const satisfies Record<VataWriteRefusal, Text>;

function refusal(reason: VataWriteRefusal) {
  return {
    text: refusals[reason],
    notSent: reason !== "no_restore" && reason !== "quarantined",
  };
}

const faults = {
  transport: "Falha de comunicação durante a alteração.",
  response: "Resposta inesperada durante a alteração.",
  device_status: "O teclado recusou parte da alteração.",
  readback: "Falha ao reler o teclado após a alteração.",
  mismatch: "A leitura difere do ajuste solicitado.",
  interrupted: "Alteração interrompida.",
} as const satisfies Record<VataWriteFault, Text>;

/** O que a tela pode alterar no teclado sobre a leitura confirmada atual. */
export type WriteView = {
  /** Este processo tem a capacidade de escrita (Dev, auxiliar ou simulação). */
  enabled: boolean;
  pending: VataIntent | null;
  /** Efeitos com seleção validada; `null`: seletor indisponível. */
  effects: readonly number[] | null;
  brightness: readonly number[];
  speed: readonly number[];
  direction: boolean;
  color: boolean;
  palette: boolean;
  /** Cor por tecla. */
  keys: boolean;
  /** Intenção do interruptor; `null` quando indisponível. */
  toggle: VataIntent | null;
  /**
   * Apagada e religável (`locked` do núcleo): só o interruptor altera o
   * teclado; os parâmetros ficam visíveis e desabilitados. Sem referência, o
   * núcleo não bloqueia e o brilho escolhe um nível positivo.
   */
  dark: boolean;
  /** Brilho que o interruptor restaura, exibido enquanto apagado. */
  restore: number | null;
  /** Apagada sem referência para religar: o brilho escolhe um nível (REF-039). */
  choosing: boolean;
};

export function writeView(state: VataState | null): WriteView {
  const write = state?.write;
  const access = write?.access ?? null;
  const toggle = access?.toggle ?? null;
  return {
    enabled: !!write?.enabled,
    pending: write?.pending ?? null,
    effects: access ? access.effects : null,
    brightness: access?.brightness ?? [],
    speed: access?.speed ?? [],
    direction: !!access?.direction,
    color: !!access?.color,
    palette: !!access?.palette,
    keys: !!access?.keys,
    toggle: !toggle
      ? null
      : toggle.lit
        ? { kind: "lighting", on: false }
        : toggle.restore !== null
          ? { kind: "lighting", on: true }
          : null,
    dark: !!access?.locked,
    restore: toggle && !toggle.lit ? toggle.restore : null,
    choosing: !!toggle && !toggle.lit && toggle.restore === null,
  };
}

/** Situação da última alteração e da pendente. */
export function writeStatus(state: VataState | null): {
  text: Text;
  notSent?: boolean;
  tone: "pending" | "confirmed" | "refused" | "failed";
} | null {
  const write = state?.write;
  if (!write?.enabled) return null;
  if (write.pending) {
    // A barra das cores já diz que grava.
    if (write.pending.kind === "keys") return null;
    return { text: "Aplicando…", tone: "pending" };
  }
  const last = write.last;
  if (!last) return null;
  const simulated =
    state?.read.kind === "confirmed" &&
    state.read.snapshot.origin === "bench_fixture";
  switch (last.kind) {
    case "confirmed":
      if (!simulated) return null;
      return {
        text: "Alteração simulada. O teclado não foi alterado.",
        tone: "confirmed",
      };
    case "refused":
      return { ...refusal(last.reason), tone: "refused" };
    case "unconfirmed":
      return { text: faults[last.fault], tone: "failed" };
  }
}

/**
 * Estado da identificação exibido em Configurações; `null` quando não há o
 * que informar. Não explica de onde vêm os dados (REF-044).
 */
export function identitySummary(identity: VataIdentity | null): Text | null {
  if (!identity) return null;
  switch (identity.verdict) {
    case "compatible":
    case "access_unavailable":
      return null;
    case "ambiguous":
      return "Não foi possível distinguir os teclados conectados.";
    case "disconnected":
      return "Dados da última conexão verificada.";
    default:
      return "Identificação inconclusiva ou incompatível.";
  }
}

export type IdentificationRow = {
  title: Text;
  /** `null` quando o dado não foi observado. */
  value: string | null;
  source: "catalog" | "inventory" | "device" | "unavailable";
};

/**
 * Identificação em Configurações. Fabricante, modelo e layout vêm do catálogo
 * do Alloy; a conexão, do inventário. ID USB, revisão e porta vêm dos
 * metadados USB observados (07.3); sem eles, ID e revisão ficam indisponíveis
 * e a porta é omitida.
 */
export function identificationRows(
  device: Pick<DeviceSnapshot, "transport">,
  identity: VataIdentity | null = null,
): IdentificationRow[] {
  const observed = (
    value: string | null | undefined,
  ): IdentificationRow["source"] => (value ? "device" : "unavailable");
  const catalog = deviceCatalog.redragon_vata_pro_abnt2;
  const rows: IdentificationRow[] = [
    { title: "Fabricante", value: catalog.manufacturer, source: "catalog" },
    { title: "Modelo", value: catalog.model, source: "catalog" },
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
    {
      title: "ID USB",
      value: identity?.usbId ?? null,
      source: observed(identity?.usbId),
    },
    {
      title: "Revisão USB",
      value: identity?.revision ?? null,
      source: observed(identity?.revision),
    },
  ];
  if (identity?.port) {
    rows.push({ title: "Porta USB", value: identity.port, source: "device" });
  }
  return rows;
}
