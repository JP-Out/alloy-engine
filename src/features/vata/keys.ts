/**
 * Cor por tecla do Customizável (REF-082): escolha das teclas e rascunho das
 * cores. As cores são o texto do contrato, `rrggbb` por tecla na ordem de
 * `VATA_KEYBOARD_GEOMETRY`. Nada aqui fala com o teclado.
 */
import {
  VATA_KEYBOARD_GEOMETRY,
  type KeyboardGeometry,
} from "../../lib/contracts.ts";
import type { Text } from "../../lib/i18n.ts";

const DIGITS = 6;
/** Tecla sem luz. */
export const NO_LIGHT = "000000";

const order: ReadonlyMap<string, number> = new Map(
  VATA_KEYBOARD_GEOMETRY.keys.map((key, index) => [key.id, index]),
);

/** A tecla existe no VATA. Outros layouts da prévia têm teclas que ele não tem. */
export const hasColor = (id: string) => order.has(id);

/** Cor da tecla (`rrggbb`), ou `null` se ela não existe no VATA. */
export function keyColor(colors: string, id: string) {
  const index = order.get(id);
  return index === undefined
    ? null
    : colors.slice(index * DIGITS, (index + 1) * DIGITS);
}

const split = (colors: string) => colors.match(/.{6}/g) ?? [];

export function paintKeys(
  colors: string,
  ids: ReadonlySet<string>,
  color: string,
) {
  const next = split(colors);
  for (const id of ids) {
    const index = order.get(id);
    if (index !== undefined) next[index] = color;
  }
  return next.join("");
}

/** Quantas teclas têm cor diferente. */
export function changedKeys(from: string, to: string) {
  const before = split(from);
  return split(to).filter((color, index) => color !== before[index]).length;
}

const SWATCHES = 8;

/**
 * Cores em uso, sem as teclas apagadas. As do teclado vêm primeiro, da mais
 * usada à menos usada, e as novas entram no fim: aplicar uma cor não troca as
 * amostras de lugar.
 */
export function colorsInUse(base: string, colors: string) {
  const byUse = (palette: string) => {
    const count = new Map<string, number>();
    for (const color of split(palette))
      count.set(color, (count.get(color) ?? 0) + 1);
    return [...count].sort((a, b) => b[1] - a[1]).map(([color]) => color);
  };
  const used = byUse(colors);
  const known = byUse(base).filter((color) => used.includes(color));
  return [...new Set([...known, ...used])]
    .filter((color) => color !== NO_LIGHT)
    .slice(0, SWATCHES);
}

/** Cores distintas das teclas escolhidas, na ordem do teclado. */
export function selectedColors(colors: string, ids: ReadonlySet<string>) {
  return [
    ...new Set(
      VATA_KEYBOARD_GEOMETRY.keys.flatMap(({ id }) =>
        ids.has(id) ? (keyColor(colors, id) ?? []) : [],
      ),
    ),
  ];
}

const wasd = new Set(["w", "a", "s", "d"].map((key) => `key.letra_${key}`));

const groups: ReadonlyArray<{ label: Text; has: (id: string) => boolean }> = [
  { label: "Todas", has: () => true },
  {
    label: "Letras",
    has: (id) => id.startsWith("key.letra_") || id === "key.c_cedilla",
  },
  { label: "Números", has: (id) => id.startsWith("key.numero_") },
  { label: "WASD", has: (id) => wasd.has(id) },
  { label: "Setas", has: (id) => id.startsWith("key.arrow_") },
  { label: "F1–F12", has: (id) => /^key\.f\d+$/.test(id) },
  { label: "Numérico", has: (id) => id.startsWith("key.num_") },
];

/** Grupos da barra "Selecionar" que têm teclas no layout desenhado. */
export function keyGroups(geometry: KeyboardGeometry) {
  const ids = geometry.keys.map(({ id }) => id).filter(hasColor);
  return groups
    .map(({ label, has }) => ({ label, ids: new Set(ids.filter(has)) }))
    .filter((group) => group.ids.size > 0);
}

export const sameKeys = (a: ReadonlySet<string>, b: ReadonlySet<string>) =>
  a.size === b.size && [...a].every((id) => b.has(id));

/** Soma ou tira uma tecla da escolha. */
export function toggleKey(ids: ReadonlySet<string>, id: string) {
  const next = new Set(ids);
  if (!next.delete(id)) next.add(id);
  return next;
}

