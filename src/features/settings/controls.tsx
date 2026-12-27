import {
  createContext,
  useContext,
  useId,
  useLayoutEffect,
  useRef,
  type ReactNode,
} from "react";
import { Select } from "../../components/ui/select";
import type { Text } from "../../lib/i18n";
import { leave } from "../../lib/motion";
import { useText } from "../../lib/i18n";

/** Rótulos achados pela pesquisa; nulo mostra todas as linhas (REF-075). */
export const FoundRows = createContext<ReadonlySet<Text> | null>(null);

/** A pesquisa em curso não achou esta linha. */
export function useRowHidden(label: Text) {
  const found = useContext(FoundRows);
  return found !== null && !found.has(label);
}

export function SettingsRow({
  label,
  detail,
  alert,
  action,
  children,
}: {
  label: Text;
  detail?: Text;
  /** A descrição é uma falha da última mudança. */
  alert?: boolean;
  /** Ação auxiliar, ao lado do controle. */
  action?: ReactNode;
  children: (props: {
    id: string;
    labelId: string;
    describedBy: string | undefined;
  }) => ReactNode;
}) {
  const id = useId();
  const labelId = `${id}-label`;
  const t = useText();
  const describedBy = detail ? `${id}-help` : undefined;
  // Escondida, e não desmontada: um diálogo ou uma mudança em curso continua.
  const hidden = useRowHidden(label);
  return (
    <div className="settings-row" hidden={hidden}>
      <div className="settings-label">
        <label htmlFor={id} id={labelId}>
          {t(label)}
        </label>
        {detail && (
          <p id={describedBy} role={alert ? "alert" : undefined}>
            {t(detail)}
          </p>
        )}
      </div>
      {action ? (
        <div className="settings-row-actions">
          {action}
          {children({ id, labelId, describedBy })}
        </div>
      ) : (
        children({ id, labelId, describedBy })
      )}
    </div>
  );
}

export function Choice({
  id,
  labelId,
  describedBy,
  value,
  options,
  disabled,
  busy,
  onChange,
}: {
  id?: string;
  /** Rótulo visível; com ele, o valor atual entra no nome acessível. */
  labelId?: string;
  describedBy?: string;
  value: string;
  options: Readonly<Record<string, Text>>;
  disabled?: boolean;
  busy?: boolean;
  onChange: (value: string) => void;
}) {
  const t = useText();
  return (
    <Select
      id={id}
      labelledBy={labelId}
      describedBy={describedBy}
      className="settings-select"
      align="end"
      value={value}
      options={Object.entries<Text>(options).map(([value, label]) => ({
        value,
        label: t(label),
      }))}
      disabled={disabled}
      busy={busy}
      onChange={(next) => {
        // Como no seletor nativo: escolher o valor atual não é uma mudança.
        if (!busy && next !== value) onChange(next);
      }}
    />
  );
}

export function Switch({
  id,
  describedBy,
  label,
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
  /** Nome acessível quando o rótulo visível não diz a ação. */
  label?: string;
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
      aria-label={label}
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
  title,
  className,
  busy,
  onClose,
  children,
}: {
  label: Text;
  /** Título já traduzido, quando ele leva um valor; sem ele, vale `label`. */
  title?: string;
  className?: string;
  busy?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  // Esc da última tecla já consumido por uma camada interna (a lista de um
  // seletor, por exemplo): o `cancel` que o seguir não fecha o diálogo.
  const consumedEscape = useRef(false);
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
      // Antes do `close`: fechado, o diálogo já não tem tamanho nem posição.
      if (element) leave(element);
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
      onKeyDown={(event) => {
        consumedEscape.current =
          event.key === "Escape" && event.defaultPrevented;
      }}
      onCancel={(event) => {
        event.preventDefault();
        if (consumedEscape.current) {
          consumedEscape.current = false;
          return;
        }
        if (!busy) onClose();
      }}
    >
      <h2 id={id} className="text-section font-semibold">
        {title ?? t(label)}
      </h2>
      <FoundRows value={null}>{children}</FoundRows>
    </dialog>
  );
}
