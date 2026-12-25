/**
 * Movimento dos efeitos do VATA PRO na prévia (REF-042).
 *
 * É um modelo próprio, em passos, que imita o que o firmware 0105 calcula para
 * cada efeito. O ritmo em segundos é
 * estimado: vem da volta cronometrada no Spectrum. Nada aqui acompanha a fase em
 * que o teclado está, e os sorteios são locais, não os do teclado.
 */
import type { KeyboardGeometry } from "../../lib/contracts.ts";

/** Lugar da tecla na grade do teclado: colunas de 1u e fileiras de 0 a 5. */
export interface Cell {
  col: number;
  row: number;
}

/** Tecla apertada, ou a de exemplo, e o passo em que isso aconteceu. */
export interface Pulse extends Cell {
  step: number;
}

interface Timing {
  /** Tiques do firmware por passo na velocidade mais rápida. */
  ticks: number;
  /** Tiques a mais por nível abaixo do mais rápido. 0: ritmo fixo. */
  slower: number;
  /** Passo mostrado quando a prévia está parada. */
  still: number;
}

export type Motion = Timing &
  (
    | {
        /** Claridade de 0 a 1, na cor escolhida. */
        kind: "level";
        at: (cell: Cell, step: number, key: number) => number;
      }
    | {
        /** Matiz em graus; o efeito não usa a cor escolhida. */
        kind: "hue";
        at: (cell: Cell, step: number, key: number) => number;
      }
    | {
        /** Passos entre a tecla apertada e a chegada da luz; `null`: não chega. */
        kind: "press";
        delay: (cell: Cell, pulse: Cell) => number | null;
      }
  );

/** Distância entre duas teclas vizinhas, em pixels de referência. */
const PITCH = 36;
/** Início do bloco à direita das letras, em colunas. */
const SIDE_BLOCK = 15.25;
/** Quanto cada fileira das letras anda para a esquerda em relação à grade. */
const STAGGER = [1, 1, 0.5, 0.25, -0.25, 0];

export function cellsOf(geometry: KeyboardGeometry): Cell[] {
  return geometry.keys.map((key) => {
    // O Enter em L e o do bloco numérico contam pela base, como no teclado.
    const rect = key.rects[key.rects.length - 1] ?? { x: 0, y: 0, w: 0, h: 0 };
    const below = geometry.height - (rect.y + rect.h);
    const row = Math.max(0, 5 - Math.round(below / PITCH));
    const x = (rect.x + rect.w / 2) / PITCH - 0.5;
    const shift = x < SIDE_BLOCK ? (STAGGER[row] ?? 0) : 0.5;
    return { col: x + shift, row };
  });
}

const mod = (value: number, size: number) => ((value % size) + size) % size;
/** 1 nos múltiplos inteiros e 0 no meio do caminho, em linha reta. */
const triangle = (turns: number) => Math.abs(1 - 2 * mod(turns, 1));
/** Sorteio repetível entre 0 e 1. */
const random = (seed: number) =>
  mod(Math.sin(seed * 127.1 + 311.7) * 43758.5453, 1);

/** Passos que uma tecla leva para apagar. */
const FADE = 57;
export const fade = (age: number) =>
  age < 0 ? 0 : Math.max(0, 1 - age / FADE);

/** Depois disto, nem o anel mais lento ainda alcança uma tecla. */
export const PRESS_STEPS = FADE + 7 * 30;

/** Uma volta completa das cores. */
const HUE_STEPS = 192;
const turn = (step: number) => (step * 360) / HUE_STEPS;

/** Centro do teclado, entre as letras. */
const MIDDLE = 9;
/** Centro dos efeitos que giram ou se abrem junto do O. */
const HUB: Cell = { col: 11, row: 2 };
const rounded = (value: number) => Math.round(Math.abs(value));
const steps = (from: Cell, to: Cell) =>
  rounded(from.col - to.col) + rounded(from.row - to.row);

