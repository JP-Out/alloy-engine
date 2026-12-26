import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { escapeReturns } from "../features/navigation/escape.ts";
import { focusRingShown } from "../lib/focus-ring.ts";

/**
 * Tooltip do Alloy Engine (REF-002), no lugar do tooltip nativo do WebKitGTK.
 * Uma única camada atende a todos os controles: quem tem dica declara
 * `data-tooltip` com o texto já localizado, em vez de `title`. O lado
 * preferido é abaixo; `data-tooltip-side="right"`, no controle ou num
 * ancestral, abre à direita (barras laterais).
 *
 * A dica aparece após 500 ms de hover e na hora com foco de teclado; some ao
 * sair, perder o foco, clicar ou pressionar Esc. Ela é só visual
 * (`aria-hidden`): o nome acessível fica no controle, e uma dica que
 * acrescenta informação é ligada por `aria-describedby` a um texto `sr-only`.
 *
 * Os ouvintes ficam no documento, em captura, porque um botão desabilitado
 * não recebe os próprios eventos de ponteiro no WebKit.
 */

export const TOOLTIP_DELAY_MS = 500;
/** Distância do alvo e margem mínima até as bordas da janela. */
export const TOOLTIP_GAP = 8;

type Side = "right" | "bottom";

interface Box {
  width: number;
  height: number;
}

