/**
 * Surmount na prévia: o teclado inteiro numa cor, que fica mais forte com a
 * digitação e volta à clara quando ela para. As cores em repouso e o reforço
 * foram vistos no teclado; o caminho entre elas e o ritmo vêm do firmware 0105
 * executado num simulador.
 */
import type { Text } from "../../lib/i18n.ts";
import type { Rgb } from "./color.ts";
import { TICK_MS } from "./motion.ts";

/** Cor da paleta e quanto de digitação leva até ela. */
type Stop = readonly [heat: number, color: Rgb];

interface Palette {
  name: Text;
  stops: readonly [Stop, ...Stop[]];
}

const rgb = (r: number, g: number, b: number): Rgb => ({ r, g, b });

/** Na ordem do byte da paleta. */
export const PALETTES = [
  {
    name: "Vermelho",
    stops: [
      [0, rgb(255, 60, 80)],
      [60, rgb(255, 60, 140)],
      [120, rgb(255, 0, 200)],
      [320, rgb(255, 0, 0)],
    ],
  },
  {
    name: "Amarelo",
    stops: [
      [0, rgb(255, 255, 40)],
      [135, rgb(255, 120, 40)],
      [175, rgb(255, 80, 0)],
    ],
  },
  {
    name: "Verde",
    stops: [
      [0, rgb(80, 255, 80)],
      [90, rgb(80, 165, 40)],
      [130, rgb(40, 125, 0)],
      [215, rgb(40, 215, 0)],
      [255, rgb(0, 255, 0)],
    ],
  },
  {
    name: "Azul",
    stops: [
      [0, rgb(0, 255, 255)],
      [207, rgb(0, 48, 255)],
      [256, rgb(48, 0, 255)],
      [304, rgb(0, 0, 255)],
    ],
  },
] as const satisfies readonly Palette[];

const stopsOf = (position: number): Palette["stops"] =>
  (PALETTES[position] ?? PALETTES[0]).stops;

const last = (stops: Palette["stops"]) => stops[stops.length - 1] ?? stops[0];

/** Cor com o teclado parado e cor com digitação rápida. */
export function paletteEnds(position: number) {
  const stops = stopsOf(position);
  return { rest: stops[0][1], strong: last(stops)[1] };
}

/** Cor da paleta para uma quantidade de digitação acumulada. */
export function paletteColor(position: number, heat: number): Rgb {
  const stops = stopsOf(position);
  let from = stops[0];
  for (const to of stops) {
    if (heat < to[0]) {
      const part = Math.max(0, (heat - from[0]) / (to[0] - from[0]));
      const mix = (a: number, b: number) => Math.round(a + (b - a) * part);
      return rgb(
        mix(from[1].r, to[1].r),
        mix(from[1].g, to[1].g),
        mix(from[1].b, to[1].b),
      );
    }
    from = to;
  }
  return from[1];
}

/** Um ponto de digitação se perde a cada passo. */
export const SURMOUNT_STEP_MS = 13 * TICK_MS;
/** Pontos que cada tecla apertada acrescenta. */
const PRESS = 30;
/** Folga acima da cor forte, que a segura por instantes ao parar. */
const HOLD = 70;

/** Digitação acumulada, em passos. */
export function typingHeat(position: number) {
  const limit = last(stopsOf(position))[0] + HOLD;
  let heat = 0;
  let since = 0;
  const at = (step: number) => {
    heat = Math.max(0, heat - Math.max(0, step - since));
    since = step;
    return heat;
  };
  return {
    at,
    press: (step: number) => {
      heat = Math.min(limit, at(step) + PRESS);
    },
  };
}
