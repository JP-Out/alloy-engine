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
 * Brilho 0 apaga a iluminação só onde isso foi observado nesta unidade
 * (Spectrum e Sólido). A regra vem do catálogo do núcleo (`zeroTurnsOff`); nos
 * demais efeitos o zero é só um nível e a prévia não afirma que o teclado apaga.
 */
export function zeroTurnsOff(mode: number) {
  return effects.get(mode)?.zeroTurnsOff ?? false;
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
    palette: 0,
  };
  const fields = fieldsFor(mode);
  const preview = fields.kind === "known" ? fields.effect.preview : null;
  // A prévia só usa parâmetros lidos. Brilho zero sem equivalência validada,
  // brilho fora do domínio, cor não lida ou paleta (não lida) não são desenhados.
  const emission: Emission =
    reading.lit === "off"
      ? { kind: "off" }
      : brightness === null || (brightness === 0 && reading.lit === "unknown")
        ? { kind: "unknown" }
        : !known
          ? { kind: "unavailable" }
          : preview === "spectrum"
            ? { kind: "spectrum" }
            : preview === "solid" && color
              ? { kind: "uniform", color: draft.color }
              : { kind: "unavailable" };
  return {
    draft,
    known,
    origin: snapshot.origin,
    toggle: reading.lit,
    emission,
    shows: {
      brightness: brightness !== null,
      speed: reading.speed !== null && speed !== null,
      direction: direction !== null,
      color: color !== null,
      palette: false,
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
  timeout: "O teclado não respondeu à leitura.",
  disconnected: "O teclado foi desconectado durante a leitura.",
  permission_denied: "Sem permissão de acesso à interface de iluminação.",
  invalid_response: "Resposta inesperada do teclado. Nenhum valor foi exibido.",
  device_status: "Resposta inesperada do teclado. Nenhum valor foi exibido.",
  unknown_slot: "Slot ativo desconhecido. Nenhum valor foi exibido.",
  stale: "A conexão mudou durante a leitura.",
  busy: "Outro programa está usando a interface de iluminação.",
  io: "Falha de comunicação com o teclado.",
} as const satisfies Record<VataReadFailure, Text>;

const verdicts = {
  compatible: null,
  inconclusive: "Identificação inconclusiva. A leitura não é permitida.",
  incompatible_revision:
    "Revisão USB incompatível com a unidade validada. A leitura não é permitida.",
  incompatible_interface:
    "Interface USB incompatível com a unidade validada. A leitura não é permitida.",
  incompatible_descriptor:
    "Descritor HID incompatível com a unidade validada. A leitura não é permitida.",
  disconnected: "Dispositivo indisponível.",
  access_unavailable:
    "Sem permissão de acesso à interface de iluminação. A leitura física aguarda aprovação.",
  ambiguous:
    "Mais de uma unidade compatível conectada. A leitura fica suspensa até restar uma.",
} as const satisfies Record<VataIdentity["verdict"], Text | null>;

/**
 * Mensagem da leitura física e se cabe "Ler novamente". `null` quando há
 * leitura confirmada da unidade real, sem nada a avisar.
 */
export function readStatus(
  state: VataState | null,
): { text: Text; retry: boolean } | null {
  if (!state) {
    return {
      text: "Leitura da iluminação não habilitada nesta versão.",
      retry: false,
    };
  }
  const read = state.read;
  switch (read.kind) {
    case "disabled":
      return {
        text: "Leitura da iluminação não habilitada nesta versão.",
        retry: false,
      };
    case "blocked":
      return {
        text: verdicts[state.identity.verdict] ?? "Dispositivo indisponível.",
        retry: false,
      };
    case "safety_unavailable":
      return {
        text: "Segurança física indisponível. A leitura foi recusada.",
        retry: true,
      };
    case "in_use":
      return {
        text: "O teclado está em uso por outra instância do Alloy Engine.",
        retry: true,
      };
    case "idle":
      return { text: "Iluminação ainda não lida.", retry: true };
    case "reading":
      return { text: "Lendo a iluminação…", retry: false };
    case "failed":
      return { text: failures[read.reason], retry: true };
    case "refused":
      return { text: refusals[read.reason], retry: true };
    case "quarantined":
      return {
        text: "Uma alteração não foi confirmada. Leitura e alteração ficam bloqueadas até reconectar o teclado.",
        retry: false,
      };
    case "confirmed":
      return read.snapshot.origin === "bench_fixture"
        ? {
            text: "Leitura simulada com a evidência de bancada (Dev). Não é o estado do teclado.",
            retry: true,
          }
        : null;
  }
}

const refusals = {
  unreadable: "O estado atual do teclado não pôde ser lido. Nada foi enviado.",
  stale:
    "O teclado mudou desde a última leitura. Nada foi enviado; a iluminação será lida novamente.",
  slot: "Alteração disponível só no perfil 1 do teclado. Nada foi enviado.",
  unknown_effect: "Efeito atual sem evidência de alteração. Nada foi enviado.",
  not_permitted: "Alteração não liberada para este efeito. Nada foi enviado.",
  out_of_domain: "Valor não liberado para este efeito. Nada foi enviado.",
  no_change: "O teclado já está com esse valor. Nada foi enviado.",
  color_flag: "Modo de cor sem evidência de alteração. Nada foi enviado.",
  identity:
    "A unidade não corresponde à identidade validada. Nada foi enviado.",
  unavailable: "Dispositivo indisponível. Nada foi enviado.",
  ambiguous: "Mais de uma unidade compatível conectada. Nada foi enviado.",
  busy: "Outra operação está usando o teclado. Nada foi enviado.",
  rate_limited:
    "Limite de alterações atingido. Aguarde alguns instantes. Nada foi enviado.",
  no_session:
    "O acesso ao teclado exige uma sessão local ativa. Nada foi enviado.",
  environment:
    "O auxiliar de acesso recusou o ambiente de execução. Nada foi enviado.",
  usage: "Pedido inválido para o auxiliar de acesso. Nada foi enviado.",
  no_restore:
    "Sem brilho anterior confirmado para religar. Escolha um nível de brilho.",
  lighting_off:
    "A iluminação está desligada. Religue para alterar. Nada foi enviado.",
  safety_unavailable: "Segurança física indisponível. Nada foi enviado.",
  in_use:
    "O teclado está em uso por outra instância do Alloy Engine. Nada foi enviado.",
  quarantined:
    "Uma alteração anterior não foi confirmada. Reconecte o teclado para continuar.",
  record:
    "O registro de segurança da alteração não pôde ser gravado. Nada foi enviado.",
  helper_unavailable:
    "O auxiliar de acesso ao teclado não está instalado. Nada foi enviado.",
  pending: "Outra alteração ainda está em andamento. Nada foi enviado.",
} as const satisfies Record<VataWriteRefusal, Text>;

const faults = {
  transport: "Falha de comunicação durante a alteração.",
  response: "Resposta inesperada do teclado durante a alteração.",
  device_status: "O teclado recusou parte da alteração.",
  readback: "A releitura após a alteração falhou.",
  mismatch: "A releitura não corresponde à alteração pedida.",
  interrupted: "A alteração foi interrompida.",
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
  color: boolean;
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
    color: !!access?.color,
    toggle: !toggle
      ? null
      : toggle.lit
        ? { kind: "lighting", on: false }
        : toggle.restore !== null
          ? { kind: "lighting", on: true }
          : null,
    dark: !!access?.locked,
    restore: toggle && !toggle.lit ? toggle.restore : null,
  };
}

