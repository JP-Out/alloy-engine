import {
  AudioLines,
  Check,
  CircleAlert,
  CircleCheck,
  HardDrive,
  Headphones,
  LoaderCircle,
  Pencil,
  RefreshCw,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { useId, useRef, useState, useSyncExternalStore } from "react";
import { Button } from "../../../components/ui/button";
import type { DeviceSnapshot } from "../../../lib/contracts";
import { errorText, useText, type Text } from "../../../lib/i18n";
import { PageMotion, signalReload, useNotice } from "../../../lib/wait";
import { SettingsDialog } from "../../settings/controls";
import { validDeviceName } from "../../settings/name";
import { PhysicalSafetyNotice, UsbBlockedNotice, usbBlocked } from "../safety";
import { canRetrySafety } from "../safety-state";
import { ItemMenu } from "./item-menu";
import {
  firmwareText,
  memoryAlerts,
  memoryReadable,
  saveBlockText,
  unsaved,
} from "./memory-state";
import { SaveDialog } from "./save-dialog";
import { slotNumber, type SlotSession } from "./slot-session";

function RenameDialog({
  slot,
  current,
  original,
  onClose,
  onRename,
}: {
  slot: number;
  current: string;
  /** Nome lido do headset, que volta a valer com o campo vazio. */
  original: string;
  onClose: () => void;
  onRename: (name: string | null) => Promise<void>;
}) {
  const t = useText();
  const [name, setName] = useState(current);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Text | null>(null);
  const empty = !name.trim();
  const valid = empty ? null : validDeviceName(name);
  async function submit() {
    if (busy || (!empty && valid === null)) return;
    setBusy(true);
    setFailure(null);
    try {
      await onRename(valid === original ? null : valid);
      onClose();
    } catch (reason) {
      setFailure(errorText(reason));
      setBusy(false);
    }
  }
  return (
    <SettingsDialog
      label="Renomear slot"
      className="eq-dialog"
      busy={busy}
      onClose={onClose}
    >
      <form
        className="eq-dialog-form"
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="eq-dismiss"
          aria-label={t("Fechar")}
          disabled={busy}
          onClick={onClose}
        >
          <X size={18} aria-hidden />
        </Button>
        <label>
          {t("Nome do slot")} {slotNumber(slot)}
          <input
            data-autofocus
            className="settings-association-select"
            value={name}
            maxLength={4096}
            placeholder={original}
            disabled={busy}
            onChange={(event) => setName(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && event.nativeEvent.isComposing)
                event.preventDefault();
            }}
          />
        </label>
        {failure && (
          <p role="alert" className="text-error">
            {t(failure)}
          </p>
        )}
        <div className="settings-dialog-actions">
          <Button type="button" disabled={busy} onClick={onClose}>
            {t("Cancelar")}
          </Button>
          <Button
            type="submit"
            variant="primary"
            disabled={busy || (!empty && valid === null)}
          >
            {t("Confirmar")}
          </Button>
        </div>
      </form>
    </SettingsDialog>
  );
}

