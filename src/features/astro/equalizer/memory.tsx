import { HardDrive, RefreshCw } from "lucide-react";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import { Button } from "../../../components/ui/button";
import type {
  DeviceSnapshot,
  EqMemoryIntent,
  EqMemorySnapshot,
  EqPhysicalIntent,
  EqSlotValues,
} from "../../../lib/contracts";
import { errorText, useText, type Text } from "../../../lib/i18n";
import { SettingsDialog } from "../../settings/controls";
import {
  changeEqMemory,
  readEqMemory,
  simulateEqMemory,
} from "../equalizer-ipc";
import { sameBands } from "./model";

type Pending = {
  revision: number;
  intent: EqMemoryIntent | EqPhysicalIntent;
};

const physicalName = /^[ -~]{0,11}$/;

export function SlotMemory({
  device,
  demo,
  active,
  selected,
  draft,
  baseline,
  onInspect,
}: {
  device: DeviceSnapshot | undefined;
  demo: boolean;
  active: boolean;
  selected: string | undefined;
  draft: EqSlotValues | undefined;
  baseline: EqSlotValues | undefined;
  onInspect: (key: string, values: EqSlotValues) => void;
}) {
  const t = useText();
  const [state, setState] = useState<EqMemorySnapshot | null>(null);
  const [lastConfirmed, setLastConfirmed] = useState<{
    snapshot: EqMemorySnapshot;
    at: Date;
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [destination, setDestination] = useState(2);
  const [bank, setBank] = useState<"active" | "saved">("saved");
  const [pending, setPending] = useState<Pending | null>(null);
  const intent = pending?.intent;
  const observing = useRef<Promise<void> | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [error, setError] = useState<Text | null>(null);
  const memory = demo ? state?.memory : lastConfirmed?.snapshot.memory;
  const prefix = `slot:${device?.id}:${device?.generation}:${device?.hidGeneration}:`;
  const [slotText, bankKey] = selected?.startsWith(prefix)
    ? selected.slice(prefix.length).split(":")
    : [];
  const newest =
    memory?.slots[Number(slotText) - 1]?.[
      bankKey === "active" ? "active" : "saved"
    ];
  const changed =
    baseline &&
    newest &&
    (newest.name !== baseline.name || !sameBands(newest.bands, baseline.bands));

  const target = memory?.slots[destination - 1];
  const canChange =
    !demo && Boolean(state?.writable) && !state?.recovery?.interrupted;
  const canEditTarget = canChange && memory?.activeSlot !== destination;
  const canRename =
    canEditTarget && state?.renameableSlots.includes(destination);

  function accept(next: EqMemorySnapshot, manual: boolean) {
    setState(next);
    if (
      next.memory &&
      (manual || next.revision !== lastConfirmed?.snapshot.revision)
    ) {
      setLastConfirmed({ snapshot: next, at: new Date() });
    }
  }

  const observe = useEffectEvent(() => {
    if (!device || !active || observing.current) return;
    observing.current = readEqMemory(device.id, device.generation, true)
      .then((next) => accept(next, false))
      .catch((reason: unknown) => {
        setState(null);
        setError(errorText(reason));
      })
      .finally(() => {
        observing.current = null;
      });
  });

  const monitor =
    !demo &&
    active &&
    Boolean(lastConfirmed) &&
    (state?.availability === "available" || state?.availability === "stale");
  useEffect(() => {
    if (!monitor || busy || pending) return;
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") observe();
    }, 2000);
    return () => window.clearInterval(timer);
  }, [monitor, busy, pending]);

  function prepare(intent: Pending["intent"]) {
    if (state?.revision != null)
      setPending({ revision: state.revision, intent });
  }

  async function read() {
    if (!device || busy || !active) return;
    setBusy(true);
    setConfirmed(false);
    setError(null);
    try {
      await observing.current;
      accept(await readEqMemory(device.id, device.generation), true);
    } catch (reason) {
      setState(null);
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  async function confirm() {
    if (!pending || !device || !active || busy) return;
    const { revision, intent } = pending;
    setBusy(true);
    setConfirmed(false);
    setError(null);
    try {
      await observing.current;
      if (demo) {
        if (
          intent.kind === "apply_bands" ||
          intent.kind === "rename" ||
          intent.kind === "restore"
        )
          return;
        accept(
          await simulateEqMemory(
            device.id,
            device.generation,
            revision,
            intent,
          ),
          true,
        );
      } else {
        if (
          device.hidGeneration == null ||
          intent.kind === "apply" ||
          intent.kind === "save" ||
          intent.kind === "power_cycle"
        )
          return;
        const next = await changeEqMemory(
          device.id,
          device.generation,
          device.hidGeneration,
          revision,
          intent,
        );
        accept(next, true);
        setConfirmed(next.availability === "available");
      }
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setPending(null);
      setBusy(false);
    }
  }

  const operationLabel =
    intent &&
    ({
      activate: demo ? "Simular ativação" : "Ativar slot",
      apply: "Simular aplicação volátil",
      apply_bands: "Aplicar bandas temporariamente",
      rename: "Renomear slot temporariamente",
      restore: "Restaurar alterações do Alloy",
      save: "Simular gravação",
      power_cycle: "Simular ciclo de energia",
    }[intent.kind] as Text | undefined);

  return (
    <section className="eq-panel eq-memory" aria-busy={busy}>
      <div className="eq-toolbar">
        <h2 className="text-heading-2 font-semibold">
          {t("Memória do headset")}
          {demo && <small> · {t("Simulação")}</small>}
        </h2>
        <div className="eq-memory-actions">
          <Button
            type="button"
            disabled={!active || busy || device?.connection !== "connected"}
            onClick={() => void read()}
          >
            <RefreshCw size={16} aria-hidden />
            {t("Ler memória")}
          </Button>
          <Button
            type="button"
            disabled={!demo || !memory || busy}
            title={
              demo ? undefined : t("Gravação física indisponível nesta etapa.")
            }
            onClick={() => prepare({ kind: "save", slot: destination })}
          >
            <HardDrive size={16} aria-hidden />
            {t(demo ? "Simular gravação" : "Gravar no headset")}
          </Button>
        </div>
      </div>
      {memory && (
        <label className="eq-memory-bank">
          {t("Inspecionar")}
          <select
            value={bank}
            onChange={(event) =>
              setBank(event.target.value === "active" ? "active" : "saved")
            }
          >
            <option value="saved">{t("Gravado")}</option>
            <option value="active">{t("Ativo")}</option>
          </select>
        </label>
      )}
      <div className="eq-slot-list">
        {[1, 2, 3].map((slot) => {
          const banks = memory?.slots[slot - 1];
          const values = banks?.[bank];
          const isActive = memory?.activeSlot === slot;
          return (
            <button
              type="button"
              className="eq-slot"
              key={slot}
              disabled={!values || busy}
              aria-pressed={
                values
                  ? (selected?.startsWith(`${prefix}${slot}:${bank}:`) ?? false)
                  : undefined
              }
              onClick={() => {
                if (values) onInspect(`${prefix}${slot}:${bank}`, values);
              }}
            >
              <strong>{String(slot).padStart(2, "0")}</strong>
              <span>
                {values
                  ? values.name.trim()
                    ? values.name
                    : t("Sem nome")
                  : t("Não disponível")}
              </span>
              {banks &&
                (banks.active.name !== banks.saved.name ||
                  !sameBands(banks.active.bands, banks.saved.bands)) && (
                  <small>{t("Alterações voláteis")}</small>
                )}
              {isActive && (
                <span
                  className="eq-active-slot"
                  role="img"
                  aria-label={t(
                    demo
                      ? "Slot ativo simulado"
                      : "Slot em uso na última leitura",
                  )}
                />
              )}
            </button>
          );
        })}
      </div>
      {!demo && lastConfirmed && (
        <p className="eq-caption">
          {t("Última leitura confirmada")} ·{" "}
          <time dateTime={lastConfirmed.at.toISOString()}>
            {lastConfirmed.at.toLocaleTimeString(document.documentElement.lang)}
          </time>
          {monitor ? (
            <span role="status">
              {" "}
              · {t("Slot em uso")}:{" "}
              {String(memory?.activeSlot).padStart(2, "0")}
            </span>
          ) : (
            ` · ${t("O slot em uso pode ter mudado.")}`
          )}
        </p>
      )}
      {!demo && !lastConfirmed && selected?.startsWith("slot:") && (
        <p className="eq-caption">
          {t(
            "Rascunho de uma leitura anterior. Confirme a memória para comparar.",
          )}
        </p>
      )}
      {state && !state.memory && (
        <p role="status">
          {t(
            state.availability === "permission_denied"
              ? "Acesso HID negado."
              : state.availability === "stale"
                ? "A memória mudou durante a leitura. Atualize para comparar."
                : "Leitura da memória indisponível.",
          )}
        </p>
      )}
      {changed && (
        <p role="status">{t("O slot mudou. Seu rascunho foi preservado.")}</p>
      )}
      {confirmed && state?.availability === "available" && (
        <p role="status">{t("Alteração confirmada por releitura.")}</p>
      )}
      {error && (
        <p role="alert" className="text-error">
          {t(error)}
        </p>
      )}
      {state?.recovery?.interrupted && (
        <p role="alert" className="text-error">
          {t("Operação interrompida. Escritas confirmadas")}{" "}
          {state.recovery.confirmedWrites}.{" "}
          {t(
            state.recovery.pendingWrite
              ? "O último envio ficou sem confirmação. Inspecione a memória antes de continuar."
              : "O backup da operação foi preservado.",
          )}
        </p>
      )}
      {memory && (demo || state?.writable || state?.recovery) && (
        <div className="eq-memory-actions">
          <label className="eq-memory-bank">
            {t("Slot de destino")}
            <select
              value={destination}
              onChange={(event) => setDestination(Number(event.target.value))}
            >
              {[1, 2, 3].map((slot) => (
                <option key={slot} value={slot}>
                  {slot}
                </option>
              ))}
            </select>
          </label>
          <Button
            type="button"
            disabled={
              busy ||
              (!demo && (!canChange || memory.activeSlot === destination))
            }
            onClick={() => prepare({ kind: "activate", slot: destination })}
          >
            {t(demo ? "Simular ativação" : "Ativar slot")}
          </Button>
          <Button
            type="button"
            disabled={
              busy ||
              !draft ||
              (!demo &&
                (!canEditTarget ||
                  !target ||
                  sameBands(target.active.bands, draft.bands)))
            }
            onClick={() => {
              if (draft) {
                prepare(
                  demo
                    ? { kind: "apply", slot: destination, values: draft }
                    : {
                        kind: "apply_bands",
                        slot: destination,
                        bands: draft.bands,
                      },
                );
              }
            }}
          >
            {t(
              demo
                ? "Simular aplicação volátil"
                : "Aplicar bandas temporariamente",
            )}
          </Button>
          {demo ? (
            <Button
              type="button"
              disabled={busy}
              onClick={() => prepare({ kind: "power_cycle" })}
            >
              {t("Simular ciclo de energia")}
            </Button>
          ) : (
            <>
              <Button
                type="button"
                disabled={busy || !canRename}
                onClick={() => {
                  if (target)
                    prepare({
                      kind: "rename",
                      slot: destination,
                      name: target.active.name,
                    });
                }}
              >
                {t("Renomear slot temporariamente")}
              </Button>
              {state?.recovery?.canRestore && (
                <Button
                  type="button"
                  disabled={busy}
                  onClick={() => prepare({ kind: "restore" })}
                >
                  {t("Restaurar alterações do Alloy")}
                </Button>
              )}
              {state?.writable && memory.activeSlot === destination && (
                <p className="eq-caption">
                  {t("Selecione um slot fora de uso para editar.")}
                </p>
              )}
              {state?.writable &&
                memory.activeSlot !== destination &&
                !state.renameableSlots.includes(destination) && (
                  <p className="eq-caption">
                    {t(
                      "O nome deste slot não pode ser alterado com segurança.",
                    )}
                  </p>
                )}
            </>
          )}
        </div>
      )}
      {pending && intent && operationLabel && (
        <SettingsDialog
          label={
            demo
              ? "Confirmar operação simulada"
              : "Confirmar operação no headset"
          }
          busy={busy}
          onClose={() => setPending(null)}
        >
          <p>
            {t(operationLabel)}
            {"slot" in intent && ` · ${String(intent.slot).padStart(2, "0")}`}
          </p>
          {intent.kind === "apply_bands" && draft && (
            <p>
              {t("Rascunho")} · {draft.name}
            </p>
          )}
          {(intent.kind === "apply" || intent.kind === "rename") && (
            <label className="eq-dialog-form">
              {t("Nome do preset")}
              <input
                autoFocus
                className="settings-association-select"
                value={
                  intent.kind === "rename" ? intent.name : intent.values.name
                }
                onChange={(event) =>
                  setPending({
                    ...pending,
                    intent:
                      intent.kind === "rename"
                        ? { ...intent, name: event.target.value }
                        : {
                            ...intent,
                            values: {
                              ...intent.values,
                              name: event.target.value,
                            },
                          },
                  })
                }
              />
              <small>{t("Use até 11 caracteres ASCII imprimíveis.")}</small>
            </label>
          )}
          {intent.kind === "save" && (
            <p>
              {t(
                "A gravação é bloqueada quando há outras alterações pendentes.",
              )}
            </p>
          )}
          <div className="settings-dialog-actions">
            <Button
              type="button"
              disabled={busy}
              onClick={() => setPending(null)}
            >
              {t("Cancelar")}
            </Button>
            <Button
              type="button"
              disabled={
                busy ||
                (intent.kind === "apply" &&
                  !physicalName.test(intent.values.name)) ||
                (intent.kind === "rename" &&
                  (!physicalName.test(intent.name) ||
                    intent.name === target?.active.name))
              }
              onClick={() => void confirm()}
            >
              {t("Confirmar")}
            </Button>
          </div>
        </SettingsDialog>
      )}
    </section>
  );
}
