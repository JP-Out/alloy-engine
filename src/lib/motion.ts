import { useCallback, type RefObject } from "react";

/**
 * Movimento da interface (REF-070). O que depende só de estado (cursor, listas,
 * chaves) está em `src/styles/motion.css`; aqui fica o que mede posições ou
 * acompanha a troca de telas. Tudo é `transform` e `opacity`, começa por uma
 * ação e termina sozinho. Com "Animações da interface" desligada ou o movimento
 * reduzido do sistema (`data-motion="off"`), nenhuma medida, cópia ou animação
 * é criada.
 */
const WIDE_MS = 320;
const BASE_MS = 200;
const FAST_MS = 120;
/** Intervalo entre cards de uma sequência, com o terceiro como limite. */
const STEP_MS = 50;
const EASE_IN = "cubic-bezier(0.2, 0.8, 0.2, 1)";

const running = new Set<Animation>();

export function motionOn() {
  return (
    document.documentElement.dataset.motion === "on" &&
    !document.hidden &&
    typeof Element.prototype.animate === "function"
  );
}

function animate(
  element: Element,
  from: Keyframe,
  options: KeyframeAnimationOptions = {},
) {
  const animation = element.animate([{ ...from, offset: 0 }], {
    duration: WIDE_MS,
    easing: EASE_IN,
    fill: "backwards",
    ...options,
  });
  running.add(animation);
  const done = () => running.delete(animation);
  animation.addEventListener("finish", done);
  animation.addEventListener("cancel", done);
  return animation;
}

/** Leva ao estado final o que ainda se move, dentro de `scope` ou em tudo. */
export function stopMotion(scope?: Element) {
  for (const animation of [...running]) {
    const target =
      animation.effect instanceof KeyframeEffect
        ? animation.effect.target
        : null;
    if (!scope || (target && scope.contains(target))) animation.finish();
  }
}

const step = (index: number) => Math.min(index, 2) * STEP_MS;

/** Blocos que sobem 16 px em sequência. */
export function rise(elements: Iterable<Element>) {
  if (!motionOn()) return;
  [...elements].forEach((element, index) => {
    animate(
      element,
      { opacity: 0, transform: "translateY(16px)" },
      { delay: step(index) },
    );
  });
}

/** Entrada lateral: positivo vem da direita (avançar), negativo recua. */
export function slide(element: Element | null | undefined, distance: number) {
  if (!element || !motionOn()) return;
  animate(element, { opacity: 0.3, transform: `translateX(${distance}px)` });
}

export function soften(element: Element | null | undefined) {
  if (!element || !motionOn()) return;
  animate(element, { opacity: 0.3 }, { duration: BASE_MS, easing: "linear" });
}

/** O que clareia no lugar, sem se mover: valores lidos e avisos (REF-086). */
export function appear(elements: Iterable<Element>) {
  if (!motionOn()) return;
  for (const element of [...elements])
    animate(element, { opacity: 0 }, { duration: BASE_MS, easing: "linear" });
}

/** Desliza na vertical a partir de `distance`, sem mudar a opacidade. */
export function glide(element: Element, distance: number) {
  if (!motionOn()) return;
  animate(element, { transform: `translateY(${distance}px)` });
}

/**
 * Barra que muda sem ninguém arrastar (REF-088): a alça e o preenchimento
 * deslizam juntos desde `distance`, e o valor clareia. Outra mudança no meio do
 * caminho continua de onde a barra está.
 */
export function follow(
  handle: Element,
  fills: Iterable<Element>,
  value: Element | null,
  distance: number,
) {
  if (!motionOn()) return;
  const parts = [handle, ...fills];
  const moving = [...running].some(
    ({ effect }) =>
      effect instanceof KeyframeEffect && effect.target === handle,
  );
  const offset = moving
    ? new DOMMatrixReadOnly(getComputedStyle(handle).transform).m41
    : 0;
  for (const part of value ? [...parts, value] : parts) stopMotion(part);
  for (const part of parts)
    animate(part, { transform: `translateX(${distance + offset}px)` });
  if (value) appear([value]);
}

interface CardBoxes {
  surface: DOMRect;
  copy: DOMRect;
  /** Centro e largura desenhada da imagem. */
  photo: { x: number; y: number; width: number } | null;
}

const cardKey = (card: Element) =>
  card.querySelector<HTMLElement>("[data-card]")?.dataset.card ?? "";

function photoOf(card: Element) {
  return card.querySelector(".device-card-media")?.firstElementChild ?? null;
}

/** A imagem cabe inteira na caixa dela, que pode ter outra proporção. */
function photoBox(element: Element | null): CardBoxes["photo"] {
  if (!element) return null;
  const box = element.getBoundingClientRect();
  if (!box.width || !box.height) return null;
  const natural =
    element instanceof HTMLImageElement && element.naturalHeight
      ? element.naturalWidth / element.naturalHeight
      : box.width / box.height;
  return {
    x: box.x + box.width / 2,
    y: box.y + box.height / 2,
    width: Math.min(box.width, box.height * natural),
  };
}

function boxesOf(card: Element): CardBoxes | null {
  const surface = card.querySelector(".device-card-surface");
  const copy = card.querySelector(".device-card-copy");
  if (!surface || !copy) return null;
  return {
    surface: surface.getBoundingClientRect(),
    copy: copy.getBoundingClientRect(),
    photo: photoBox(photoOf(card)),
  };
}

export type CardPositions = Map<string, CardBoxes>;