export function SlotMemory({
  session,
  device,
  demo,
  active,
  selected: open,
  onSelect,
}: {
  session: SlotSession;
  device: DeviceSnapshot | undefined;
  demo: boolean;
  active: boolean;
  /** Slot aberto no editor, desta conexão ou de uma anterior ainda não relida. */
  selected: number | null;
  onSelect: (id: string) => void;
}) {
  const t = useText();
  const fieldId = useId();
  const state = useSyncExternalStore(session.subscribe, session.snapshot);
  const {
    snapshot,
    memory,
    names,
    busy,
    inUse,
    activating,
    notActivated,
    preview,
  } = state;
  // REF-060: o slot pode ter ficado com as bandas de um preset.
  const interrupted =
    !preview && snapshot?.preview && !snapshot.preview.live
      ? snapshot.preview
      : null;
  // Sem saber qual slot está em uso, nenhum cartão aparece como aberto.
  const selected = notActivated && !notActivated.inUse ? null : open;
  const [renaming, setRenaming] = useState<number | null>(null);
  const readable = memoryReadable(device, demo);
  const accessDenied = device?.connection === "connected" && !readable && !demo;
  const denied = snapshot?.availability === "permission_denied";
  const writable = session.writable;
  // REF-068: ler de novo não solta a base, só reconectá-la.
  const blocked = usbBlocked(device);
  // REF-064: a leitura começa sozinha quando a base responder.
  const connecting =
    device?.connection === "connected" && device.connecting && !memory;
  const loading =
    connecting || busy === "read" || (state.unread && active && readable);
  const root = useRef<HTMLElement>(null);
  // O aviso não chega antes da primeira leitura nem some durante as outras.
  const warned = blocked && !(loading && !snapshot);
  // A espera da base é um estado, e não uma leitura: aparece na hora.
  const noticed = useNotice(loading && !connecting) || connecting;
  // Com uma leitura atual, a tela acompanha o headset e não precisa do botão.
  // Fora disso ele fica, salvo se o aviso de segurança já oferece a tentativa.
  const readOffered =
    !preview &&
    !blocked &&
    !loading &&
    !["available", "stale"].includes(snapshot?.availability ?? "") &&
    !canRetrySafety(snapshot?.physicalSafety);
  const banks = selected ? memory?.slots[selected - 1] : undefined;
  const savable = demo || Boolean(snapshot?.savable);
  const canSave =
    active && !busy && writable && savable && banks && unsaved(banks);
  const saveBlocked =
    !memory || savable
      ? undefined
      : t(
          snapshot?.firmwareUnvalidated
            ? firmwareText
            : "Gravação desabilitada nesta execução ou firmware não validado.",
        );
  const nameOf = (slot: number) =>
    names[slot - 1] ??
    (memory?.slots[slot - 1]?.active.name.trim() || t("Sem nome"));
  const block = snapshot?.saveBlock;

  return (
    <section
      ref={root}
      className="eq-panel eq-memory"
      aria-busy={busy !== null}
    >
      <PageMotion root={root} waiting={loading} notices={String(warned)} />
      <div className="eq-toolbar">
        <h2 className="text-heading-2 font-semibold">
          {t("Memória do headset")}
          {demo && <small> · {t("Simulação")}</small>}
        </h2>
        <div className="eq-memory-actions">
          {preview && (
            <Button
              type="button"
              disabled={!active || busy !== null}
              onClick={() => void session.endPreview()}
            >
              <X size={16} aria-hidden />
              {t("Encerrar prévia")}
            </Button>
          )}
          {noticed && (
            <span className="eq-memory-state">
              <LoaderCircle size={20} aria-hidden className="eq-saving" />
              {t(connecting ? "Conectando…" : "Lendo…")}
            </span>
          )}
          {readOffered && (
            <Button
              type="button"
              disabled={!active || busy !== null || !readable}
              onClick={() => {
                signalReload();
                void session.read();
              }}
            >
              <RefreshCw size={16} aria-hidden />
              {t("Ler memória")}
            </Button>
          )}
          {preview ? (
            <Button
              type="button"
              className="eq-save"
              disabled={!active || busy !== null || !writable}
              onClick={() => void session.keepPreview()}
            >
              <SlidersHorizontal size={16} aria-hidden />
              {t("Aplicar ao slot")} {slotNumber(preview.slot)}
            </Button>
          ) : interrupted ? (
            <Button
              type="button"
              className="eq-save"
              disabled={
                !active ||
                busy !== null ||
                !writable ||
                snapshot?.recovery?.interrupted
              }
              onClick={() => void session.restorePreview()}
            >
              <RefreshCw size={16} aria-hidden />
              {t("Restaurar slot")} {slotNumber(interrupted.slot)}
            </Button>
          ) : (
            <Button
              type="button"
              className="eq-save"
              disabled={!canSave}
              data-tooltip={saveBlocked}
              aria-describedby={saveBlocked && `${fieldId}-save-blocked`}
              onClick={() => selected && void session.save(selected)}
            >
              {busy === "save" ? (
                <LoaderCircle size={20} aria-hidden className="eq-saving" />
              ) : (
                <HardDrive size={20} aria-hidden />
              )}
              {busy === "save"
                ? t("Gravando…")
                : selected
                  ? `${t("Gravar slot")} ${slotNumber(selected)}`
                  : t("Gravar no headset")}
            </Button>
          )}
          {saveBlocked && !preview && !interrupted && (
            <span className="sr-only" id={`${fieldId}-save-blocked`}>
              {saveBlocked}
            </span>
          )}
        </div>
      </div>
      <p className="sr-only" role="status">
        {busy === "save"
          ? t("Gravando…")
          : noticed
            ? t(connecting ? "Conectando…" : "Lendo a memória…")
            : activating
              ? `${t("Slot")} ${slotNumber(activating)}: ${t("Ativando…")}`
              : state.saved
                ? `${t("Slot")} ${slotNumber(state.saved)}: ${t("Gravado")}`
                : ""}
      </p>
      {warned && <UsbBlockedNotice />}
      {state.failed && (
        <p role="alert" className="eq-save-failure">
          <CircleAlert size={16} aria-hidden />
          <span>
            {t("A gravação não foi confirmada. As alterações do slot")}{" "}
            {slotNumber(state.failed)} {t("continuam sem gravar.")}
          </span>
        </p>
      )}
      {notActivated && (
        <p role="alert" className="eq-save-failure">
          <CircleAlert size={16} aria-hidden />
          <span>
            {notActivated.moved
              ? `${t("O headset mudou de slot antes da troca. O slot")} ${slotNumber(notActivated.inUse!)} ${t("está em uso.")}`
              : notActivated.inUse
                ? `${t("Não foi possível ativar o slot")} ${slotNumber(notActivated.slot)}${t(". O slot")} ${slotNumber(notActivated.inUse)} ${t("continua em uso.")}`
                : t(
                    "Não foi possível confirmar o slot em uso. Leia a memória novamente.",
                  )}
          </span>
        </p>
      )}
      {interrupted && (
        <p role="alert" className="eq-save-failure">
          <CircleAlert size={16} aria-hidden />
          <span>
            {t("A prévia de")} {interrupted.preset}{" "}
            {t("foi interrompida. O slot")} {slotNumber(interrupted.slot)}{" "}
            {t("pode estar com as bandas dela.")}
          </span>
        </p>
      )}
      <div className="eq-slot-list">
        {[1, 2, 3].map((slot) => {
          const values = memory?.slots[slot - 1];
          const name = values
            ? nameOf(slot)
            : loading
              ? "—"
              : t("Indisponível");
          const current = inUse === slot;
          const starting = activating === slot;
          const previewing = preview?.slot === slot;
          const pending =
            !previewing && values !== undefined && unsaved(values);
          return (
            <ItemMenu
              key={slot}
              className="eq-slot"
              selected={selected === slot}
              name={`${t("Slot")} ${slotNumber(slot)}`}
              optionsLabel={`${t("Opções do slot")} ${slotNumber(slot)}`}
              disabled={!values || !active || busy !== null}
              items={[
                {
                  action: "activate",
                  label: t("Ativar slot"),
                  Icon: CircleCheck,
                  disabled: current || !writable,
                },
                { action: "rename", label: t("Renomear slot"), Icon: Pencil },
              ]}
              onAction={(action) => {
                if (action === "rename") setRenaming(slot);
                else onSelect(`${session.prefix}${slot}`);
              }}
            >
              <button
                type="button"
                className="eq-slot-open"
                disabled={!values}
                // Sem `disabled`, o foco do teclado continua no cartão durante
                // a troca.
                aria-disabled={busy !== null || undefined}
                aria-pressed={values && selected === slot}
                onClick={() => {
                  if (busy === null) onSelect(`${session.prefix}${slot}`);
                }}
              >
                <strong>{slotNumber(slot)}</strong>
                <span className="eq-slot-text">
                  <span className="eq-slot-name" data-tooltip={name}>
                    {name}
                  </span>
                  {(current ||
                    starting ||
                    previewing ||
                    pending ||
                    state.saved === slot) && (
                    <span className="eq-slot-state">
                      {starting && (
                        <span>
                          <LoaderCircle
                            size={14}
                            aria-hidden
                            className="eq-saving"
                          />
                          {t("Ativando…")}
                        </span>
                      )}
                      {current && (
                        <span>
                          <Headphones size={14} aria-hidden />
                          {t("Em uso")}
                        </span>
                      )}
                      {previewing && (
                        <span data-unsaved>
                          <AudioLines
                            size={14}
                            aria-hidden
                            className="eq-preview-icon"
                          />
                          {t("Em prévia")}
                        </span>
                      )}
                      {pending ? (
                        <span data-unsaved>
                          <span className="eq-unsaved-dot" aria-hidden="true" />
                          {t("Não gravado")}
                        </span>
                      ) : (
                        state.saved === slot && (
                          <span>
                            <Check size={14} aria-hidden />
                            {t("Gravado")}
                          </span>
                        )
                      )}
                    </span>
                  )}
                </span>
              </button>
            </ItemMenu>
          );
        })}
      </div>
      {accessDenied && !snapshot && (
        <p role="status">{t("Acesso HID negado.")}</p>
      )}
      {snapshot?.firmwareUnvalidated && <p role="status">{t(firmwareText)}</p>}
      {/* A troca sem confirmação já tem o próprio aviso. */}
      {snapshot &&
        !snapshot.memory &&
        !connecting &&
        (!blocked || denied) &&
        (!notActivated || denied) && (
          <p role="status">
            {t(
              denied
                ? "Acesso HID negado."
                : snapshot.availability === "stale"
                  ? "A memória mudou durante a leitura. Lendo de novo…"
                  : "Leitura da memória indisponível.",
            )}
          </p>
        )}
      {selected !== null && !memory && readOffered && readable && (
        <p role="status">{t("Leia a memória para editar este slot.")}</p>
      )}
      {selected !== null &&
        snapshot?.memory &&
        !demo &&
        !snapshot.writable &&
        !snapshot.firmwareUnvalidated && (
          <p role="status">
            {t("A edição dos slots está desabilitada nesta execução.")}
          </p>
        )}
      {block &&
        block !== "confirmation_required" &&
        block !== "not_persisted" && (
          <p role="status">{t(saveBlockText[block])}</p>
        )}
      {state.error && (
        <p role="alert" className="text-error">
          {t(state.error)}
        </p>
      )}
      <PhysicalSafetyNotice
        state={snapshot?.physicalSafety}
        onRetry={() => void session.read()}
      />
      {memoryAlerts(snapshot).map((alert) => (
        <p key={alert} role="alert" className="text-error">
          {t(alert)}
        </p>
      ))}
      {snapshot?.recovery?.interrupted && !snapshot.recovery.persistent && (
        <>
          <p role="alert" className="text-error">
            {t("Operação interrompida. Escritas confirmadas")}{" "}
            {snapshot.recovery.confirmedWrites}.{" "}
            {t(
              snapshot.recovery.pendingWrite
                ? "O último envio ficou sem confirmação. Inspecione a memória antes de continuar."
                : "O backup da operação foi preservado.",
            )}
          </p>
          {snapshot.recovery.canRestore && (
            <Button
              type="button"
              className="justify-self-start"
              disabled={busy !== null}
              onClick={() => void session.restore()}
            >
              {t("Restaurar alterações do Alloy")}
            </Button>
          )}
        </>
      )}
      {state.confirming && (
        <SaveDialog
          {...state.confirming}
          onCancel={session.cancelSave}
          onSave={() => {
            const { slot, pending } = state.confirming!;
            void session.save(slot, pending);
          }}
        />
      )}
      {renaming !== null && memory && (
        <RenameDialog
          slot={renaming}
          current={
            names[renaming - 1] ?? memory.slots[renaming - 1]!.active.name
          }
          original={memory.slots[renaming - 1]!.active.name}
          onClose={() => setRenaming(null)}
          onRename={(name) => session.rename(renaming, name)}
        />
      )}
    </section>
  );
}
