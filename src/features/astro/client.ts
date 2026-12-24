import { Channel, invoke } from "@tauri-apps/api/core";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import {
  ASTRO_AUDIO_UPDATE_INTERVAL_MS,
  CONTRACT_VERSION,
  type AstroActivity,
  type AstroIntent,
  type AstroMeterFrame,
  type AstroResult,
  type AstroSnapshot,
  type AudioRole,
  type DeviceId,
  type PendingNative,
} from "../../lib/contracts";
import type { Text } from "../../lib/i18n";
import { acceptsAstroSnapshot } from "./model";
import { onlySaveChanged, saveLocks } from "./settings-save-state";
import { AstroRequests, type AstroView } from "./requests";

const feedback = {
  rejected: "A alteração não foi aplicada.",
  conflict: "O estado mudou. Confira o valor atual e tente novamente.",
  partial: "A alteração foi parcial. Verifique os valores atuais.",
  unknown: "Não foi possível confirmar a alteração.",
} as const satisfies Record<string, Text>;

let announced: Promise<unknown> = Promise.resolve();

export function setAstroActivity(activity: AstroActivity) {
  announced = invoke("set_astro_activity", { activity }).catch(() => {});
}

/** Espera o backend saber qual tela está aberta. */
export const astroActivity = () => announced;

type AstroControl =
  AudioRole | "balance" | "mic_mute" | "sidetone" | "noise_gate" | "alerts";

export function useAstro(
  id: DeviceId,
  generation: number,
  view: AstroView | null,
) {
  const current = useRef<AstroSnapshot | null>(null);
  const operation = useRef(0);
  const session = useRef<{ active: boolean } | null>(null);
  const [snapshot, setSnapshot] = useState<AstroSnapshot | null>(null);
  const [error, setError] = useState<Text | null>(null);
  const [loading, setLoading] = useState(true);
  const [interaction, setInteraction] = useState({ view, revision: 0 });
  // Counts the saves that locked the headset settings: only their gestures end.
  const [locks, setLocks] = useState(0);
  const adjusting = useRef<number | null>(null);
  if (interaction.view !== view) {
    setInteraction({ view, revision: interaction.revision + 1 });
  }
  const [requests] = useState(
    () =>
      new AstroRequests(
        ASTRO_AUDIO_UPDATE_INTERVAL_MS,
        {
          now: () => performance.now(),
          schedule: (task, delay) => window.setTimeout(task, delay),
          cancel: (timer: number) => window.clearTimeout(timer),
        },
        () => !document.hidden,
      ),
  );
  const invalidateIntents = useCallback(() => {
    requests.invalidate();
    setInteraction((current) => ({
      ...current,
      revision: current.revision + 1,
    }));
  }, [requests]);

  useLayoutEffect(() => {
    requests.setView(view);
  }, [requests, view]);
  useLayoutEffect(
    () => () => {
      requests.setView(null);
    },
    [requests],
  );
  const receive = useCallback(
    (next: AstroSnapshot | null, fromResult = false) => {
      if (!next) {
        if (current.current) invalidateIntents();
        current.current = null;
        setSnapshot(null);
        return;
      }
      if (next.contractVersion !== CONTRACT_VERSION) {
        current.current = null;
        setSnapshot(null);
        setError("Falha ao ler o dispositivo.");
        invalidateIntents();
        return;
      }
      if (
        !acceptsAstroSnapshot(current.current, next, {
          version: CONTRACT_VERSION,
          id,
          generation,
        })
      )
        return;
      if (
        current.current &&
        !fromResult &&
        next.confirmedOperationId !== operation.current &&
        !onlySaveChanged(current.current, next)
      )
        invalidateIntents();
      if (
        saveLocks(next.settingsSave) &&
        !saveLocks(current.current?.settingsSave)
      ) {
        for (const control of nativeControls) requests.cancel(control);
        setLocks((count) => count + 1);
      }
      current.current = next;
      setSnapshot(next);
    },
    [id, generation, invalidateIntents, requests],
  );
  useEffect(() => {
    const observation = { active: true };
    session.current = observation;
    function onVisibilityChange() {
      if (document.hidden) invalidateIntents();
    }
    document.addEventListener("visibilitychange", onVisibilityChange);
    let changed = false;
    const changes = new Channel<AstroSnapshot | null>((next) => {
      if (!observation.active) return;
      changed = true;
      setLoading(false);
      receive(next);
    });
    const ready = invoke<AstroSnapshot | null>("watch_astro", {
      id,
      generation,
      changes,
    })
      .then((initial) => {
        if (observation.active && !changed) {
          setLoading(false);
          receive(initial);
        }
      })
      .catch(() => {
        if (observation.active) {
          setLoading(false);
          setError("Falha ao ler o dispositivo.");
        }
      });
    return () => {
      observation.active = false;
      document.removeEventListener("visibilitychange", onVisibilityChange);
      changes.onmessage = () => {};
      void ready
        .then(() => invoke("unwatch_astro", { id: changes.id }))
        .catch(() => {});
    };
  }, [id, generation, invalidateIntents, receive]);

  function apply(
    control: AstroControl,
    intent: (confirmed: AstroSnapshot) => AstroIntent | null,
    continuous = false,
  ) {
    if (view === null) return Promise.resolve(false);
    return requests.submit(view, control, continuous, async (isCurrent) => {
      const context = session.current;
      const confirmed = current.current;
      if (!context?.active || !confirmed || !isCurrent()) return false;
      const next = intent(confirmed);
      if (!next) {
        setError(feedback.conflict);
        return false;
      }
      const operationId = ++operationSequence;
      operation.current = operationId;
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
        if (!context.active) return false;
        if (result.operationId !== operationId)
          throw new Error("Resultado ASTRO sem correlação.");
        if (result.snapshot) receive(result.snapshot, true);
        if (result.outcome !== "confirmed" && isCurrent()) {
          invalidateIntents();
          setError(feedback[result.outcome]);
        }
        return result.outcome === "confirmed";
      } catch {
        if (context.active && isCurrent()) {
          invalidateIntents();
          setError(feedback.unknown);
        }
        return false;
      } finally {
        operation.current = 0;
      }
    });
  }

  const setAdjusting = useCallback((active: boolean) => {
    if (adjusting.current !== null) window.clearInterval(adjusting.current);
    adjusting.current = null;
    if (!active) return;
    const postpone = () =>
      void invoke("postpone_astro_save").catch(() => undefined);
    postpone();
    adjusting.current = window.setInterval(postpone, ADJUSTING_INTERVAL_MS);
  }, []);
  // A gesture that ended without its last event must not hold the save.
  useEffect(
    () => () => setAdjusting(false),
    [setAdjusting, interaction.revision, locks],
  );

  async function saveSettings(settings: PendingNative[]) {
    const confirmed = current.current;
    if (!confirmed) return;
    setError(null);
    try {
      await invoke("save_astro_settings", {
        id,
        generation,
        hidGeneration: confirmed.hidGeneration,
        accepted: settings,
      });
    } catch {
      if (session.current?.active) setError("A alteração não foi aplicada.");
    }
  }

  return {
    snapshot,
    error,
    loading,
    interactionRevision: interaction.revision,
    /** Both counters only grow, so an earlier value never comes back. */
    settingsRevision: interaction.revision + locks,
    setAdjusting,
    saveSettings,
    apply,
    cancel: (control: AstroControl) => requests.cancel(control),
  };
}