/**
 * Os níveis precisam de aviso quando a evidência deixa lacunas: uma faixa
 * contínua a partir de 0 (brilho 0–5 do Spectrum) dispensa a nota.
 */
export function levelsNeedNote(levels: readonly number[]) {
  return levels.length > 0 && !levels.every((level, index) => level === index);
}

/**
 * Nível liberado mais próximo no sentido do gesto: o controle nunca oferece
 * um valor sem evidência para o efeito. Sem níveis, devolve `from`.
 */
export function snapLevel(
  value: number,
  from: number,
  allowed: readonly number[],
): number {
  if (allowed.length === 0) return from;
  const sorted = [...allowed].sort((a, b) => a - b);
  if (value < from) {
    const lower = sorted.filter((level) => level <= value).pop();
    if (lower !== undefined) return lower;
  } else if (value > from) {
    const upper = sorted.find((level) => level >= value);
    if (upper !== undefined) return upper;
  }
  return sorted.reduce((best, level) =>
    Math.abs(level - value) < Math.abs(best - value) ? level : best,
  );
}

/** Situação da última alteração e da pendente. */
export function writeStatus(
  state: VataState | null,
): { text: Text; tone: "pending" | "confirmed" | "refused" | "failed" } | null {
  const write = state?.write;
  if (!write?.enabled) return null;
  if (write.pending) {
    return { text: "Aplicando a alteração no teclado…", tone: "pending" };
  }
  const last = write.last;
  if (!last) return null;
  const simulated =
    state?.read.kind === "confirmed" &&
    state.read.snapshot.origin === "bench_fixture";
  switch (last.kind) {
    case "confirmed":
      return {
        text: simulated
          ? "Alteração simulada e confirmada pelo transporte falso (Dev). O teclado não foi alterado."
          : "Alteração confirmada pela releitura do teclado.",
        tone: "confirmed",
      };
    case "refused":
      return { text: refusals[last.reason], tone: "refused" };
    case "unconfirmed":
      return { text: faults[last.fault], tone: "failed" };
  }
}

/** Resumo da verificação de identidade exibido em Configurações. */
export function identitySummary(identity: VataIdentity | null): Text {
  if (!identity) {
    return "Fabricante, modelo e layout vêm do catálogo do Alloy. ID e revisão USB só aparecem quando lidos do dispositivo.";
  }
  switch (identity.verdict) {
    case "compatible":
    case "access_unavailable":
      return "Unidade verificada pela revisão USB, pela interface 01 e pelo descritor da coleção de fabricante ff1c:0092.";
    case "ambiguous":
      return "Mais de uma unidade compatível conectada, sem atributo que as distinga.";
    case "disconnected":
      return "Dados da última conexão verificada.";
    default:
      return "Identificação inconclusiva ou incompatível com a unidade validada.";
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
  const rows: IdentificationRow[] = [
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
