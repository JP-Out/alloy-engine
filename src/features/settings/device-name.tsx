import { Pencil, RotateCcw } from "lucide-react";
import { useId, useRef, useState, type FormEvent, type RefObject } from "react";
import { DeviceImage } from "../../components/device-image";
import { Button } from "../../components/ui/button";
import type { DeviceModel } from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { deviceVisuals } from "../home/device-card";
import { SettingsDialog } from "./controls";
import { nameForSave, type DeviceNameDraft } from "./name";

/**
 * Nome de exibição do dispositivo. `editable` vem de `personalizable`: a
 * unidade tem identidade persistente ou o modelo reconhecido guarda as
 * preferências. Sem isso, mostra só o nome original, sem o lápis, e a tela
 * informa o motivo com `IdentityRequired`.
 */
export function DeviceName({
  editable,
  original,
  custom,
  busy,
  error,
  onSave,
}: {
  editable: boolean;
  original: string;
  custom: string | undefined | null;
  busy: boolean;
  error: Text | null;
  onSave: (name: string | null) => Promise<boolean>;
}) {
  if (!editable)
    return (
      <div className="device-local-name">
        <span className="font-semibold">{original}</span>
      </div>
    );
  return (
    <EditableName
      original={original}
      custom={custom}
      busy={busy}
      error={error}
      onSave={onSave}
    />
  );
}

/** Tamanho da imagem nas Configurações, pela categoria visual do modelo. */
const identityImage = {
  compact: { width: 125, height: 125 },
  wide: { width: 418, height: 166 },
} as const;

/**
 * REF-046: topo das Configurações de qualquer periférico, o mesmo elemento
 * para todos: o título da visão (com o foco da navegação), a imagem do modelo,
 * o nome com o lápis e, sem reconhecimento, o motivo. Tamanhos e espaçamentos
 * vêm só de `.device-settings-top` e `.device-identity`; a imagem segue a
 * categoria visual do modelo (`deviceVisuals`), sem ajuste por tela.
 */
export function DeviceSettingsTop({
  heading,
  model,
  editable,
  original,
  custom,
  busy,
  error,
  onSave,
}: {
  heading: RefObject<HTMLHeadingElement | null>;
  model: Exclude<DeviceModel, "unknown">;
  editable: boolean;
  original: string;
  custom: string | undefined | null;
  busy: boolean;
  error: Text | null;
  onSave: (name: string | null) => Promise<boolean>;
}) {
  const t = useText();
  const visual = deviceVisuals[model];
  return (
    <header className="device-settings-top">
      <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
        {t("Configurações")}
      </h1>
      <div className="device-identity" data-size={visual.width}>
        <DeviceImage
          model={model}
          source={visual.source}
          {...identityImage[visual.width]}
        />
        <DeviceName
          editable={editable}
          original={original}
          custom={custom}
          busy={busy}
          error={error}
          onSave={onSave}
        />
        {!editable && <IdentityRequired className="astro-capability" />}
      </div>
    </header>
  );
}

/** Motivo, junto ao nome, de o nome e as preferências não serem editáveis. */
export function IdentityRequired({ className }: { className: string }) {
  const t = useText();
  return (
    <p className={className}>
      {t("Nome e preferências indisponíveis: a unidade não foi reconhecida.")}
    </p>
  );
}

function EditableName({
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
          data-tooltip={t("Editar nome")}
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
