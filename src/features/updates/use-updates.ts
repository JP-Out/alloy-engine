import { useCallback, useEffect, useState } from "react";
import type { UpdateStatus } from "../../lib/contracts";
import {
  applyUpdate,
  cancelUpdate,
  dismissFailedUpdate,
  searchUpdates,
  setAutomaticUpdates,
  watchUpdates,
} from "../../lib/ipc";
import { noticed } from "./model";

/**
 * Atualização pelo próprio Alloy (REF-089). Abrir este canal também prova ao
 * backend que a versão em execução abriu, então fica no App, uma vez só.
 */
export function useUpdates() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  /** O último pedido para reiniciar foi recusado; nada mudou. */
  const [refused, setRefused] = useState(false);
  useEffect(() => {
    const watch = watchUpdates((next) => {
      setStatus(next);
      // A recusa é daquela versão pronta; outra situação a encerra.
      if (!noticed(next)) setRefused(false);
    });
    return () => watch.close();
  }, []);
  const apply = useCallback(() => {
    setRefused(false);
    applyUpdate().catch(() => setRefused(true));
  }, []);
  const search = useCallback(() => {
    setRefused(false);
    void searchUpdates().catch(() => undefined);
  }, []);
  return {
    status,
    refused,
    apply,
    search,
    cancel: () => void cancelUpdate().catch(() => undefined),
    dismiss: () => void dismissFailedUpdate().catch(() => undefined),
    setAutomatic: (value: boolean) =>
      void setAutomaticUpdates(value).catch(() => undefined),
  };
}

export type UpdateStore = ReturnType<typeof useUpdates>;