/** Onde cada card está antes de uma mudança; nulo quando nada vai se mover. */
export function cardPositions(list: Element | null): CardPositions | null {
  if (!list || !motionOn()) return null;
  const positions: CardPositions = new Map();
  for (const card of list.children) {
    const boxes = boxesOf(card);
    if (boxes) positions.set(cardKey(card), boxes);
  }
  return positions;
}

/**
 * Depois da mudança, os cards que já estavam deslizam da posição anterior até a
 * nova, e os que chegaram sobem no lugar deles. A superfície, a imagem e o texto
 * se movem em separado, para o texto não ser esticado.
 */
export function moveCards(list: Element | null, before: CardPositions | null) {
  if (!list || !before || !motionOn()) return;
  stopMotion(list);
  const arrivals: Element[] = [];
  // Mede tudo antes de animar, para o navegador calcular o layout uma vez só.
  const moves = [...list.children].flatMap((card) => {
    const old = before.get(cardKey(card));
    const now = boxesOf(card);
    if (!old) arrivals.push(card);
    return old && now ? [{ card, old, now }] : [];
  });
  for (const { card, old, now } of moves) {
    const surface = card.querySelector(".device-card-surface");
    const copy = card.querySelector(".device-card-copy");
    const photo = photoOf(card);
    if (surface && now.surface.width && now.surface.height)
      animate(surface, {
        transform: `translate(${old.surface.x - now.surface.x}px, ${old.surface.y - now.surface.y}px) scale(${old.surface.width / now.surface.width}, ${old.surface.height / now.surface.height})`,
      });
    if (copy)
      animate(copy, {
        transform: `translate(${old.copy.x - now.copy.x}px, ${old.copy.y - now.copy.y}px)`,
      });
    if (photo && old.photo && now.photo)
      animate(photo, {
        transform: `translate(${old.photo.x - now.photo.x}px, ${old.photo.y - now.photo.y}px) scale(${old.photo.width / now.photo.width})`,
      });
  }
  arriveCards(arrivals);
}

/** Cards que aparecem: sobem em sequência, e a foto entra 80 ms depois. */
export function arriveCards(cards: Iterable<Element>) {
  if (!motionOn()) return;
  const list = [...cards];
  rise(list);
  list.forEach((card, index) => {
    const media = card.querySelector(".device-card-media");
    if (media)
      animate(
        media,
        { opacity: 0, transform: "translateY(12px) scale(0.94)" },
        { delay: step(index) + 80 },
      );
  });
}

/**
 * Saída de uma camada que o React já vai remover: uma cópia inerte some em
 * 120 ms no mesmo lugar. O elemento de verdade sai na hora, e o foco, o teclado
 * e os cliques não esperam a animação.
 */
export function leave(element: HTMLElement) {
  if (!motionOn() || !element.isConnected) return;
  const box = element.getBoundingClientRect();
  if (!box.width || !box.height) return;
  const modal = element instanceof HTMLDialogElement;
  const copy = modal
    ? document.createElement("div")
    : (element.cloneNode(true) as HTMLElement);
  if (modal) {
    copy.className = element.className;
    for (const child of element.childNodes) copy.append(child.cloneNode(true));
  }
  // A cópia de um campo não leva o que foi digitado.
  const fields = "input, textarea";
  const typed = element.querySelectorAll<HTMLInputElement>(fields);
  copy.querySelectorAll<HTMLInputElement>(fields).forEach((field, index) => {
    const source = typed[index];
    if (!source || source.type === "file") return;
    field.value = source.value;
    field.checked = source.checked;
  });
  for (const item of [copy, ...copy.querySelectorAll("*")])
    for (const name of ["id", "name"]) item.removeAttribute(name);
  copy.dataset.leaving = "";
  copy.inert = true;
  copy.ariaHidden = "true";
  Object.assign(copy.style, {
    position: "fixed",
    inset: `${box.y}px auto auto ${box.x}px`,
    boxSizing: "border-box",
    inlineSize: `${box.width}px`,
    blockSize: `${box.height}px`,
    minInlineSize: "0",
    maxInlineSize: "none",
    maxBlockSize: "none",
    margin: "0",
    animation: "none",
    pointerEvents: "none",
  });
  const layers = [copy];
  if (modal) {
    const backdrop = document.createElement("div");
    backdrop.className = "settings-dialog-backdrop";
    backdrop.ariaHidden = "true";
    layers.unshift(backdrop);
  }
  const { scrollTop } = element;
  const parent = modal ? null : element.closest("dialog");
  // Só some o que saiu mesmo: o React pode soltar e religar a referência.
  queueMicrotask(() => {
    if (element.isConnected || !motionOn()) return;
    for (const layer of layers) {
      (parent?.isConnected ? parent : document.body).append(layer);
      const animation = layer.animate([{ opacity: 1 }, { opacity: 0 }], {
        duration: FAST_MS,
        easing: "cubic-bezier(0.4, 0, 1, 1)",
        fill: "forwards",
      });
      running.add(animation);
      const done = () => {
        running.delete(animation);
        layer.remove();
      };
      animation.addEventListener("finish", done);
      animation.addEventListener("cancel", done);
    }
    copy.scrollTop = scrollTop;
  });
}

/** Referência de uma lista ou menu que some com a saída acima. */
export function useLeaveRef<T extends HTMLElement>(
  targetRef?: RefObject<T | null>,
) {
  return useCallback(
    (element: T | null) => {
      if (targetRef) targetRef.current = element;
      if (!element) return;
      return () => {
        leave(element);
        if (targetRef) targetRef.current = null;
      };
    },
    [targetRef],
  );
}