let operationSequence = 0;

/** How often a gesture tells the backend that the setting is still changing:
 * well under the wait of the automatic save (REF-058). */
const ADJUSTING_INTERVAL_MS = 2_000;
const nativeControls = ["sidetone", "noise_gate", "alerts"] as const;

export function useAstroMeter(
  snapshot: AstroSnapshot | null,
  instance: number | undefined,
  visible: boolean,
) {
  const id = snapshot?.id;
  const generation = snapshot?.generation;
  const active = useRef<Channel<AstroMeterFrame> | null>(null);
  const [frame, setFrame] = useState<AstroMeterFrame>({ state: "stopped" });
  const available =
    visible && !!snapshot?.meterAvailable && instance !== undefined;

  const disconnect = useCallback(() => {
    const changes = active.current;
    if (!changes) return;
    changes.onmessage = () => {};
    active.current = null;
    setFrame({ state: "stopped" });
    void invoke("stop_astro_meter", { channelId: changes.id }).catch(() => {});
  }, []);

  useLayoutEffect(
    () => disconnect,
    [id, generation, instance, visible, disconnect],
  );

  async function toggle() {
    if (active.current) {
      disconnect();
      return;
    }
    if (!available || !id || generation === undefined) return;
    const changes = new Channel<AstroMeterFrame>((next) => {
      if (active.current !== changes) return;
      setFrame(next);
      if (next.state === "stopped" || next.state === "unavailable") {
        active.current = null;
        changes.onmessage = () => {};
      }
    });
    active.current = changes;
    setFrame({ state: "waiting" });
    try {
      if (
        await invoke<boolean>("start_astro_meter", {
          id,
          generation,
          instance,
          changes,
        })
      ) {
        // A navigation may have reached the backend while the command was pending.
        if (active.current !== changes) {
          await invoke("stop_astro_meter", { channelId: changes.id });
        }
        return;
      }
    } catch {
      // A failed IPC must also disarm the backend.
      void invoke("stop_astro_meter", { channelId: changes.id }).catch(
        () => {},
      );
    }
    if (active.current === changes) {
      changes.onmessage = () => {};
      active.current = null;
      setFrame({ state: "unavailable" });
    }
  }

  return {
    frame: visible ? frame : ({ state: "stopped" } as const),
    available,
    toggle,
  };
}
