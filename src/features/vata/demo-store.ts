import { useCallback, useSyncExternalStore } from "react";
import { initialDraft, type LightingDraft } from "./model";

/**
 * Rascunho de demonstração por dispositivo, só em memória. Sobrevive à troca
 * entre Iluminação e Configurações, mas nunca é gravado nem enviado ao teclado.
 */
const drafts = new Map<string, LightingDraft>();
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useDemoDraft(id: string) {
  const draft = useSyncExternalStore(
    subscribe,
    () => drafts.get(id) ?? initialDraft,
  );
  const update = useCallback(
    (change: (previous: LightingDraft) => LightingDraft) => {
      drafts.set(id, change(drafts.get(id) ?? initialDraft));
      listeners.forEach((listener) => listener());
    },
    [id],
  );
  return [draft, update] as const;
}

/** Usado pelos testes para isolar casos. */
export function resetDemoDrafts() {
  drafts.clear();
  listeners.forEach((listener) => listener());
}
