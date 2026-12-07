import { HardDrive, RefreshCw } from "lucide-react";
import { useState } from "react";
import { Button } from "../../../components/ui/button";
import type {
  DeviceSnapshot,
  EqMemoryIntent,
  EqMemorySnapshot,
  EqSlotValues,
} from "../../../lib/contracts";
import { errorText, useText, type Text } from "../../../lib/i18n";
import { SettingsDialog } from "../../settings/controls";
import { readEqMemory, simulateEqMemory } from "../equalizer-ipc";
import { sameBands } from "./model";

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
  const [intent, setIntent] = useState<EqMemoryIntent | null>(null);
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

  async function read() {
    if (!device || busy || !active) return;
    setBusy(true);
    setError(null);
    try {
      const next = await readEqMemory(device.id, device.generation);
      setState(next);
      if (next.memory) setLastConfirmed({ snapshot: next, at: new Date() });
    } catch (reason) {
      setState(null);
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  async function confirm() {
    if (
      !demo ||
      !intent ||
      !device ||
      !active ||
      busy ||
      state?.revision == null
    )
      return;
    setBusy(true);
    setError(null);
    try {
      setState(
        await simulateEqMemory(
          device.id,
          device.generation,
          state.revision,
          intent,
        ),
      );
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setIntent(null);
      setBusy(false);
    }
  }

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
            onClick={() => setIntent({ kind: "save", slot: destination })}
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
          {" · "}
          {t("O slot em uso pode ter mudado.")}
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
      {error && (
        <p role="alert" className="text-error">
          {t(error)}
        </p>
      )}
      {demo && memory && (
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
            disabled={busy}
            onClick={() => setIntent({ kind: "activate", slot: destination })}
          >
            {t("Simular ativação")}
          </Button>
          <Button
            type="button"
            disabled={busy || !draft}
            onClick={() => {
              if (draft)
                setIntent({ kind: "apply", slot: destination, values: draft });
            }}
          >
            {t("Simular aplicação volátil")}
          </Button>
          <Button
            type="button"
            disabled={busy}
            onClick={() => setIntent({ kind: "power_cycle" })}
          >
            {t("Simular ciclo de energia")}
          </Button>
        </div>
      )}
      {intent && (
        <SettingsDialog
          label="Confirmar operação simulada"
          busy={busy}
          onClose={() => setIntent(null)}
        >
          <p>
            {t(
              {
                activate: "Simular ativação",
                apply: "Simular aplicação volátil",
                save: "Simular gravação",
                power_cycle: "Simular ciclo de energia",
              }[intent.kind] as Text,
            )}
            {"slot" in intent && ` · ${intent.slot}`}
          </p>
          {intent.kind === "apply" && (
            <label className="eq-dialog-form">
              {t("Nome do preset")}
              <input
                className="settings-association-select"
                value={intent.values.name}
                onChange={(event) =>
                  setIntent({
                    ...intent,
                    values: { ...intent.values, name: event.target.value },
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
              onClick={() => setIntent(null)}
            >
              {t("Cancelar")}
            </Button>
            <Button
              type="button"
              disabled={
                busy ||
                (intent.kind === "apply" &&
                  !/^[ -~]{0,11}$/.test(intent.values.name))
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
