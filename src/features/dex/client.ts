import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import type { DeviceId, DexIntent, DexSnapshot } from "../../lib/contracts";

/** Tempo em que "Gravado" fica à vista, como no Equalizador. */
const SAVED_TIME = 4000;

/**
 * Leitura e ajuste do mouse numa geração de conexão. Cada gesto concluído vale
 * na hora; a memória só muda em `save`, pelo botão. A leitura é repetida ao
 * voltar o foco, sem reaplicar nada.
 */
export function useDex(id: DeviceId, generation: number, enabled: boolean) {
  const [snapshot, setSnapshot] = useState<DexSnapshot | null>(null);
  // Conexão que já respondeu, com ou sem leitura.
  const [answered, setAnswered] = useState<number | null>(null);
  const [saved, setSaved] = useState(false);
  // Com a janela oculta, o mouse não é consultado no ritmo da tela aberta.
  const [hidden, setHidden] = useState(() => document.hidden);
  const latest = useRef<DexSnapshot | null>(null);
  // Um pedido por vez: cada gesto parte da revisão que o anterior deixou.
  const queue = useRef(Promise.resolve());

  const receive = useCallback((next: DexSnapshot | null) => {
    const previous = latest.current;
    if (previous && next && next.revision < previous.revision) return;
    latest.current = next;
    setSnapshot(next);
    if (previous?.save === "saving" && next?.save === "idle") setSaved(true);
    else if (next?.save !== "idle") setSaved(false);
  }, []);

  useEffect(() => {
    if (!saved) return;
    const timer = setTimeout(() => setSaved(false), SAVED_TIME);
    return () => clearTimeout(timer);
  }, [saved]);

  useEffect(() => {
    const sync = () => setHidden(document.hidden);
    document.addEventListener("visibilitychange", sync);
    return () => document.removeEventListener("visibilitychange", sync);
  }, []);

  useEffect(() => {
    if (!enabled || hidden) return;
    const observation = { active: true };
    const accept = (next: DexSnapshot | null) => {
      if (!observation.active) return;
      receive(next);
      setAnswered(generation);
    };
    const changes = new Channel<DexSnapshot | null>(accept);
    const ready = invoke<DexSnapshot | null>("watch_dex", {
      id,
      generation,
      changes,
    })
      .then(accept)
      .catch(() => accept(null));
    const onFocus = () => {
      if (!document.hidden)
        void invoke("refresh_dex", { id, generation }).catch(() => {});
    };
    window.addEventListener("focus", onFocus);
    return () => {
      observation.active = false;
      window.removeEventListener("focus", onFocus);
      changes.onmessage = () => {};
      void ready
        .then(() => invoke("unwatch_dex", { id: changes.id }))
        .catch(() => {});
    };
  }, [id, generation, enabled, hidden, receive]);

  const send = useCallback(
    (command: "apply_dex" | "save_dex", request: { intent?: DexIntent }) => {
      const sent = queue.current.then(async () => {
        const revision = latest.current?.revision;
        if (revision === undefined) return;
        try {
          receive(
            await invoke<DexSnapshot | null>(command, {
              id,
              generation,
              revision,
              ...request,
            }),
          );
        } catch {
          // Sem resposta do aplicativo, a tela fica com a última leitura.
        }
      });
      queue.current = sent;
      return sent;
    },
    [id, generation, receive],
  );
  const apply = useCallback(
    (intent: DexIntent) => send("apply_dex", { intent }),
    [send],
  );
  const save = useCallback(() => send("save_dex", {}), [send]);

  return {
    snapshot,
    waiting: enabled && answered !== generation,
    saved,
    apply,
    save,
  };
}
