import { useEffect, useEffectEvent } from "react";
import type { DeviceId } from "../../lib/contracts.ts";
import { HISTORY_LIMIT, type Screen, type ScreenHistory } from "./history.ts";
import {
  allowsView,
  deviceViewLabels,
  homeRoute,
  primaryDeviceView,
  type Route,
} from "./routes.ts";

/**
 * Recarregar (REF-011). O item Recarregar do menu de contexto do WebKitGTK
 * recarrega o documento inteiro sem passar pelo JavaScript; F5 faz o mesmo
 * por `useReloadKey` (o WebKitGTK e o wry não têm atalho de recarga). Por isso a tela é guardada no `sessionStorage` da
 * janela quando o documento sai (`pagehide`) e só volta quando o novo
 * documento é uma recarga; uma abertura nova do aplicativo continua seguindo a
 * preferência "Restaurar a última visualização". Os dados das telas são
 * consultados de novo pela própria montagem, sem escrita física.
 */
export interface ReloadState {
  /** Tela selecionada, mesmo que a Home esteja exibida como recuperação. */
  screen: Screen;
  /** Histórico da REF-010; `null` enquanto nenhuma navegação aconteceu. */
  history: ScreenHistory | null;
  /** Rolagem da rota (por baixo das Configurações, se abertas) e do painel. */
  scroll: { route: number; settings: number };
  /** Cartão e rolagem da Home a restaurar ao voltar de um periférico. */
  home: { id: DeviceId; scrollTop: number } | null;
  /** Modo e banda do equalizador, que não passam pelo histórico. */
  equalizer: { mode: "basic" | "advanced"; band: number } | null;
  /**
   * Aparência efetiva, aplicada antes da primeira pintura por `public/boot.js`
   * e usada até as configurações responderem, para a recarga não piscar no
   * tema ou no idioma errado.
   */
  appearance: Appearance | null;
}

export interface Appearance {
  theme: "light" | "dark";
  locale: "pt-BR" | "en";
  motion: "on" | "off";
}

function parseAppearance(value: unknown): Appearance | null {
  if (!record(value)) return null;
  const { theme, locale, motion } = value;
  return (theme === "light" || theme === "dark") &&
    (locale === "pt-BR" || locale === "en") &&
    (motion === "on" || motion === "off")
    ? { theme, locale, motion }
    : null;
}

export const RELOAD_KEY = "alloy-engine:reload";
const EQ_BAND_COUNT = 5;

type NavigationTiming = Pick<Performance, "getEntriesByType">;

