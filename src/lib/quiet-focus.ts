import { editsText } from "./escape-key.ts";

/** Teclas que não revelam o foco: o próprio Esc e modificadores soltos. */
const silent = new Set(["Escape", "Shift", "Control", "Alt", "Meta"]);

/**
 * Tira o contorno de teclado do foco de `element` sem movê-lo. A marca sai na
 * próxima tecla de navegação sobre o elemento ou quando o foco o deixa.
 */
function quiet(element: HTMLElement) {
  if (element.dataset.quietFocus !== undefined) return;
  element.dataset.quietFocus = "";
  const reveal = (event: Event) => {
    if (event instanceof KeyboardEvent && silent.has(event.key)) return;
    delete element.dataset.quietFocus;
    element.removeEventListener("keydown", reveal);
    element.removeEventListener("blur", reveal);
  };
  element.addEventListener("keydown", reveal);
  element.addEventListener("blur", reveal);
}

/**
 * Restaura o foco sem o contorno de teclado (REF-004). Usado quando o retorno
 * foi pedido por Esc: o foco volta ao elemento de origem, para que Tab e Enter
 * continuem dele, mas o contorno só aparece quando o usuário navega de fato
 * pelo teclado.
 */
export function quietFocus(element: HTMLElement) {
  quiet(element);
  element.focus({ preventScroll: true });
}

/**
 * Esc e modificadores soltos não revelam o foco deixado pelo ponteiro
 * (REF-008). O WebKit passa a exibir `:focus-visible` em qualquer tecla
 * pressionada sobre um controle clicado; aqui o controle e o foco que Esc
 * restaurar (ao fechar um menu, por exemplo) ficam sem contorno até a próxima
 * tecla de navegação. Campos de texto, que já mostram o foco ao clique, e o
 * foco obtido pelo teclado não mudam. Devolve a função que remove a guarda.
 */
export function guardSilentKeys(target: Window & typeof globalThis) {
  // Última interação foi pelo ponteiro, e houve tecla silenciosa desde então.
  let pointer = false;
  let silenced = false;
  const mute = (element: EventTarget | null) => {
    if (!(element instanceof target.HTMLElement)) return;
    if (element === target.document.body || editsText(element)) return;
    quiet(element);
  };
  const onPointer = () => {
    pointer = true;
    silenced = false;
  };
  const onKey = (event: KeyboardEvent) => {
    if (!silent.has(event.key)) {
      pointer = false;
      silenced = false;
      return;
    }
    if (!pointer) return;
    silenced = true;
    mute(target.document.activeElement);
  };
  const onFocus = (event: FocusEvent) => {
    if (silenced) mute(event.target);
  };
  target.addEventListener("pointerdown", onPointer, true);
  target.addEventListener("keydown", onKey, true);
  target.addEventListener("focusin", onFocus, true);
  return () => {
    target.removeEventListener("pointerdown", onPointer, true);
    target.removeEventListener("keydown", onKey, true);
    target.removeEventListener("focusin", onFocus, true);
  };
}