/** Ondas de Lâmina Veloz: atraso de cada fileira, em colunas. */
const BLADE = [1, 1, 0, 5, 1, 2];
const TORNADO_UNIT = 12.8;
/** Passagem Dupla: colunas percorridas em cada sentido e passos por coluna. */
const SWEEP = 27;
const SWEEP_PACE = 4.5;
const RAIN_CYCLE = 180;
const BLOOM_CYCLE = 144;

/** Recarregar: rastros dos cantos, giro, uma tecla só e o anel que se abre. */
const RECHARGE = { trails: 72, spin: 250, flash: 308, cycle: 445 };

function recharge(cell: Cell, total: number) {
  const step = mod(total, RECHARGE.cycle);
  const corner = Math.min(
    5 * (Math.max(0, cell.col - 2) + 4 * cell.row),
    5 * (Math.max(0, 22 - cell.col) + 4 * (5 - cell.row)),
  );
  const trail = corner <= RECHARGE.trails ? fade(step - corner) : 0;
  const x = (cell.col - 11) / 2;
  const y = (cell.row - 2.5) / 1.5;
  const radius = Math.hypot(x, y);
  let spin = 0;
  if (step > RECHARGE.trails && radius > 0.4 && radius < 1.5) {
    // Dois braços opostos, no sentido do relógio.
    const behind = mod(step / 55 - Math.atan2(y, x) / Math.PI, 1);
    const ending = fade(Math.max(0, step - RECHARGE.spin));
    spin = fade(behind * 55) * ending;
  }
  const ring = fade(step - RECHARGE.flash - 5 * steps(cell, HUB));
  return Math.max(trail, spin, ring);
}

/**
 * Efeitos em movimento, por identificador. Surmount (17) tem modelo próprio
 * (`surmount.ts`) e Customizável (20) espera a leitura da cor de cada tecla.
 */
