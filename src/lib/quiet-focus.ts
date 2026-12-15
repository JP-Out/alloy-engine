/** Teclas que não revelam o foco: o próprio Esc e modificadores soltos. */
const silent = new Set(["Escape", "Shift", "Control", "Alt", "Meta"]);

/**
 * Restaura o foco sem o contorno de teclado (REF-004). Usado quando o retorno
 * foi pedido por Esc: o foco volta ao elemento de origem, para que Tab e Enter
 * continuem dele, mas o contorno só aparece quando o usuário navega de fato
 * pelo teclado. A marca sai na próxima tecla de navegação ou quando o foco
 * deixa o elemento.
 */
export function quietFocus(element: HTMLElement) {
  element.dataset.quietFocus = "";
  const reveal = (event: Event) => {
    if (event instanceof KeyboardEvent && silent.has(event.key)) return;
    delete element.dataset.quietFocus;
    element.removeEventListener("keydown", reveal);
    element.removeEventListener("blur", reveal);
  };
  element.addEventListener("keydown", reveal);
  element.addEventListener("blur", reveal);
  element.focus({ preventScroll: true });
}
