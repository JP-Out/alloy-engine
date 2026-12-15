import { useState } from "react";
import { plainEscape, type EscapeKey } from "./escape-key.ts";

/** Teclas com que um `input[type=range]` ajusta o valor. */
export const rangeKeys = new Set([
  "ArrowLeft",
  "ArrowRight",
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  "PageUp",
  "PageDown",
]);

interface ReleaseTarget {
  addEventListener: (type: string, listener: (event: Event) => void) => void;
  removeEventListener: (type: string, listener: (event: Event) => void) => void;
}

type KeyEventLike = { key: string; repeat?: boolean };
type DownEvent = { pointerId: number } | KeyEventLike;

/**
 * Gesto de ajuste de um controle deslizante (REF-004), compartilhado pelos
 * sliders do ASTRO, do VATA e do equalizador.
 *
 * Um Esc simples com ajuste em curso descarta o gesto: o ponteiro que estava
 * pressionado e as teclas de ajuste mantidas naquele instante. Até cada um
 * deles ser solto, `ignoring` fica verdadeiro e o controle ignora mudanças e
 * não confirma nada. Outro ponteiro e teclas alheias (como Shift) não
 * encerram o gesto descartado.
 */
export class RangeGesture {
  private pointer: number | null = null;
  private readonly held = new Set<string>();
  private dropped: { pointer: number | null; keys: Set<string> } | null = null;

  private readonly releases: () => ReleaseTarget | undefined;

  constructor(releases: () => ReleaseTarget | undefined) {
    this.releases = releases;
  }

  /** Há um gesto descartado em andamento: ignore mudanças e confirmações. */
  get ignoring() {
    return this.dropped !== null;
  }

  /**
   * Registra `pointerdown` ou `keydown`. Devolve `ignoring`: numa tecla de
   * ajuste, o chamador deve impedir a mudança de valor (preventDefault).
   */
  down(event: DownEvent) {
    if ("pointerId" in event) {
      if (this.pointer === null) this.track(event.pointerId);
    } else if (rangeKeys.has(event.key) && !event.repeat) {
      this.held.add(event.key);
    }
    return this.ignoring;
  }

  /**
   * Registra `keyup`. Devolve se a soltura pertence ao gesto descartado (ou
   * ocorre durante ele): nesse caso o chamador não confirma nada.
   */
  up(event: KeyEventLike) {
    const ignored = this.ignoring;
    this.held.delete(event.key);
    if (this.dropped) {
      this.dropped.keys.delete(event.key);
      this.settle();
    }
    return ignored;
  }

  /**
   * Trata Esc: só um Esc simples descarta, e só se `discard` informar que
   * havia ajuste a descartar. Nesse caso consome a tecla e passa a ignorar o
   * restante do gesto.
   */
  escape(
    event: EscapeKey & { preventDefault(): void },
    discard: () => boolean,
  ) {
    if (!plainEscape(event) || !discard()) return false;
    event.preventDefault();
    this.dropped = { pointer: this.pointer, keys: new Set(this.held) };
    this.settle();
    return true;
  }

  /**
   * O controle perdeu o foco: as solturas de tecla não chegam mais a ele.
   * O ponteiro descartado continua valendo até a própria soltura, que é
   * observada no documento.
   */
  blur() {
    this.held.clear();
    if (this.dropped) {
      this.dropped.keys.clear();
      this.settle();
    }
  }

  private track(id: number) {
    const target = this.releases();
    if (!target) return;
    this.pointer = id;
    const end = (event: Event) => {
      if ((event as Event & { pointerId?: number }).pointerId !== id) return;
      target.removeEventListener("pointerup", end);
      target.removeEventListener("pointercancel", end);
      this.pointer = null;
      if (this.dropped?.pointer === id) {
        this.dropped.pointer = null;
        this.settle();
      }
    };
    // No documento: vale também para a soltura fora do controle. Os handlers
    // do React no controle rodam antes (a raiz fica abaixo do documento).
    target.addEventListener("pointerup", end);
    target.addEventListener("pointercancel", end);
  }

  private settle() {
    if (this.dropped?.pointer === null && this.dropped.keys.size === 0)
      this.dropped = null;
  }
}

export function createRangeGesture(
  releases: () => ReleaseTarget | undefined = () =>
    typeof document === "undefined" ? undefined : document,
) {
  return new RangeGesture(releases);
}

/** Um gesto por controle (ou grupo de controles com foco exclusivo). */
export function useRangeGesture() {
  const [gesture] = useState(createRangeGesture);
  return gesture;
}
