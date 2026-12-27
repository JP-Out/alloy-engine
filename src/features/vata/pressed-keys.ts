import { useEffect, useState } from "react";
import {
  VATA_KEYBOARD_GEOMETRY,
  type KeyboardGeometry,
  type KeyboardLayout,
} from "../../lib/contracts.ts";
import { editsText, type KeyTarget } from "../../lib/escape-key.ts";

/** Tempo acesa e tempo de esmaecimento (protótipo da REF-043). */
export const LIT_MS = 2000;
export const FADE_MS = 600;

const range = (count: number, start: number) =>
  Array.from({ length: count }, (_, index) => index + start);

/** Teclas iguais em todos os layouts: posição física (`code`) → desenho. */
const COMMON: Readonly<Record<string, string>> = {
  ...Object.fromEntries(
    [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((letter) => [
      `Key${letter}`,
      `key.letra_${letter.toLowerCase()}`,
    ]),
  ),
  ...Object.fromEntries(
    range(10, 0).flatMap((digit) => [
      [`Digit${digit}`, `key.numero_${digit}`],
      [`Numpad${digit}`, `key.num_${digit}`],
    ]),
  ),
  ...Object.fromEntries(range(12, 1).map((n) => [`F${n}`, `key.f${n}`])),
  Escape: "key.escape",
  Minus: "key.menos",
  Equal: "key.igual",
  Backspace: "key.backspace",
  Tab: "key.tab",
  Enter: "key.enter",
  CapsLock: "key.caps_lock",
  ShiftLeft: "key.shift_left",
  ShiftRight: "key.shift_right",
  ControlLeft: "key.control_left",
  ControlRight: "key.control_right",
  AltLeft: "key.alt_left",
  MetaLeft: "key.super_left",
  MetaRight: "key.super_right",
  // O WebKitGTK ainda usa os nomes antigos da tecla Super.
  OSLeft: "key.super_left",
  OSRight: "key.super_right",
  ContextMenu: "key.menu",
  Space: "key.space",
  Comma: "key.comma",
  Period: "key.period",
  PrintScreen: "key.print_screen",
  ScrollLock: "key.scroll_lock",
  Pause: "key.pause",
  Insert: "key.insert",
  Home: "key.home",
  PageUp: "key.page_up",
  Delete: "key.delete",
  End: "key.end",
  PageDown: "key.page_down",
  ArrowUp: "key.arrow_up",
  ArrowLeft: "key.arrow_left",
  ArrowDown: "key.arrow_down",
  ArrowRight: "key.arrow_right",
  NumLock: "key.num_lock",
  NumpadDivide: "key.num_divide",
  NumpadMultiply: "key.num_multiply",
  NumpadSubtract: "key.num_minus",
  NumpadAdd: "key.num_plus",
  NumpadEnter: "key.num_enter",
};

/** Teclas do ABNT2 fora do bloco numérico. */
const ABNT2: Readonly<Record<string, string>> = {
  Backquote: "key.quote",
  BracketLeft: "key.acute",
  BracketRight: "key.bracket_open",
  Semicolon: "key.c_cedilla",
  Quote: "key.tilde",
  Backslash: "key.bracket_close",
  IntlBackslash: "key.backslash",
  Slash: "key.semicolon",
  IntlRo: "key.slash_abnt2",
  AltRight: "key.alt_gr",
};

/** `code` nomeia a posição no teclado americano, não a legenda impressa. */
const BY_LAYOUT: Readonly<
  Record<KeyboardLayout, Readonly<Record<string, string>>>
> = {
  abnt2: {
    ...ABNT2,
    // No ABNT2 a tecla "." do bloco numérico é a `NumpadComma`, e a ",", a
    // `NumpadDecimal` (UI Events e xkb `br(abnt2)`).
    NumpadComma: "key.num_period",
    NumpadDecimal: "key.num_comma",
  },
  ansi: {
    Backquote: "key.grave",
    BracketLeft: "key.bracket_open",
    BracketRight: "key.bracket_close",
    Backslash: "key.backslash",
    Semicolon: "key.semicolon",
    Quote: "key.apostrophe",
    Slash: "key.slash",
    AltRight: "key.alt_right",
    NumpadDecimal: "key.num_period",
  },
  iso: {
    Backquote: "key.grave",
    BracketLeft: "key.bracket_open",
    BracketRight: "key.bracket_close",
    Backslash: "key.hash",
    IntlBackslash: "key.backslash",
    Semicolon: "key.semicolon",
    Quote: "key.apostrophe",
    Slash: "key.slash",
    AltRight: "key.alt_gr",
    NumpadDecimal: "key.num_period",
  },
};

/** No VATA a tecla ao lado do "0" é a `NumpadDecimal`, impressa com ".". */
const VATA: Readonly<Record<string, string>> = {
  ...ABNT2,
  NumpadDecimal: "key.num_period",
};

/** Desenho em uso: o do modelo ou um dos pares genéricos. */
type Drawing = Pick<KeyboardGeometry, "id" | "layout">;

/** Tecla do desenho para um `KeyboardEvent.code`, ou `null` se não há par. */
export function pressedKeyId(code: string, { id, layout }: Drawing) {
  const own = id === VATA_KEYBOARD_GEOMETRY.id ? VATA : BY_LAYOUT[layout];
  if (Object.hasOwn(own, code)) return own[code] ?? null;
  return Object.hasOwn(COMMON, code) ? (COMMON[code] ?? null) : null;
}

export type PressPhase = "lit" | "fading";

/**
 * Avisa cada tecla do desenho apertada. Escuta só eventos locais da janela em
 * foco, não os consome e ignora campos de texto.
 */
export function onKeyPress(
  drawing: Drawing,
  pressed: (id: string, event: KeyboardEvent) => void,
) {
  function press(event: KeyboardEvent) {
    if (event.target && editsText(event.target as KeyTarget)) return;
    const id = pressedKeyId(event.code, drawing);
    if (id) pressed(id, event);
  }
  // Na captura: um controle que interrompe a propagação não esconde a tecla.
  window.addEventListener("keydown", press, true);
  return () => window.removeEventListener("keydown", press, true);
}

/**
 * Teclas acesas agora. Cada tecla fica em memória até apagar; nada é
 * registrado, guardado nem enviado.
 */
export function usePressedKeys(
  drawing: Drawing,
): ReadonlyMap<string, PressPhase> {
  const [pressed, setPressed] = useState<ReadonlyMap<string, PressPhase>>(
    () => new Map(),
  );
  useEffect(() => {
    const timers = new Map<string, ReturnType<typeof setTimeout>>();
    const show = (id: string, phase: PressPhase) =>
      setPressed((previous) =>
        previous.get(id) === phase
          ? previous
          : new Map(previous).set(id, phase),
      );
    const clear = (id: string) => {
      timers.delete(id);
      setPressed((previous) => {
        const next = new Map(previous);
        next.delete(id);
        return next;
      });
    };
    const stop = onKeyPress(drawing, (id) => {
      clearTimeout(timers.get(id));
      show(id, "lit");
      timers.set(
        id,
        setTimeout(() => {
          // Sem animações, a tecla apaga na hora, sem o segundo temporizador.
          if (document.documentElement.dataset.motion === "off") {
            clear(id);
            return;
          }
          show(id, "fading");
          timers.set(
            id,
            setTimeout(() => clear(id), FADE_MS),
          );
        }, LIT_MS),
      );
    });
    return () => {
      stop();
      timers.forEach((timer) => clearTimeout(timer));
    };
  }, [drawing]);
  return pressed;
}
