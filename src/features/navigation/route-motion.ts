import { useLayoutEffect, useRef, type RefObject } from "react";
import { rise, slide, stopMotion } from "../../lib/motion";
import type { Route } from "./routes";

/** Deslocamento lateral da tela, em px; a barra lateral anda menos. */
const SCREEN = 24;
const SIDEBAR = 16;

/**
 * Troca de telas (REF-070): abrir um periférico avança, voltar recua e mudar de
 * tela no mesmo periférico faz os blocos subirem. Vale por qualquer caminho
 * (clique, Esc, botões do mouse), porque compara só a tela anterior e a atual.
 */
export function useRouteMotion(
  content: RefObject<HTMLElement | null>,
  route: Route,
  settings: boolean,
) {
  const device = route.kind === "device" ? route.id : null;
  const view = route.kind === "device" ? route.view : null;
  const previous = useRef<{
    device: string | null;
    view: string | null;
    settings: boolean;
  } | null>(null);
  useLayoutEffect(() => {
    const from = previous.current;
    previous.current = { device, view, settings };
    const screen = content.current;
    if (!from || !screen || settings) return;
    if (from.settings || (from.device && !device)) {
      // Na volta, a Home recua inteira, sem repetir a entrada dos cards.
      stopMotion(screen);
      slide(screen, -SCREEN);
    } else if (device && from.device !== device) {
      slide(screen, SCREEN);
      if (!from.device) slide(screen.previousElementSibling, -SIDEBAR);
    } else if (device && from.view !== view) {
      rise(screen.firstElementChild?.children ?? []);
    }
  }, [content, device, view, settings]);
}