interface Edges {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * Lado preferido a 8 px do alvo; sem espaço, o lado oposto. No outro eixo a
 * dica é centrada no alvo e desliza para ficar a 8 px das bordas da janela.
 */
export function tooltipPosition(
  target: Edges,
  tip: Box,
  view: Box,
  side: Side,
) {
  const clamp = (at: number, size: number, limit: number) =>
    Math.max(TOOLTIP_GAP, Math.min(at, limit - TOOLTIP_GAP - size));
  const beside = (start: number, end: number, size: number, limit: number) => {
    const after = end + TOOLTIP_GAP;
    const before = start - TOOLTIP_GAP - size;
    const fits = after + size <= limit - TOOLTIP_GAP;
    return clamp(fits || before < TOOLTIP_GAP ? after : before, size, limit);
  };
  const centered = (start: number, end: number, size: number, limit: number) =>
    clamp((start + end - size) / 2, size, limit);
  return side === "right"
    ? {
        left: beside(target.left, target.right, tip.width, view.width),
        top: centered(target.top, target.bottom, tip.height, view.height),
      }
    : {
        left: centered(target.left, target.right, tip.width, view.width),
        top: beside(target.top, target.bottom, tip.height, view.height),
      };
}

/** O texto da dica já está visível por inteiro no próprio elemento. */
function alreadyVisible(target: HTMLElement, text: string) {
  const holder = [target, ...target.querySelectorAll<HTMLElement>("*")]
    .reverse()
    .find((element) => element.textContent === text);
  if (!holder || holder.getClientRects().length === 0) return false;
  for (
    let element: HTMLElement | null = holder;
    element;
    element = element === target ? null : element.parentElement
  )
    if (element.scrollWidth > element.clientWidth && element.clientWidth > 0)
      return false;
  return true;
}

function tipOf(target: EventTarget | null) {
  return target instanceof Element
    ? target.closest<HTMLElement>("[data-tooltip]")
    : null;
}

interface Shown {
  target: HTMLElement;
  text: string;
  side: Side;
  /** Diálogo modal que contém o alvo: fora dele a dica ficaria coberta. */
  layer: HTMLElement;
}

export function TooltipLayer() {
  const [shown, setShown] = useState<Shown | null>(null);
  const tip = useRef<HTMLDivElement>(null);
  const hovered = useRef<HTMLElement | null>(null);
  const timer = useRef<number | undefined>(undefined);

  const hide = useEffectEvent(() => {
    window.clearTimeout(timer.current);
    setShown(null);
  });
  const show = useEffectEvent((target: HTMLElement) => {
    window.clearTimeout(timer.current);
    const text = target.dataset.tooltip;
    if (!text || !target.isConnected || alreadyVisible(target, text)) return;
    setShown({
      target,
      text,
      side: target.closest('[data-tooltip-side="right"]') ? "right" : "bottom",
      layer: target.closest<HTMLElement>("dialog[open]") ?? document.body,
    });
  });
  const over = useEffectEvent((event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    const target = tipOf(event.target);
    if (target === hovered.current) return;
    hovered.current = target;
    // A dica já aberta pelo foco de teclado continua no mesmo alvo.
    if (target && shown?.target === target) return;
    hide();
    if (target)
      timer.current = window.setTimeout(() => show(target), TOOLTIP_DELAY_MS);
  });
  const leave = useEffectEvent(() => {
    hovered.current = null;
    hide();
  });
  const focus = useEffectEvent((event: FocusEvent) => {
    const target = tipOf(event.target);
    if (
      target?.matches(":focus-visible") &&
      focusRingShown(document.documentElement)
    )
      show(target);
    // O clique do mouse também foca: aí quem decide é `press` ou `click`.
    else if (!target || target !== hovered.current) hide();
  });
  const blur = useEffectEvent((event: FocusEvent) => {
    if (shown && tipOf(event.target) === shown.target) hide();
  });
  const press = useEffectEvent((event: PointerEvent) => {
    // A ajuda contextual só tem a dica: o clique dela é tratado em `click`.
    if (!tipOf(event.target)?.hasAttribute("data-tooltip-toggle")) hide();
  });
  const click = useEffectEvent((event: MouseEvent) => {
    const target = tipOf(event.target);
    if (target?.hasAttribute("data-tooltip-toggle") && !shown) show(target);
    else hide();
  });
  const key = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" || !shown) return;
    // A dica visível fecha com Esc antes da navegação global, sem mover o
    // foco; menus e diálogos abertos continuam tratando o próprio Esc.
    if (escapeReturns(event, document)) event.preventDefault();
    hide();
  });

  useEffect(() => {
    const listeners = new AbortController();
    const { signal } = listeners;
    const capture = { capture: true, signal };
    document.addEventListener("pointerover", over, capture);
    document.documentElement.addEventListener("pointerleave", leave, {
      signal,
    });
    document.addEventListener("focusin", focus, capture);
    document.addEventListener("focusout", blur, capture);
    document.addEventListener("pointerdown", press, capture);
    document.addEventListener("click", click, capture);
    document.addEventListener("keydown", key, { signal });
    window.addEventListener("blur", leave, { signal });
    return () => {
      listeners.abort();
      window.clearTimeout(timer.current);
    };
  }, []);

  useLayoutEffect(() => {
    if (!shown) return;
    function place() {
      const element = tip.current;
      if (!shown || !element) return;
      const { left, top } = tooltipPosition(
        shown.target.getBoundingClientRect(),
        element.getBoundingClientRect(),
        { width: window.innerWidth, height: window.innerHeight },
        shown.side,
      );
      element.style.left = `${left}px`;
      element.style.top = `${top}px`;
    }
    // Com mais largura, o texto cortado pode passar a caber no próprio alvo.
    function resize() {
      if (shown && alreadyVisible(shown.target, shown.text)) setShown(null);
      else place();
    }
    place();
    window.addEventListener("resize", resize);
    document.addEventListener("scroll", place, true);
    // Um controle que sai da tela ou muda de dica leva a dica junto.
    const observer = new MutationObserver(() => {
      if (
        !shown.target.isConnected ||
        shown.target.dataset.tooltip !== shown.text
      )
        setShown(null);
    });
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributeFilter: ["data-tooltip"],
    });
    return () => {
      window.removeEventListener("resize", resize);
      document.removeEventListener("scroll", place, true);
      observer.disconnect();
    };
  }, [shown]);

  if (!shown) return null;
  return createPortal(
    <div ref={tip} className="alloy-tooltip" aria-hidden>
      {shown.text}
    </div>,
    shown.layer,
  );
}