/** O documento atual veio de uma recarga (menu de contexto ou F5). */
export function isReload(timing: NavigationTiming | undefined) {
  try {
    const [entry] = timing?.getEntriesByType("navigation") ?? [];
    return (
      (entry as PerformanceNavigationTiming | undefined)?.type === "reload"
    );
  } catch {
    return false;
  }
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function offset(value: unknown) {
  return typeof value === "number" && Number.isFinite(value) && value > 0
    ? value
    : 0;
}

function parseRoute(value: unknown): Route | null {
  if (!record(value)) return null;
  if (value.kind === "home") return homeRoute;
  const { id, model, displayName, view } = value;
  if (
    value.kind !== "device" ||
    typeof id !== "string" ||
    typeof displayName !== "string" ||
    typeof model !== "string" ||
    !Object.hasOwn(primaryDeviceView, model) ||
    typeof view !== "string" ||
    !Object.hasOwn(deviceViewLabels, view)
  )
    return null;
  const route = {
    kind: "device",
    id,
    model: model as keyof typeof primaryDeviceView,
    displayName,
    view: view as keyof typeof deviceViewLabels,
  } as const;
  return allowsView(route.model, route.view) ? route : null;
}

function parseScreen(value: unknown): Screen | null {
  if (!record(value) || typeof value.settings !== "boolean") return null;
  const route = parseRoute(value.route);
  return route ? { route, settings: value.settings } : null;
}

function parseHistory(value: unknown): ScreenHistory | null | undefined {
  if (value === null) return null;
  if (!record(value) || !Array.isArray(value.entries)) return undefined;
  const entries = value.entries.map(parseScreen);
  const { index } = value;
  if (
    entries.length === 0 ||
    entries.length > HISTORY_LIMIT ||
    entries.some((entry) => entry === null) ||
    typeof index !== "number" ||
    !Number.isInteger(index) ||
    index < 0 ||
    index >= entries.length
  )
    return undefined;
  return { entries: entries as Screen[], index };
}

/** Valida o que foi guardado; qualquer dúvida descarta a restauração. */
export function parseReload(text: string | null): ReloadState | null {
  if (!text) return null;
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (!record(value)) return null;
  const screen = parseScreen(value.screen);
  const history = parseHistory(value.history);
  if (!screen || history === undefined) return null;
  const scroll = record(value.scroll) ? value.scroll : {};
  const home =
    record(value.home) && typeof value.home.id === "string"
      ? { id: value.home.id, scrollTop: offset(value.home.scrollTop) }
      : null;
  const equalizer =
    record(value.equalizer) &&
    (value.equalizer.mode === "basic" || value.equalizer.mode === "advanced") &&
    typeof value.equalizer.band === "number" &&
    Number.isInteger(value.equalizer.band) &&
    value.equalizer.band >= 0 &&
    value.equalizer.band < EQ_BAND_COUNT
      ? {
          mode: value.equalizer.mode as "basic" | "advanced",
          band: value.equalizer.band,
        }
      : null;
  return {
    screen,
    history,
    scroll: { route: offset(scroll.route), settings: offset(scroll.settings) },
    home,
    equalizer,
    appearance: parseAppearance(value.appearance),
  };
}

/** Estado a restaurar, só quando o documento atual é uma recarga. */
export function readReload(
  storage: Pick<Storage, "getItem"> | undefined,
  timing: NavigationTiming | undefined,
): ReloadState | null {
  if (!isReload(timing)) return null;
  try {
    return parseReload(storage?.getItem(RELOAD_KEY) ?? null);
  } catch {
    return null;
  }
}

export function saveReload(
  storage: Pick<Storage, "setItem"> | undefined,
  state: ReloadState,
) {
  try {
    storage?.setItem(RELOAD_KEY, JSON.stringify(state));
  } catch {
    // Sem armazenamento da sessão, a recarga volta à abertura normal.
  }
}

function sessionStore() {
  try {
    return window.sessionStorage;
  } catch {
    return undefined;
  }
}

/**
 * Aparência deixada pelo documento anterior, lida à parte da tela e pelo
 * mesmo critério de `public/boot.js`: vale se o conjunto for válido, mesmo
 * que a tela guardada seja descartada, para o App não contrariar o primeiro
 * quadro pintado pelo script.
 */
export function readAppearance(
  storage: Pick<Storage, "getItem"> | undefined,
  timing: NavigationTiming | undefined,
): Appearance | null {
  if (!isReload(timing)) return null;
  try {
    const value: unknown = JSON.parse(storage?.getItem(RELOAD_KEY) ?? "null");
    return record(value) ? parseAppearance(value.appearance) : null;
  } catch {
    return null;
  }
}

export function reloadedAppearance() {
  return readAppearance(
    sessionStore(),
    typeof performance === "undefined" ? undefined : performance,
  );
}

/** O documento atual da janela veio de uma recarga. */
export function documentReloaded() {
  return isReload(typeof performance === "undefined" ? undefined : performance);
}

/** Estado deixado pelo documento anterior, se este for uma recarga. */
export function reloadedState() {
  return readReload(
    sessionStore(),
    typeof performance === "undefined" ? undefined : performance,
  );
}

/** Guarda a tela atual quando o documento sai, inclusive por recarga. */
export function useReloadMemory(capture: () => ReloadState) {
  const save = useEffectEvent(() => saveReload(sessionStore(), capture()));
  useEffect(() => {
    window.addEventListener("pagehide", save);
    return () => window.removeEventListener("pagehide", save);
  }, []);
}

/**
 * Aplica uma rolagem restaurada assim que o conteúdo, carregado aos poucos,
 * tiver altura para ela. Desiste se o usuário rolar, clicar ou teclar antes,
 * ou depois de alguns segundos. `onSettle` avisa quando a espera termina por
 * conta própria (aplicada, cedida ou esgotada); a função devolvida cancela a
 * espera sem esse aviso.
 */
export function holdScroll(
  element: HTMLElement,
  top: number,
  { limit = 3000, onSettle }: { limit?: number; onSettle?: () => void } = {},
) {
  const view = element.ownerDocument.defaultView;
  if (top <= 0 || !view) {
    onSettle?.();
    return () => {};
  }
  const started = Date.now();
  let frame = 0;
  const interactions = ["wheel", "pointerdown", "keydown", "touchstart"];
  function cancel() {
    view!.cancelAnimationFrame(frame);
    for (const type of interactions)
      view!.removeEventListener(type, settle, true);
  }
  function settle() {
    cancel();
    onSettle?.();
  }
  function attempt() {
    if (!element.isConnected) return settle();
    if (element.scrollHeight - element.clientHeight >= top) {
      element.scrollTop = top;
      return settle();
    }
    if (Date.now() - started >= limit) return settle();
    frame = view!.requestAnimationFrame(attempt);
  }
  for (const type of interactions) view.addEventListener(type, settle, true);
  attempt();
  return cancel;
}

type ReloadKey = Pick<
  KeyboardEvent,
  | "key"
  | "repeat"
  | "defaultPrevented"
  | "altKey"
  | "ctrlKey"
  | "metaKey"
  | "shiftKey"
>;

/**
 * F5 recarrega como o item Recarregar do menu de contexto (pedido do usuário
 * na validação da REF-011): o WebKitGTK e o wry não têm esse atalho. Só a
 * tecla sozinha e o primeiro acionamento; a repetição de tecla presa não
 * recarrega em sequência.
 */
export function reloadKey(event: ReloadKey) {
  return (
    event.key === "F5" &&
    !event.repeat &&
    !event.defaultPrevented &&
    !event.altKey &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.shiftKey
  );
}

export function useReloadKey(reload = () => window.location.reload()) {
  const run = useEffectEvent(reload);
  useEffect(() => {
    function listener(event: KeyboardEvent) {
      if (!reloadKey(event)) return;
      event.preventDefault();
      run();
    }
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
}
