import type { Route } from "./routes";

/**
 * Histórico de telas da janela (REF-010). Uma tela é uma rota com ou sem as
 * Configurações globais abertas sobre ela; as seções internas e a rolagem não
 * criam entradas. Novos destinos descartam o avanço, como num navegador.
 */
export interface Screen {
  route: Route;
  settings: boolean;
}

export interface ScreenHistory {
  entries: readonly Screen[];
  index: number;
}

export type HistoryStep = "back" | "forward";

export const HISTORY_LIMIT = 50;

export function sameRoute(a: Route, b: Route) {
  if (a.kind === "home" || b.kind === "home") return a.kind === b.kind;
  return a.id === b.id && a.view === b.view;
}

export function sameScreen(a: Screen, b: Screen) {
  return a.settings === b.settings && sameRoute(a.route, b.route);
}

export function startHistory(screen: Screen): ScreenHistory {
  return { entries: [screen], index: 0 };
}

/** Acessa um novo destino: descarta o avanço e limita o tamanho. */
export function pushScreen(
  history: ScreenHistory,
  screen: Screen,
): ScreenHistory {
  const current = history.entries[history.index];
  const kept = history.entries.slice(0, history.index + 1);
  if (current && sameScreen(current, screen)) {
    return { entries: [...kept.slice(0, -1), screen], index: kept.length - 1 };
  }
  const entries = [...kept, screen].slice(-HISTORY_LIMIT);
  return { entries, index: entries.length - 1 };
}

/**
 * Retorno de nível (seta, Esc e fechar as Configurações). Se a entrada
 * anterior já é o destino, volta a ela e preserva o avanço, como o botão
 * Voltar; senão, o destino entra como um acesso novo.
 */
export function returnTo(
  history: ScreenHistory,
  screen: Screen,
): ScreenHistory {
  const previous = history.entries[history.index - 1];
  if (previous && sameScreen(previous, screen)) {
    return { entries: history.entries, index: history.index - 1 };
  }
  return pushScreen(history, screen);
}

/**
 * Percorre o histórico na direção pedida, pulando telas que deixaram de
 * existir e as iguais à exibida. Sem destino, devolve `null` e nada muda.
 */
export function stepHistory(
  history: ScreenHistory,
  step: HistoryStep,
  current: Screen,
  available: (screen: Screen) => boolean,
): { history: ScreenHistory; screen: Screen } | null {
  const delta = step === "back" ? -1 : 1;
  for (
    let index = history.index + delta;
    index >= 0 && index < history.entries.length;
    index += delta
  ) {
    const screen = history.entries[index];
    if (screen && !sameScreen(screen, current) && available(screen)) {
      return { history: { entries: history.entries, index }, screen };
    }
  }
  return null;
}
