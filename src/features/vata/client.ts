import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { DeviceId, VataIntent, VataState } from "../../lib/contracts";

/**
 * Identidade, leitura e alteração física do VATA PRO numa geração de conexão
 * (07.3–07.5). `read` pede a leitura da iluminação (tela Iluminação);
 * Configurações só observa a identidade. A leitura é repetida ao voltar o foco
 * para a janela. `apply` envia uma intenção semântica por gesto concluído,
 * presa à revisão do snapshot confirmado; o IPC não aceita bytes HID.
 */
export function useVataState(
  id: DeviceId,
  generation: number,
  enabled: boolean,
  read: boolean,
) {
  const [state, setState] = useState<VataState | null>(null);

  useEffect(() => {
    if (!enabled) return;
    const observation = { active: true };
    let changed = false;
    const changes = new Channel<VataState | null>((next) => {
      if (!observation.active) return;
      changed = true;
      setState(next);
    });
    const ready = invoke<VataState | null>("watch_vata", {
      id,
      generation,
      read,
      changes,
    })
      .then((initial) => {
        if (observation.active && !changed) setState(initial);
      })
      .catch(() => {
        if (observation.active) setState(null);
      });
    const onFocus = () => {
      if (read && !document.hidden) {
        void invoke("refresh_vata", { id, generation }).catch(() => {});
      }
    };
    window.addEventListener("focus", onFocus);
    return () => {
      observation.active = false;
      window.removeEventListener("focus", onFocus);
      changes.onmessage = () => {};
      void ready
        .then(() => invoke("unwatch_vata", { id: changes.id }))
        .catch(() => {});
    };
  }, [id, generation, enabled, read]);

  const refresh = useCallback(() => {
    void invoke("refresh_vata", { id, generation }).catch(() => {});
  }, [id, generation]);

  const snapshot =
    state?.read.kind === "confirmed" ? state.read.snapshot.revision : null;
  const apply = useCallback(
    (intent: VataIntent) => {
      if (snapshot === null) return;
      void invoke<VataState | null>("apply_vata", {
        id,
        generation,
        revision: snapshot,
        intent,
      }).catch(() => {});
    },
    [id, generation, snapshot],
  );

  return { state: enabled ? state : null, refresh, apply };
}
