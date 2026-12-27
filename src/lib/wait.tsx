import { LoaderCircle } from "lucide-react";
import {
  Component,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type RefObject,
} from "react";
import { isReload } from "../features/navigation/reload";
import { useText, type Text } from "./i18n";
import { appear, glide, motionOn } from "./motion";

/** Abaixo disso, a espera não é anunciada: o texto só piscaria (REF-086). */
export const LATE_MS = 400;

/**
 * A espera já passou de 0,4 s. Vale também com as animações desligadas, porque
 * decide o que aparece, e não como se move.
 */
export function useLate(waiting: boolean) {
  const [late, setLate] = useState(false);
  if (!waiting && late) setLate(false);
  useEffect(() => {
    if (!waiting) return;
    const timer = setTimeout(() => setLate(true), LATE_MS);
    return () => clearTimeout(timer);
  }, [waiting]);
  return waiting && late;
}

/** Quanto o sinal de uma recarga pedida fica à vista, no mínimo. */
export const SIGNAL_MS = 600;

const listeners = new Set<() => void>();
// F5 e o item Recarregar trazem um documento novo, que já nasce com o sinal.
let asked = isReload(globalThis.performance);
let timer: ReturnType<typeof setTimeout> | undefined;

function publish(next: boolean) {
  asked = next;
  for (const listener of listeners) listener();
}

/** Conta a partir do primeiro aviso na tela, e não do início do documento. */
function hold() {
  timer ??= setTimeout(() => {
    timer = undefined;
    publish(false);
  }, SIGNAL_MS);
}

/**
 * O usuário pediu para ler de novo: o aviso aparece na hora, mesmo que a
 * resposta chegue antes de 0,4 s, para mostrar que a recarga aconteceu.
 */
export function signalReload() {
  clearTimeout(timer);
  timer = undefined;
  publish(true);
  if (listeners.size) hold();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  if (asked) hold();
  return () => void listeners.delete(listener);
}

/** O aviso de espera está à vista: a leitura demora ou foi pedida. */
export function useNotice(waiting: boolean) {
  const late = useLate(waiting);
  return useSyncExternalStore(subscribe, () => asked) || late;
}

/** Quando o último aviso saiu; ao trocar de lugar, ele não clareia de novo. */
let leftAt = -Infinity;

/** Roda e texto da espera, num lugar que não empurra a tela. */
export function WaitNotice({
  waiting,
  text = "Lendo…",
  corner = false,
}: {
  waiting: boolean;
  text?: Text;
  /** No canto do título, onde a tela não tem indicadores. */
  corner?: boolean;
}) {
  const t = useText();
  const visible = useNotice(waiting);
  const notice = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    if (!visible) return;
    if (notice.current && performance.now() - leftAt > 100)
      appear([notice.current]);
    return () => {
      leftAt = performance.now();
    };
  }, [visible]);
  if (!visible) return null;
  return (
    <span
      ref={notice}
      className="wait-notice"
      data-corner={corner || undefined}
      role="status"
    >
      <LoaderCircle size={20} className="eq-saving" aria-hidden />
      {t(text)}
    </span>
  );
}

/** O que mostra um valor lido do aparelho. */
const VALUES = [
  ".astro-value",
  ".astro-scale > span",
  ".astro-rail > :is(span, i)",
  ".astro-battery",
  ".alloy-select",
  ".settings-switch",
  ".eq-slot-text",
  "input[type=range]",
  "dd",
].join();

/** Muda quando o valor exibido muda; o que já estava certo não pisca. */
function shown(element: Element) {
  const input =
    element instanceof HTMLInputElement
      ? element
      : element
          .closest(".astro-slider-track")
          ?.querySelector<HTMLInputElement>("input");
  return input
    ? `${input.getAttribute("aria-valuetext")}|${input.value}`
    : element.textContent;
}

interface PageMotionProps {
  /** Elemento cujos filhos são os blocos da tela. */
  root: RefObject<HTMLElement | null>;
  /** À espera da primeira leitura. */
  waiting?: boolean;
  /** Muda quando um aviso entra ou sai. */
  notices?: string;
}

interface Before {
  values: Map<Element, string | null> | null;
  blocks: Map<Element, number> | null;
}

/**
 * Movimento da leitura (REF-086): os valores que chegam clareiam no lugar e,
 * quando um aviso entra ou sai, os blocos deslizam até o novo lugar. Não
 * desenha nada; é uma classe pelo mesmo motivo de `CardMotion`.
 */
export class PageMotion extends Component<PageMotionProps> {
  override getSnapshotBeforeUpdate(previous: PageMotionProps): Before | null {
    const { root, waiting, notices } = this.props;
    const arrived = previous.waiting && !waiting;
    const moved = previous.notices !== notices;
    if (!root.current || (!arrived && !moved) || !motionOn()) return null;
    return {
      values: arrived
        ? new Map(
            [...root.current.querySelectorAll(VALUES)].map((value) => [
              value,
              shown(value),
            ]),
          )
        : null,
      blocks: moved
        ? new Map(
            [...root.current.children].map((block) => [
              block,
              block.getBoundingClientRect().y,
            ]),
          )
        : null,
    };
  }

  override componentDidUpdate(
    _props: PageMotionProps,
    _state: unknown,
    before: Before | null,
  ) {
    const root = this.props.root.current;
    if (!root || !before) return;
    const { values, blocks } = before;
    if (values)
      appear(
        [...root.querySelectorAll(VALUES)].filter(
          (value) => !values.has(value) || values.get(value) !== shown(value),
        ),
      );
    if (!blocks) return;
    // Mede tudo antes de animar, para o navegador calcular o layout uma vez só.
    const now = [...root.children].map(
      (block) => [block, block.getBoundingClientRect().y] as const,
    );
    for (const [block, y] of now) {
      const old = blocks.get(block);
      if (old === undefined) appear([block]);
      else if (Math.abs(old - y) >= 1) glide(block, old - y);
    }
  }

  override render() {
    return null;
  }
}
