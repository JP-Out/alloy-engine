/**
 * Escala percentual dos controles deslizantes de nível (REF-040).
 *
 * O núcleo informa os níveis legais, em ordem crescente e possivelmente com
 * lacunas. 0% é o menor e 100% o maior; cada nível fica na posição
 * proporcional ao seu valor. Nada aqui conhece modelo, efeito ou byte: a
 * conversão devolve sempre um nível da lista.
 */
import { rangeKeys } from "./range-gesture.ts";

export type Levels = readonly number[];

/** Sentido do gesto: para a direita (1), para a esquerda (-1) ou nenhum (0). */
export type Direction = -1 | 0 | 1;

/** Posição do nível no trilho, de 0 a 100. Com um só nível, 100. */
export function levelPosition(level: number, levels: Levels) {
  const min = levels[0] ?? level;
  const max = levels.at(-1) ?? level;
  return max === min ? 100 : ((level - min) / (max - min)) * 100;
}

/** Porcentagem inteira exibida para o nível. */
export function levelPercent(level: number, levels: Levels) {
  return Math.round(levelPosition(level, levels));
}

/**
 * Nível legal mais próximo de um ponto entre dois níveis. Em empate exato,
 * vale o do sentido do gesto; sem sentido (clique), o menor.
 */
export function nearestLevel(
  point: number,
  levels: Levels,
  direction: Direction = 0,
): number | null {
  let best: number | null = null;
  for (const level of levels) {
    const gain =
      best === null ? 1 : Math.abs(best - point) - Math.abs(level - point);
    if (gain > 0 || (gain === 0 && direction > 0)) best = level;
  }
  return best;
}

/** Nível legal vizinho no sentido dado; no extremo, o próprio extremo. */
function neighbor(from: number, levels: Levels, direction: Direction) {
  const next =
    direction > 0
      ? levels.find((level) => level > from)
      : levels.filter((level) => level < from).pop();
  return next ?? nearestLevel(from, levels);
}

/** Nível mais próximo do alvo, andando pelo menos um nível no sentido dele. */
export function moveLevel(from: number, target: number, levels: Levels) {
  const direction = Math.sign(target - from) as Direction;
  const nearest = nearestLevel(target, levels, direction);
  return nearest === from && direction !== 0
    ? neighbor(from, levels, direction)
    : nearest;
}

/**
 * Nível escolhido por uma tecla de ajuste: setas vão ao vizinho, Home e End aos
 * extremos, Page Up/Down andam um quarto da escala e pelo menos um nível. Sem
 * nível atual, começa pelo menor (End, pelo maior). `null`: outra tecla.
 */
export function levelForKey(
  key: string,
  from: number | null,
  levels: Levels,
): number | null {
  const min = levels[0];
  const max = levels.at(-1);
  if (!rangeKeys.has(key) || min === undefined || max === undefined)
    return null;
  if (key === "End") return max;
  if (key === "Home" || from === null) return min;
  const quarter = (max - min) / 4;
  switch (key) {
    case "PageUp":
      return moveLevel(from, from + quarter, levels);
    case "PageDown":
      return moveLevel(from, from - quarter, levels);
    case "ArrowRight":
    case "ArrowUp":
      return neighbor(from, levels, 1);
    default:
      return neighbor(from, levels, -1);
  }
}
