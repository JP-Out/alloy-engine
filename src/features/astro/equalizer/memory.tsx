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
import {
  useEffect,
  useId,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Button } from "../../../components/ui/button";
import type { DeviceSnapshot, SavePending } from "../../../lib/contracts";
import { errorText, useText, type Text } from "../../../lib/i18n";
import { SettingsDialog } from "../../settings/controls";
import { validDeviceName } from "../../settings/name";
import { PhysicalSafetyNotice } from "../safety";
import { ItemMenu } from "./item-menu";
import {
  firmwareText,
  memoryAlerts,
  memoryReadable,
  pendingSetting,
  saveBlockText,
  unsaved,
} from "./memory-state";
import { slotNumber, type SlotSession } from "./slot-session";

/** Gravar é global no headset: lista o que mais seria gravado, e só então grava. */
function SaveDialog({
  slot,
  pending,
  onCancel,
  onSave,
}: {
  slot: number;
  pending: SavePending;
  onCancel: () => void;
  onSave: () => void;
}) {
  const t = useText();
  const introId = useId();
  const list = useRef<HTMLUListElement>(null);
  const [scrolls, setScrolls] = useState(false);
  const items = [
    ...pending.native.map((item) => ({
      key: item.setting as string,
      ...pendingSetting(item, t),
    })),
    ...pending.slots.map((other) => ({
      key: `slot-${other}`,
      label: `${t("Slot")} ${slotNumber(other)}`,
      detail: `${t("Pode ser gravado junto com o slot")} ${slotNumber(slot)}`,
    })),
  ];
  // Só a lista rola. Ela entra na ordem do Tab quando não cabe, para as setas
  // alcançarem os últimos itens.
  useEffect(() => {
    const element = list.current;
    if (!element) return;
    const observer = new ResizeObserver(() =>
      setScrolls(element.scrollHeight > element.clientHeight),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return (
    <SettingsDialog
      label="Gravar no headset"
      className="eq-dialog eq-save-dialog"
      onClose={onCancel}
    >
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className="eq-dismiss"
        aria-label={t("Fechar")}
        onClick={onCancel}
      >
        <X size={20} aria-hidden />
      </Button>
      <p id={introId}>
        {t("O headset grava tudo de uma vez.")}
        {items.length > 0 &&
          ` ${t("Além do slot")} ${slotNumber(slot)}, ${t("estas alterações estão pendentes:")}`}
      </p>
      {items.length > 0 && (
        <ul
          ref={list}
          className="eq-save-pending"
          aria-labelledby={introId}
          tabIndex={scrolls ? 0 : undefined}
        >
          {items.map(({ key, label, detail }) => (
            <li key={key}>
              <span className="eq-unsaved-dot" aria-hidden="true" />
              <span>
                <strong>{label}</strong>
                <small>{detail}</small>
              </span>
            </li>
          ))}
        </ul>
      )}
      <div className="settings-dialog-actions">
        <Button type="button" data-autofocus onClick={onCancel}>
          {t("Cancelar")}
        </Button>
        <Button type="button" variant="primary" onClick={onSave}>
          {t("Gravar tudo")}
        </Button>
      </div>
    </SettingsDialog>
  );
}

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
    <section className="eq-panel eq-memory" aria-busy={busy !== null}>
      <div className="eq-toolbar">
        <h2 className="text-heading-2 font-semibold">
          {t("Memória do headset")}
          {demo && <small> · {t("Simulação")}</small>}
        </h2>
        <div className="eq-memory-actions">
          <Button
            type="button"
            disabled={!active || busy !== null || (!preview && !readable)}
            onClick={() =>
              void (preview ? session.endPreview() : session.read())
            }
          >
            {preview ? (
              <X size={16} aria-hidden />
            ) : (
              <RefreshCw size={16} aria-hidden />
            )}
            {t(preview ? "Encerrar prévia" : "Ler memória")}
          </Button>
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
          : activating
            ? `${t("Slot")} ${slotNumber(activating)}: ${t("Ativando…")}`
            : state.saved
              ? `${t("Slot")} ${slotNumber(state.saved)}: ${t("Gravado")}`
              : ""}
      </p>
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
            {notActivated.inUse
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
          const name = values ? nameOf(slot) : t("Indisponível");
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
      {snapshot && !snapshot.memory && (!notActivated || denied) && (
        <p role="status">
          {t(
            denied
              ? "Acesso HID negado."
              : snapshot.availability === "stale"
                ? "A memória mudou durante a leitura. Atualize para comparar."
                : "Leitura da memória indisponível.",
          )}
        </p>
      )}
      {selected !== null && !memory && busy === null && readable && (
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
      <PhysicalSafetyNotice state={snapshot?.physicalSafety} />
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
