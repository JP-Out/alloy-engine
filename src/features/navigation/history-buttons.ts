import { useEffect, useEffectEvent } from "react";
import type { HistoryStep } from "./history";
import { openLayer } from "./escape";

/**
 * Botões Voltar e Avançar do mouse (REF-010). No Linux, o wry consome os
 * botões 8 e 9 do GTK antes do WebKitGTK e despacha no ponto do cursor um
 * `mousedown` e um `mouseup` sintéticos com `button` 3 (Voltar) ou 4
 * (Avançar); se o `mouseup` não for cancelado, ele chama `history.back()` ou
 * `history.forward()` do documento. Os navegadores entregam os mesmos botões.
 */
export function historyStep(event: Pick<MouseEvent, "button">) {
  if (event.button === 3) return "back";
  if (event.button === 4) return "forward";
  return null;
}

/** Diálogo, menu ou lista aberta: o botão não navega e o controle fica aberto. */
export function historyBlocked(root: Pick<Document, "querySelector">) {
  return root.querySelector(`dialog[open], ${openLayer}`) !== null;
}

/**
 * Os eventos dos botões laterais são interceptados na captura da janela:
 * não chegam aos controles da página, não acionam o histórico do documento e
 * só a soltura navega, uma vez por acionamento.
 */
export function useHistoryButtons(walk: (step: HistoryStep) => void) {
  const handle = useEffectEvent((step: HistoryStep) => {
    if (!historyBlocked(document)) walk(step);
  });
  useEffect(() => {
    function listener(event: MouseEvent) {
      const step = historyStep(event);
      if (!step) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.type === "mouseup") handle(step);
    }
    const types = ["mousedown", "mouseup", "auxclick"] as const;
    for (const type of types) window.addEventListener(type, listener, true);
    return () => {
      for (const type of types)
        window.removeEventListener(type, listener, true);
    };
  }, []);
}
