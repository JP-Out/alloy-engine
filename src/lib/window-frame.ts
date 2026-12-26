import { useEffect, useRef, useState, type PointerEvent } from "react";
import type { WindowFrame } from "./contracts";
import { controlWindow, watchWindowFrame } from "./ipc";

/** Quanto o ponteiro anda, em px, antes de a janela segui-lo. */
export const MOVE_THRESHOLD = 4;

/** Estado da janela; sem botões do Alloy até o backend dizer o contrário. */
export function useWindowFrame() {
  const [frame, setFrame] = useState<WindowFrame>({
    controls: false,
    maximized: false,
  });
  useEffect(() => {
    const watch = watchWindowFrame(setFrame);
    return () => watch.close();
  }, []);
  return frame;
}

/**
 * Barra que move a janela, como a do sistema: arrastar move, dois cliques
 * maximizam ou restauram. Os controles dentro dela ficam de fora. O arraste só
 * começa depois de alguns pixels, para não engolir o clique duplo: depois dele,
 * o ponteiro é do gerenciador de janelas e a página não recebe o botão solto.
 */
export function useWindowHandle(enabled: boolean) {
  const start = useRef<{ x: number; y: number } | null>(null);
  if (!enabled) return {};
  const free = (event: { target: EventTarget }) =>
    !(event.target as Element).closest("button");
  return {
    onPointerDown(event: PointerEvent) {
      start.current =
        event.button === 0 && free(event)
          ? { x: event.clientX, y: event.clientY }
          : null;
    },
    onPointerMove(event: PointerEvent) {
      if (!start.current) return;
      if (!(event.buttons & 1)) {
        start.current = null;
        return;
      }
      const { x, y } = start.current;
      if (Math.hypot(event.clientX - x, event.clientY - y) < MOVE_THRESHOLD)
        return;
      start.current = null;
      controlWindow("move");
    },
    onPointerUp() {
      start.current = null;
    },
    onDoubleClick(event: { target: EventTarget }) {
      if (free(event)) controlWindow("toggle_maximize");
    },
  };
}
