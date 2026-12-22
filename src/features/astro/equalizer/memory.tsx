import { HardDrive, RefreshCw } from "lucide-react";
import { useEffect, useEffectEvent, useId, useRef, useState } from "react";
import { Button } from "../../../components/ui/button";
import { Select } from "../../../components/ui/select";
import type {
  DeviceSnapshot,
  EqMemoryIntent,
  EqMemorySnapshot,
  EqPhysicalIntent,
  EqSlotBanks,
  EqSlotValues,
} from "../../../lib/contracts";
import { errorText, useText, type Text } from "../../../lib/i18n";
import {
  canChangeMemory,
  confirmAllowed,
  firmwareText,
  memoryAlerts,
  memoryReadable,
  saveBlockText,
  saveOutcome,
  saveOutcomeText,
  type SaveOutcome,
} from "./memory-state";
import { SettingsDialog } from "../../settings/controls";
import {
  changeEqMemory,
  readEqMemory,
  simulateEqMemory,
} from "../equalizer-ipc";
import { sameBands } from "./model";
import { PhysicalSafetyNotice } from "../safety";

type Pending = {
  revision: number;
  intent: EqMemoryIntent | EqPhysicalIntent;
};

const physicalName = /^[ -~]{0,11}$/;

const saveRisks: Text[] = [
  "SAVE_VALUES grava toda a configuração ativa do headset, não apenas este slot.",
  "Antes do envio, o Alloy confere os seis bancos do EQ e dez ajustes nativos e bloqueia outras alterações pendentes.",
  "Brilho, desligamento automático, Dolby e outros campos sem leitura podem ser afetados, e o Alloy não consegue restaurá-los.",
  "Validado somente no A50 Gen 4 PC/Xbox com base 40372.43 e fone 39964.43, em modo PC.",
  "O comando é enviado uma única vez. Em caso de falha, a gravação não é repetida.",
];

function pendingChanges(banks: EqSlotBanks | undefined) {
  return (
    banks !== undefined &&
    (banks.active.name !== banks.saved.name ||
      !sameBands(banks.active.bands, banks.saved.bands))
  );
}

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
  const fieldId = useId();
  const [pending, setPending] = useState<Pending | null>(null);
  const intent = pending?.intent;
  const observing = useRef<Promise<void> | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [saved, setSaved] = useState<SaveOutcome | null>(null);
  const [acknowledged, setAcknowledged] = useState(false);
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
  const canChange = !demo && canChangeMemory(state);
  const canEditTarget = canChange && memory?.activeSlot !== destination;
  const canRename =
    canEditTarget && state?.renameableSlots.includes(destination);
  const canSave = demo
    ? Boolean(memory)
    : canEditTarget && Boolean(state?.savable) && pendingChanges(target);
  const readable = memoryReadable(device, demo);
  const accessDenied = device?.connection === "connected" && !readable && !demo;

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
    setAcknowledged(false);
    if (state?.revision != null)
      setPending({ revision: state.revision, intent });
  }

  async function read() {
    if (!device || busy || !active) return;
    setBusy(true);
    setConfirmed(false);
    setSaved(null);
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
    setSaved(null);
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
        const next = await simulateEqMemory(
          device.id,
          device.generation,
          revision,
          intent,
        );
        accept(next, true);
        if (intent.kind === "save" && next.saveBlock == null)
          setSaved("confirmed");
      } else {
        if (
          device.hidGeneration == null ||
          intent.kind === "apply" ||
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
        const available = next.availability === "available";
        if (intent.kind === "save") setSaved(saveOutcome(next));
        else setConfirmed(available);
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
      save: demo ? "Simular gravação" : "Gravar no headset",
      power_cycle: "Simular ciclo de energia",
    }[intent.kind] as Text | undefined);

  const saveBlocked =
    demo || state?.savable
      ? undefined
      : t(
          state?.firmwareUnvalidated
            ? firmwareText
            : "Gravação desabilitada nesta execução ou firmware não validado.",
        );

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
            disabled={!active || busy || !readable}
            onClick={() => void read()}
          >
            <RefreshCw size={16} aria-hidden />
            {t("Ler memória")}
          </Button>
          <Button
            type="button"
            disabled={busy || !canSave}
            data-tooltip={saveBlocked}
            aria-describedby={saveBlocked && `${fieldId}-save-blocked`}
            onClick={() => prepare({ kind: "save", slot: destination })}
          >
            <HardDrive size={16} aria-hidden />
            {t(demo ? "Simular gravação" : "Gravar no headset")}
          </Button>
          {saveBlocked && (
            <span className="sr-only" id={`${fieldId}-save-blocked`}>
              {saveBlocked}
            </span>
          )}
        </div>
      </div>
      {memory && (
        <div className="eq-memory-bank">
          <label htmlFor={`${fieldId}-bank`} id={`${fieldId}-bank-label`}>
            {t("Inspecionar")}
          </label>
          <Select
            id={`${fieldId}-bank`}
            labelledBy={`${fieldId}-bank-label`}
            value={bank}
            options={[
              { value: "saved", label: t("Gravado") },
              { value: "active", label: t("Ativo") },
            ]}
            onChange={setBank}
          />
        </div>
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
                  : t("Indisponível")}
              </span>
              {pendingChanges(banks) && (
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
      {accessDenied && !state && <p role="status">{t("Acesso HID negado.")}</p>}
      {state?.firmwareUnvalidated && <p role="status">{t(firmwareText)}</p>}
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
      {(saved === "confirmed" || saved === "aborted") && (
        <p role="status">
          {t(
            demo
              ? "Gravação simulada. Nenhum comando foi enviado ao headset."
              : saveOutcomeText[saved],
          )}
        </p>
      )}
      {state?.saveBlock && (
        <p role="status">{t(saveBlockText[state.saveBlock])}</p>
      )}
      {error && (
        <p role="alert" className="text-error">
          {t(error)}
        </p>
      )}
      <PhysicalSafetyNotice state={state?.physicalSafety} />
      {memoryAlerts(state).map((alert) => (
        <p key={alert} role="alert" className="text-error">
          {t(alert)}
        </p>
      ))}
      {state?.recovery?.interrupted && !state.recovery.persistent && (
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
          <div className="eq-memory-bank">
            <label
              htmlFor={`${fieldId}-destination`}
              id={`${fieldId}-destination-label`}
            >
              {t("Slot de destino")}
            </label>
            <Select
              id={`${fieldId}-destination`}
              labelledBy={`${fieldId}-destination-label`}
              value={String(destination)}
              options={[1, 2, 3].map((slot) => ({
                value: String(slot),
                label: String(slot),
              }))}
              onChange={(next) => setDestination(Number(next))}
            />
          </div>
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
                data-autofocus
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
            <>
              <ul className="eq-save-risks">
                {saveRisks.map((risk) => (
                  <li key={risk}>{t(risk)}</li>
                ))}
              </ul>
              <label className="eq-save-consent">
                <input
                  type="checkbox"
                  checked={acknowledged}
                  onChange={(event) => setAcknowledged(event.target.checked)}
                />
                {t(
                  "Entendo a abrangência global e aceito os riscos residuais.",
                )}
              </label>
            </>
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
                !confirmAllowed(intent.kind, acknowledged) ||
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
