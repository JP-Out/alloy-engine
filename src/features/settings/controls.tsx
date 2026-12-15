import { ChevronDown } from "lucide-react";
import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import type { Text } from "../../lib/i18n";
import { useText } from "../../lib/i18n";

export function SettingsRow({
  label,
  detail,
  children,
}: {
  label: Text;
  detail?: Text;
  children: (props: {
    id: string;
    describedBy: string | undefined;
  }) => ReactNode;
}) {
  const id = useId();
  const t = useText();
  const describedBy = detail ? `${id}-help` : undefined;
  return (
    <div className="settings-row">
      <div className="settings-label">
        <label htmlFor={id}>{t(label)}</label>
        {detail && <p id={describedBy}>{t(detail)}</p>}
      </div>
      {children({ id, describedBy })}
    </div>
  );
}

export function Choice({
  id,
  describedBy,
  value,
  options,
  disabled,
  busy,
  onChange,
}: {
  id?: string;
  describedBy?: string;
  value: string;
  options: Readonly<Record<string, Text>>;
  disabled?: boolean;
  busy?: boolean;
  onChange: (value: string) => void;
}) {
  const t = useText();
  return (
    <span className="settings-select">
      <select
        id={id}
        className="alloy-button"
        aria-describedby={describedBy}
        aria-disabled={busy || undefined}
        disabled={disabled}
        value={value}
        onChange={(event) => {
          if (!busy) onChange(event.currentTarget.value);
        }}
      >
        {Object.entries<Text>(options).map(([value, label]) => (
          <option key={value} value={value}>
            {t(label)}
          </option>
        ))}
      </select>
      <ChevronDown aria-hidden size={15} />
    </span>
  );
}

export function Switch({
  id,
  describedBy,
  labelledBy,
  checked,
  disabled,
  busy,
  onChange,
}: {
  id: string;
  describedBy: string | undefined;
  /** Elemento visível que nomeia o interruptor quando não há `<label for>`. */
  labelledBy?: string;
  checked: boolean;
  disabled?: boolean;
  busy?: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      id={id}
      className="settings-switch"
      aria-describedby={describedBy}
      aria-labelledby={labelledBy}
      aria-checked={checked}
      aria-disabled={busy || undefined}
      disabled={disabled}
      onClick={() => {
        if (!busy) onChange(!checked);
      }}
    >
      <span aria-hidden />
    </button>
  );
}

export function SettingsDialog({
  label,
  className,
  busy,
  onClose,
  children,
}: {
  label: Text;
  className?: string;
  busy?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const id = useId();
  const t = useText();
  useLayoutEffect(() => {
    const element = dialog.current;
    const previousFocus = document.activeElement;
    if (element) {
      element.showModal();
      // O showModal foca o primeiro controle (o X, por exemplo), com contorno
      // no WebKit. O foco inicial vai ao campo marcado com data-autofocus ou,
      // sem ele, ao próprio diálogo; Tab segue para os controles (REF-008).
      const field = element.querySelector<HTMLElement>("[data-autofocus]");
      field?.focus({ preventScroll: true });
      if (!field || document.activeElement !== field)
        element.focus({ preventScroll: true });
    }
    return () => {
      element?.close();
      if (previousFocus instanceof HTMLElement) {
        queueMicrotask(() => {
          if (previousFocus.isConnected && !element?.open)
            previousFocus.focus({ preventScroll: true });
        });
      }
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      aria-labelledby={id}
      className={className ? `settings-dialog ${className}` : "settings-dialog"}
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onClose();
      }}
    >
      <h2 id={id} className="text-section font-semibold">
        {t(label)}
      </h2>
      {children}
    </dialog>
  );
}
