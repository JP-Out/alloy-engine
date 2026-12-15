import { Pencil, RotateCcw } from "lucide-react";
import { useId, useRef, useState, type FormEvent } from "react";
import { Button } from "../../components/ui/button";
import { useText, type Text } from "../../lib/i18n";
import { SettingsDialog } from "./controls";
import { nameForSave, type DeviceNameDraft } from "./name";

export function DeviceName({
  original,
  custom,
  busy,
  error,
  onSave,
}: {
  original: string;
  custom: string | undefined | null;
  busy: boolean;
  error: Text | null;
  onSave: (name: string | null) => Promise<boolean>;
}) {
  const t = useText();
  const id = useId();
  const selectOnFocus = useRef(true);
  const input = useRef<HTMLInputElement>(null);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState<DeviceNameDraft>({ value: "" });
  const [invalid, setInvalid] = useState(false);

  async function save(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    const next = nameForSave(draft);
    if (next === undefined) {
      setInvalid(true);
      return;
    }
    if (await onSave(next)) setEditing(false);
  }

  return (
    <>
      <div className="device-local-name">
        <span className="font-semibold">{custom ?? original}</span>
        <Button
          variant="ghost"
          size="icon"
          aria-label={t("Editar nome")}
          title={t("Editar nome")}
          disabled={busy}
          onClick={() => {
            selectOnFocus.current = true;
            setDraft({ value: custom ?? original });
            setInvalid(false);
            setEditing(true);
          }}
        >
          <Pencil size={16} aria-hidden />
        </Button>
      </div>
      {editing && (
        <SettingsDialog
          label="Editar nome"
          onClose={() => setEditing(false)}
          busy={busy}
        >
          <p>
            {t("Nome original")} · {original}
          </p>
          <form onSubmit={(event) => void save(event)} className="name-form">
            <label htmlFor={id}>{t("Nome personalizado")}</label>
            <input
              data-autofocus
              ref={input}
              id={id}
              className="settings-association-select"
              value={draft.value}
              aria-invalid={invalid}
              aria-describedby={invalid ? `${id}-error` : undefined}
              onFocus={(event) => {
                if (selectOnFocus.current) {
                  selectOnFocus.current = false;
                  event.currentTarget.select();
                }
              }}
              onChange={(event) => {
                setDraft({ value: event.currentTarget.value });
                setInvalid(false);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" && event.nativeEvent.isComposing)
                  event.preventDefault();
              }}
              disabled={busy}
            />
            {invalid && (
              <p id={`${id}-error`} className="text-error" role="alert">
                {t("Use de 1 a 64 caracteres em uma linha.")}
              </p>
            )}
            {error && (
              <p className="text-error" role="alert">
                {t(error)}
              </p>
            )}
            <div className="settings-dialog-actions">
              {custom && (
                <Button
                  type="button"
                  disabled={busy}
                  onClick={() => {
                    setDraft({ value: original, restoreOriginal: true });
                    setInvalid(false);
                    input.current?.focus();
                  }}
                >
                  <RotateCcw aria-hidden size={16} />
                  {t("Restaurar nome original")}
                </Button>
              )}
              <Button
                type="button"
                disabled={busy}
                onClick={() => setEditing(false)}
              >
                {t("Cancelar")}
              </Button>
              <Button type="submit" disabled={busy}>
                {t("Confirmar")}
              </Button>
            </div>
          </form>
        </SettingsDialog>
      )}
    </>
  );
}