export const MOTIONS: Readonly<Record<number, Motion>> = {
  // Corredor: uma onda larga que não chega a apagar.
  1: {
    kind: "level",
    ticks: 13,
    slower: 5,
    still: 0,
    at: ({ col }, step) => 0.32 + 0.68 * triangle((col + step / 3) / 32),
  },
  // A Nuvem: uma faixa que atravessa o teclado e volta pelo outro lado.
  2: {
    kind: "level",
    ticks: 5,
    slower: 5,
    still: 140,
    at: ({ col }, step) => {
      const away = mod(col + step / 10, 24);
      return Math.max(0, 1 - Math.min(away, 24 - away) / 5);
    },
  },
  // Lâmina Veloz: ondas estreitas. As três fileiras de cima vão para a direita
  // e as três de baixo voltam para a esquerda.
  3: {
    kind: "level",
    ticks: 5,
    slower: 5,
    still: 0,
    at: ({ col, row }, step) => {
      const wave = (row < 3 ? col : -col) + (BLADE[row] ?? 0);
      return 0.3 + 0.7 * triangle((wave - step / 5) / 19.2);
    },
  },
  // Respiração: o teclado inteiro junto, sem parar no escuro.
  5: {
    kind: "level",
    ticks: 15,
    slower: 10,
    still: 0,
    at: (_, step) => 0.08 + 0.92 * triangle(step / 128),
  },
  // Reativo: só a tecla apertada.
  7: {
    kind: "press",
    ticks: 10,
    slower: 5,
    still: 0,
    delay: (cell, pulse) => (steps(cell, pulse) === 0 ? 0 : null),
  },
  // Ondular: um anel que sai da tecla apertada.
  8: {
    kind: "press",
    ticks: 1,
    slower: 1,
    still: 26,
    delay: (cell, pulse) => 7 * steps(cell, pulse),
  },
  // Reativo (horizontal): da tecla apertada para os dois lados da fileira.
  9: {
    kind: "press",
    ticks: 1,
    slower: 1,
    still: 26,
    delay: (cell, pulse) =>
      cell.row === pulse.row ? 6 * rounded(cell.col - pulse.col) : null,
  },
  // Florescer Gélido: teclas sorteadas, cada uma no seu tempo.
  10: {
    kind: "level",
    ticks: 10,
    slower: 5,
    still: 0,
    at: (_, step, key) => {
      const own = step + random(key) * BLOOM_CYCLE;
      const start = random(key + 200 * Math.floor(own / BLOOM_CYCLE) + 7);
      return fade(mod(own, BLOOM_CYCLE) - start * (BLOOM_CYCLE - FADE));
    },
  },
  // Rainbow: cada tecla numa cor, todas andando juntas pelo espectro.
  11: {
    kind: "hue",
    ticks: 25,
    slower: 5,
    still: 0,
    at: (_, step, key) => random(key) * 360 + turn(step),
  },
  // Corrida das Sombras: uma cor por fileira, subindo.
  12: {
    kind: "hue",
    ticks: 10,
    slower: 5,
    still: 0,
    at: ({ row }, step) => 60 * row + turn(step),
  },
  // Tornado: um ponto sobe e desce no meio e abre losangos para os lados.
  13: {
    kind: "level",
    ticks: 4,
    slower: 2,
    still: 40,
    at: ({ col, row }, step) => {
      const side = rounded(col - MIDDLE);
      const age = (start: number) =>
        mod(step / TORNADO_UNIT - start - side, 12);
      return fade(Math.min(age(6 - row), age(6 + row)) * TORNADO_UNIT);
    },
  },
  14: {
    kind: "level",
    ticks: 4,
    slower: 2,
    still: 40,
    at: recharge,
  },
  // A Matrix: pingos que descem pelas colunas, cada uma no seu ritmo.
  15: {
    kind: "level",
    ticks: 5,
    slower: 4,
    still: 0,
    at: ({ col, row }, step) => {
      const column = Math.round(col);
      const pace = 10 * (1 + Math.floor(random(column + 40) * 3));
      const age = mod(
        step + random(column) * RAIN_CYCLE - row * pace,
        RAIN_CYCLE,
      );
      return age < 10 ? age / 10 : fade(age - 10);
    },
  },
  // Passagem Dupla: uma faixa com rastro que vai e volta.
  16: {
    kind: "level",
    ticks: 18,
    slower: 0,
    still: 60,
    at: ({ col, row }, step) => {
      const at = step / SWEEP_PACE;
      const going = mod(at - (col + row), 2 * SWEEP);
      const coming = mod(at + (col + row), 2 * SWEEP);
      return fade(Math.min(going, coming) * SWEEP_PACE);
    },
  },
  // Vulto do Espectro: anéis coloridos que se fecham no O.
  18: {
    kind: "hue",
    ticks: 20.2,
    slower: 0,
    still: 0,
    at: ({ col, row }, step) =>
      28 * Math.hypot(col - HUB.col, 1.5 * (row - HUB.row)) + turn(step),
  },
};

/** Tique do firmware, em ms, acertado pela volta do Spectrum no teclado. */
export const TICK_MS = 0.8875;
const FASTEST = 5;

/** Duração de um passo no nível de velocidade; `null` se ela não é conhecida. */
export function motionStepMs(motion: Motion, level: number | null) {
  if (motion.slower === 0) return motion.ticks * TICK_MS;
  return level === null || level < 0 || level > FASTEST
    ? null
    : (motion.ticks + motion.slower * (FASTEST - level)) * TICK_MS;
}

/** Claridade de uma tecla num efeito que responde às teclas. */
export function pressLevel(
  delay: (cell: Cell, pulse: Cell) => number | null,
  cell: Cell,
  step: number,
  pulses: readonly Pulse[],
) {
  let level = 0;
  for (const pulse of pulses) {
    const wait = delay(cell, pulse);
    if (wait !== null) level = Math.max(level, fade(step - pulse.step - wait));
  }
  return level;
}
