/** Tecla pressionada: evento do DOM ou do React (composição em `nativeEvent`). */
export interface EscapeKey {
  key: string;
  defaultPrevented: boolean;
  repeat: boolean;
  isComposing?: boolean;
  nativeEvent?: { isComposing?: boolean };
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

export interface EscapeKeyEvent extends EscapeKey {
  target: EventTarget | null;
}

/**
 * Esc simples e ainda não tratado: sem modificadores, sem repetição da tecla
 * mantida e fora de composição (IME). É a única forma de Esc que descarta
 * ajustes ou navega (REF-004).
 */
export function plainEscape(event: EscapeKey) {
  return (
    event.key === "Escape" &&
    !event.defaultPrevented &&
    !event.repeat &&
    !event.isComposing &&
    !event.nativeEvent?.isComposing &&
    !event.altKey &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.shiftKey
  );
}

/** Alvo de teclado, sem depender do DOM real (testes usam objetos simples). */
export interface KeyTarget {
  tagName?: string;
  type?: string;
  isContentEditable?: boolean;
}

const nonTextInputs = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "hidden",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

/** Campo de edição de texto: consome Esc e mostra o foco mesmo após clique. */
export function editsText(target: KeyTarget) {
  if (target.isContentEditable) return true;
  const tag = target.tagName?.toLowerCase();
  if (tag === "textarea") return true;
  return tag === "input" && !nonTextInputs.has(target.type ?? "text");
}
