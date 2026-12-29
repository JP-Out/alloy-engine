import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import {
  VATA_EFFECTS,
  type DeviceId,
  type VataIntent,
  type VataState,
} from "../../lib/contracts";
import { signalReload } from "../../lib/wait";

/** Efeito lido por último em cada teclado: dá a forma da próxima espera. */
const lastModes = new Map<DeviceId, number>();

/**
 * O mesmo efeito, guardado entre aberturas (REF-093). Uma chave só: sem serial
 * USB, a identidade do teclado não sobrevive à sessão. Não é o estado do
 * teclado: decide só quais controles a espera desenha, com "—".
 */
const MODE_KEY = "alloy-engine:vata-effect";

function storedMode() {
  try {
    const mode = Number(window.localStorage.getItem(MODE_KEY));
    return VATA_EFFECTS.find((effect) => effect.id === mode)?.id;
  } catch {
    return undefined;
  }
}

function keepMode(id: DeviceId, mode: number) {
  lastModes.set(id, mode);
  try {
    window.localStorage.setItem(MODE_KEY, String(mode));
  } catch {
    // Sem armazenamento, a próxima abertura espera só com os campos comuns.
  }
}

interface Answer {
  generation: number;
  state: VataState | null;
  /** Última leitura confirmada, enquanto nada a desmente. */
  confirmed: VataState | null;
}

function receive(
  previous: Answer | null,
  generation: number,
  state: VataState | null,
): Answer {
  const kind = state?.read.kind;
  return {
    generation,
    state,
    confirmed:
      kind === "confirmed"
        ? state
        : kind === "reading" && previous?.generation === generation
          ? previous.confirmed
          : null,
  };
}

/** A alteração em curso é a de agora; valores e acesso, os confirmados. */
function keep(state: VataState, held: VataState): VataState {
  return {
    ...state,
    read: held.read,
    write: { ...state.write, access: state.write.access ?? held.write.access },
  };
}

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
  const [answer, setAnswer] = useState<Answer | null>(null);

  useEffect(() => {
    if (!enabled) return;
    const observation = { active: true };
    let changed = false;
    const changes = new Channel<VataState | null>((next) => {
      if (!observation.active) return;
      changed = true;
      setAnswer((previous) => receive(previous, generation, next));
    });
    const ready = invoke<VataState | null>("watch_vata", {
      id,
      generation,
      read,
      changes,
    })
      .then((initial) => {
        if (observation.active && !changed)
          setAnswer((previous) => receive(previous, generation, initial));
      })
      .catch(() => {
        if (observation.active)
          setAnswer((previous) => receive(previous, generation, null));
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

  // A resposta de outra conexão não vale para esta.
  const current = answer?.generation === generation ? answer : null;
  const state = current?.state ?? null;

  /** Pedido pelo botão: dá sinal mesmo que a resposta chegue logo. */
  const refresh = useCallback(() => {
    signalReload();
    void invoke("refresh_vata", { id, generation }).catch(() => {});
  }, [id, generation]);

  const mode =
    state?.read.kind === "confirmed"
      ? state.read.snapshot.reading.effect.id
      : null;
  useEffect(() => {
    if (mode !== null) keepMode(id, mode);
  }, [id, mode]);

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

  const reading = state?.read.kind === "reading";
  const held = reading ? (current?.confirmed ?? null) : null;
  return {
    /** Durante uma releitura, o último estado confirmado (REF-086). */
    state: !enabled ? null : held && state ? keep(state, held) : state,
    /** Ainda não há resposta para mostrar, nem anterior nem nova. */
    first: enabled && (!current || (reading && !held)),
    /** Relendo: os valores à vista são os anteriores e nada pode ser enviado. */
    rereading: enabled && held !== null,
    /** `undefined` se nenhum efeito foi lido neste computador. */
    lastMode: lastModes.get(id) ?? storedMode(),
    refresh,
    apply,
  };
}
