import { X } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { Button } from "../../../components/ui/button";
import type { SavePending } from "../../../lib/contracts";
import { useText } from "../../../lib/i18n";
import { SettingsDialog } from "../../settings/controls";
import { pendingSetting } from "./memory-state";
import { slotNumber } from "./slot-session";

/** Gravar é global no headset: lista o que mais seria gravado, e só então grava. */
export function SaveDialog({
  slot,
  pending,
  onCancel,
  onSave,
}: {
  /** Ausente quando a gravação é só dos ajustes do headset (REF-058). */
  slot?: number;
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
      detail:
        slot === undefined
          ? ""
          : `${t("Pode ser gravado junto com o slot")} ${slotNumber(slot)}`,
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
          (slot === undefined
            ? ` ${t("Estas alterações estão pendentes:")}`
            : ` ${t("Além do slot")} ${slotNumber(slot)}, ${t("estas alterações estão pendentes:")}`)}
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
