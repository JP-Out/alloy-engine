/** Marca na raiz: o contorno de foco só é desenhado enquanto ela existe. */
const mark = "data-focus-ring";

/** O contorno de foco está à mostra, isto é, a pessoa navega por Tab. */
export function focusRingShown(root: Element) {
  return root.hasAttribute(mark);
}

/**
 * Leva o foco a `element` sem o contorno (REF-004). Usado no retorno pedido por
 * Esc: Tab e Enter continuam do elemento de origem, mas o contorno só volta no
 * próximo Tab.
 */
export function quietFocus(element: HTMLElement) {
  element.ownerDocument.documentElement.removeAttribute(mark);
  element.focus({ preventScroll: true });
}

/**
 * Só Tab e Shift+Tab mostram o contorno de foco; o ponteiro o esconde (REF-078).
 * O navegador não basta: o WebKit exibe `:focus-visible` em qualquer tecla e
 * quando o código devolve o foco, como ao fechar um diálogo pelo mouse. A regra
 * é uma marca na raiz, que os estilos consultam; o foco em si não muda. Devolve
 * a função que remove a guarda.
 */
export function trackFocusRing(target: Window) {
  const root = target.document.documentElement;
  const onPointer = () => root.removeAttribute(mark);
  const onKey = (event: KeyboardEvent) => {
    // Alt+Tab e afins trocam de janela, não de controle.
    if (event.key !== "Tab" || event.altKey || event.ctrlKey || event.metaKey)
      return;
    root.setAttribute(mark, "");
  };
  target.addEventListener("pointerdown", onPointer, true);
  target.addEventListener("keydown", onKey, true);
  return () => {
    target.removeEventListener("pointerdown", onPointer, true);
    target.removeEventListener("keydown", onKey, true);
    root.removeAttribute(mark);
  };
}
