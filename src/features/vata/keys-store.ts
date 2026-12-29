import { useCallback, useSyncExternalStore } from "react";
import type { KeysDraft } from "./keys";

/**
 * Cores escolhidas e ainda não gravadas, por dispositivo e só em memória.
 * Sobrevivem à releitura, à reconexão e à troca de tela; só o botão as grava.
 */
const drafts = new Map<string, KeysDraft>();
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useKeysDraft(id: string) {
  const draft = useSyncExternalStore(subscribe, () => drafts.get(id) ?? null);
  const set = useCallback(
    (change: (previous: KeysDraft | null) => KeysDraft | null) => {
      const previous = drafts.get(id) ?? null;
      const next = change(previous);
      if (next === previous) return;
      if (next) drafts.set(id, next);
      else drafts.delete(id);
      listeners.forEach((listener) => listener());
    },
    [id],
  );
  return [draft, set] as const;
}

/** Há cores escolhidas que ainda não foram gravadas em algum teclado. */
export function usePendingKeys() {
  return useSyncExternalStore(subscribe, () => drafts.size > 0);
}

/** Usado pelos testes para isolar casos. */
export function resetKeysDrafts() {
  drafts.clear();
  listeners.forEach((listener) => listener());
}