/** Área do arraste, em pixels da geometria. */
export interface Area {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Centro de cada tecla que o VATA tem. */
const boxes = new WeakMap<
  KeyboardGeometry,
  { id: string; x: number; y: number }[]
>();
function centers(geometry: KeyboardGeometry) {
  const known = boxes.get(geometry);
  if (known) return known;
  const made = geometry.keys.flatMap(({ id, rects }) => {
    if (!hasColor(id)) return [];
    const left = Math.min(...rects.map((rect) => rect.x));
    const right = Math.max(...rects.map((rect) => rect.x + rect.w));
    const top = Math.min(...rects.map((rect) => rect.y));
    const bottom = Math.max(...rects.map((rect) => rect.y + rect.h));
    return [{ id, x: (left + right) / 2, y: (top + bottom) / 2 }];
  });
  boxes.set(geometry, made);
  return made;
}

/** Teclas com o centro dentro da área. */
export function keysInArea(geometry: KeyboardGeometry, area: Area) {
  return new Set(
    centers(geometry)
      .filter(
        ({ x, y }) =>
          x >= area.x &&
          x <= area.x + area.w &&
          y >= area.y &&
          y <= area.y + area.h,
      )
      .map(({ id }) => id),
  );
}

/** Metade do vão entre as teclas: um clique ali ainda é da tecla. */
const NEAR = 2;

/** Tecla sob o ponto. */
export function keyAt(geometry: KeyboardGeometry, x: number, y: number) {
  return (
    geometry.keys.find(
      ({ id, rects }) =>
        hasColor(id) &&
        rects.some(
          (rect) =>
            x >= rect.x - NEAR &&
            x <= rect.x + rect.w + NEAR &&
            y >= rect.y - NEAR &&
            y <= rect.y + rect.h + NEAR,
        ),
    )?.id ?? null
  );
}

const arrows: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/**
 * Tecla vizinha na direção da seta, para escolher teclas pelo teclado. `null`
 * se a tecla apertada não move; sem vizinha, fica na mesma.
 */
export function neighborKey(
  geometry: KeyboardGeometry,
  from: string | null,
  pressed: string,
) {
  const direction = arrows[pressed];
  if (!direction) return null;
  const keys = centers(geometry);
  const current = keys.find(({ id }) => id === from);
  if (!current) return keys[0]?.id ?? null;
  const [dx, dy] = direction;
  let best = { id: current.id, cost: Number.POSITIVE_INFINITY };
  for (const key of keys) {
    const x = key.x - current.x;
    const y = key.y - current.y;
    const ahead = x * dx + y * dy;
    if (ahead <= NEAR) continue;
    // O desvio lateral pesa mais: a seta segue a fileira ou a coluna.
    const cost = ahead + 3 * Math.abs(x * dy + y * dx);
    if (cost < best.cost) best = { id: key.id, cost };
  }
  return best.id;
}

/** Cores do teclado (`base`) e as escolhidas na prévia, ainda não gravadas. */
export interface KeysDraft {
  base: string;
  colors: string;
  /** Cores antes de cada mudança, da mais antiga à mais nova. */
  past: readonly string[];
  /** A última gravação não foi confirmada e ainda há cores por gravar. */
  failed: boolean;
}

export const keysDraft = (base: string): KeysDraft => ({
  base,
  colors: base,
  past: [],
  failed: false,
});

/**
 * Junta uma leitura nova ao rascunho: as teclas ainda por gravar ficam com a cor
 * escolhida, e as demais, com a lida. Depois de uma gravação confirmada, nada
 * sobra por gravar.
 */
export function rebase(draft: KeysDraft | null, read: string): KeysDraft {
  if (!draft) return keysDraft(read);
  if (draft.base === read) return draft;
  const before = split(draft.base);
  const chosen = split(draft.colors);
  const colors = split(read)
    .map((color, index) =>
      chosen[index] === before[index] ? color : (chosen[index] ?? color),
    )
    .join("");
  return {
    base: read,
    colors,
    past: [],
    failed: draft.failed && colors !== read,
  };
}

const PAST = 50;

export function withColors(draft: KeysDraft, colors: string): KeysDraft {
  if (colors === draft.colors) return draft;
  return {
    ...draft,
    colors,
    past: [...draft.past, draft.colors].slice(-PAST),
    failed: draft.failed && colors !== draft.base,
  };
}

export function undoColors(draft: KeysDraft): KeysDraft {
  const colors = draft.past.at(-1);
  return colors === undefined
    ? draft
    : {
        ...draft,
        colors,
        past: draft.past.slice(0, -1),
        failed: draft.failed && colors !== draft.base,
      };
}
