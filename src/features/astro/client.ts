import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  CONTRACT_VERSION,
  type AstroIntent,
  type AstroResult,
  type AstroSnapshot,
  type DeviceId,
} from "../../lib/contracts";
import type { Text } from "../../lib/i18n";

const feedback = {
  rejected: "A alteração não foi aplicada.",
  conflict: "O estado mudou. Confira o valor atual e tente novamente.",
  partial: "A alteração foi parcial. Verifique os valores atuais.",
  unknown: "Não foi possível confirmar a alteração.",
} as const satisfies Record<string, Text>;

export function useAstro(id: DeviceId, generation: number) {
  const current = useRef<AstroSnapshot | null>(null);
  const operation = useRef(0);
  const session = useRef<{ active: boolean } | null>(null);
  const [snapshot, setSnapshot] = useState<AstroSnapshot | null>(null);
  const [error, setError] = useState<Text | null>(null);
  const [busy, setBusy] = useState(false);
  const receive = useCallback(
    (next: AstroSnapshot | null) => {
      if (!next) {
        current.current = null;
        setSnapshot(null);
        return;
      }
      if (
        next.contractVersion !== CONTRACT_VERSION ||
        next.id !== id ||
        next.generation !== generation ||
        (current.current && current.current.revision >= next.revision)
      ) {
        return;
      }
      current.current = next;
      setSnapshot(next);
    },
    [id, generation],
  );
  useEffect(() => {
    const observation = { active: true };
    session.current = observation;
    let changed = false;
    const changes = new Channel<AstroSnapshot | null>((next) => {
      if (!observation.active) return;
      changed = true;
      receive(next);
    });
    const ready = invoke<AstroSnapshot | null>("watch_astro", {
      id,
      generation,
      changes,
    })
      .then((initial) => {
        if (observation.active && !changed) receive(initial);
      })
      .catch(() => {
        if (observation.active) setError("A leitura do dispositivo falhou.");
      });
    return () => {
      observation.active = false;
      changes.onmessage = () => {};
      void ready
        .then(() => invoke("unwatch_astro", { id: changes.id }))
        .catch(() => {});
    };
  }, [id, generation, receive]);

  async function apply(
    intent: (confirmed: AstroSnapshot) => AstroIntent | null,
  ) {
    const confirmed = current.current;
    if (!confirmed || operation.current !== 0) return false;
    const next = intent(confirmed);
    if (!next) return false;
    const context = session.current;
    const operationId = ++operationSequence;
    operation.current = operationId;
    setBusy(true);
    setError(null);
    try {
      const result = await invoke<AstroResult>("apply_astro", {
        request: {
          contractVersion: CONTRACT_VERSION,
          id,
          generation,
          hidGeneration: confirmed.hidGeneration,
          revision: confirmed.revision,
          operationId,
          intent: next,
        },
      });
      if (!context?.active || result.operationId !== operationId) return false;
      if (result.snapshot) receive(result.snapshot);
      if (result.outcome !== "confirmed") setError(feedback[result.outcome]);
      return result.outcome === "confirmed";
    } catch {
      if (context?.active) setError("Não foi possível confirmar a alteração.");
      return false;
    } finally {
      operation.current = 0;
      if (context?.active) setBusy(false);
    }
  }

  return { snapshot, busy, error, apply };
}

let operationSequence = 0;
