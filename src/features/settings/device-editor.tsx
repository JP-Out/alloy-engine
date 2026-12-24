import { Check, RotateCcw, X } from "lucide-react";
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type ReactNode,
} from "react";
import { DeviceImage } from "../../components/device-image";
import { Button } from "../../components/ui/button";
import type {
  DeviceAppearance,
  DeviceModel,
  Finish,
  LocalDevicePreference,
} from "../../lib/contracts";
import {
  deviceVisuals,
  drawingName,
  effectiveAppearance,
} from "../../lib/device-visuals";
import { useText, type Text } from "../../lib/i18n";
import type { Personalization } from "../../lib/ipc";
import { SettingsDialog } from "./controls";
import { nameForSave, type DeviceNameDraft } from "./name";

const finishes = {
  teal: "Petróleo · Original",
  green: "Verde · Oliva mineral",
  black: "Preto · Titânio escovado",
  white: "Branco · Cerâmica fosca",
  blue: "Azul · Aço temperado",
  red: "Vermelho · Óxido acetinado",
  yellow: "Amarelo · Ocre anodizado",
} as const satisfies Record<Finish, Text>;

/**
 * Janela Editar dispositivo (REF-065): nome e desenho Alloy Core, com prévia.
 * Tudo é rascunho até Confirmar, que grava os dois juntos. As opções descrevem
 * só o desenho; nada é enviado ao aparelho nem muda as preferências dele.
 */
export function DeviceEditor({
  model,
  original,
  preferences,
  busy,
  error,
  onSave,
  onClose,
}: {
  model: Exclude<DeviceModel, "unknown">;
  original: string;
  preferences: LocalDevicePreference | undefined;
  busy: boolean;
  error: Text | null;
  onSave: (next: Personalization) => Promise<boolean>;
  onClose: () => void;
}) {
  const t = useText();
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const confirm = useRef<HTMLButtonElement>(null);
  const selectOnFocus = useRef(true);
  const custom = preferences?.customName;
  // Sem nome personalizado, o original só vira um nome salvo se for digitado.
  const [name, setName] = useState<DeviceNameDraft>(() =>
    custom ? { value: custom } : { value: original, restoreOriginal: true },
  );
  const [appearance, setAppearance] = useState(() =>
    effectiveAppearance(model, preferences?.appearance),
  );
  const [invalid, setInvalid] = useState(false);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const locked = busy || saving;

  // O botão desabilitado durante a gravação perde o foco; na falha, ele volta.
  useEffect(() => {
    if (failed && !locked) confirm.current?.focus({ preventScroll: true });
  }, [failed, locked]);

  async function save(event: FormEvent) {
    event.preventDefault();
    if (locked) return;
    const next = nameForSave(name);
    if (next === undefined) {
      setInvalid(true);
      input.current?.focus();
      return;
    }
    setFailed(false);
    setSaving(true);
    const saved = await onSave({ name: next, appearance: stored(appearance) });
    setSaving(false);
    if (saved) onClose();
    else setFailed(true);
  }

  /** O desenho inicial é a ausência de escolha, como no nome original. */
  function stored(next: DeviceAppearance | null) {
    const initial = deviceVisuals[model].original;
    return next && initial && drawingName(next) !== drawingName(initial)
      ? next
      : null;
  }

  function restore() {
    setName({ value: original, restoreOriginal: true });
    setAppearance(deviceVisuals[model].original);
    setInvalid(false);
    setRestoring(false);
  }

  const restoreButton = (className: string) => (
    <Button
      variant="ghost"
      className={`device-editor-restore ${className}`}
      disabled={locked}
      onClick={() => setRestoring(true)}
    >
      <RotateCcw size={16} aria-hidden />
      {t("Restaurar padrão")}
    </Button>
  );

  return (
    <>
      <SettingsDialog
        label="Editar dispositivo"
        className="device-editor"
        onClose={onClose}
        busy={locked}
      >
        <Button
          size="icon"
          className="device-editor-close"
          aria-label={t("Fechar")}
          disabled={locked}
          onClick={onClose}
        >
          <X size={20} aria-hidden />
        </Button>
        <form
          noValidate
          onSubmit={(event) => void save(event)}
          className="device-editor-form"
        >
          <div className="device-editor-body">
            <div className="device-editor-options">
              <div className="device-editor-field">
                <label htmlFor={`${id}-name`}>{t("Nome do dispositivo")}</label>
                <input
                  data-autofocus
                  ref={input}
                  id={`${id}-name`}
                  className="settings-association-select"
                  value={name.value}
                  aria-invalid={invalid}
                  aria-describedby={invalid ? `${id}-error` : undefined}
                  onFocus={(event) => {
                    if (selectOnFocus.current) {
                      selectOnFocus.current = false;
                      event.currentTarget.select();
                    }
                  }}
                  onChange={(event) => {
                    setName({ value: event.currentTarget.value });
                    setInvalid(false);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" && event.nativeEvent.isComposing)
                      event.preventDefault();
                  }}
                  disabled={locked}
                />
                {invalid && (
                  <p id={`${id}-error`} className="text-error" role="alert">
                    {t("Use de 1 a 64 caracteres em uma linha.")}
                  </p>
                )}
              </div>
              {appearance && (
                <DrawingOptions
                  value={appearance}
                  disabled={locked}
                  onChange={setAppearance}
                />
              )}
              {restoreButton("device-editor-restore-inline")}
            </div>
            <section
              className="device-editor-preview"
              aria-labelledby={`${id}-preview`}
            >
              <h3 id={`${id}-preview`}>{t("Prévia")}</h3>
              <div
                className="device-editor-stage"
                data-size={deviceVisuals[model].width}
              >
                <DeviceImage model={model} appearance={appearance} />
              </div>
              <div className="device-editor-caption">
                <p>{name.value.trim() || original}</p>
                <p>{t("Alloy Core")}</p>
              </div>
            </section>
          </div>
          <footer className="device-editor-footer">
            {restoreButton("device-editor-restore-footer")}
            {failed && error && (
              <p className="text-error" role="alert">
                {t(error)}
              </p>
            )}
            <div className="device-editor-actions">
              <Button disabled={locked} onClick={onClose}>
                {t("Cancelar")}
              </Button>
              <Button
                ref={confirm}
                type="submit"
                variant="primary"
                disabled={locked}
              >
                {t(saving ? "Salvando…" : "Confirmar")}
              </Button>
            </div>
          </footer>
        </form>
      </SettingsDialog>
      {/* Fora da janela: os eventos do React subiriam até ela, e Esc no aviso
          fecharia as duas. */}
      {restoring && (
        <SettingsDialog
          label="Restaurar padrão?"
          className="device-editor-confirm"
          onClose={() => setRestoring(false)}
        >
          <p>{t("O nome e a aparência voltarão ao padrão inicial.")}</p>
          <div className="settings-dialog-actions">
            <Button onClick={() => setRestoring(false)}>{t("Cancelar")}</Button>
            <Button variant="destructive" onClick={restore}>
              {t("Confirmar")}
            </Button>
          </div>
        </SettingsDialog>
      )}
    </>
  );
}

function DrawingOptions({
  value,
  disabled,
  onChange,
}: {
  value: DeviceAppearance;
  disabled: boolean;
  onChange: (value: DeviceAppearance) => void;
}) {
  const t = useText();
  return (
    <>
      <Options label="Acabamento" detail={finishes[value.finish]}>
        {(name) => (
          <div className="device-editor-finishes">
            {Object.entries(finishes).map(([finish, label]) => (
              <label key={finish} data-finish={finish} data-tooltip={t(label)}>
                <input
                  type="radio"
                  name={name}
                  aria-label={t(label)}
                  checked={value.finish === finish}
                  disabled={disabled}
                  onChange={() =>
                    onChange({ ...value, finish: finish as Finish })
                  }
                />
                <Check size={14} aria-hidden />
              </label>
            ))}
          </div>
        )}
      </Options>
      <Pair
        label="Conexão"
        options={["Com fio", "Sem fio"]}
        second={value.wireless}
        disabled={disabled}
        onChange={(wireless) => onChange({ ...value, wireless })}
      />
      {value.kind === "headset" && (
        <Pair
          label="Microfone"
          options={["Com microfone", "Sem microfone"]}
          second={!value.microphone}
          disabled={disabled}
          onChange={(without) => onChange({ ...value, microphone: !without })}
        />
      )}
      {value.kind === "keyboard" && (
        <Pair
          label="Formato"
          options={["Compacto", "Numérico"]}
          second={value.numpad}
          disabled={disabled}
          onChange={(numpad) => onChange({ ...value, numpad })}
        />
      )}
    </>
  );
}

function Options({
  label,
  detail,
  children,
}: {
  label: Text;
  detail?: Text;
  children: (name: string) => ReactNode;
}) {
  const t = useText();
  const id = useId();
  return (
    <div role="radiogroup" aria-labelledby={id} className="device-editor-field">
      <div className="device-editor-legend">
        <span id={id}>{t(label)}</span>
        {detail && <span>{t(detail)}</span>}
      </div>
      {children(id)}
    </div>
  );
}

/** Duas opções lado a lado; as setas trocam, como em qualquer grupo de rádio. */
function Pair({
  label,
  options,
  second,
  disabled,
  onChange,
}: {
  label: Text;
  options: readonly [Text, Text];
  second: boolean;
  disabled: boolean;
  onChange: (second: boolean) => void;
}) {
  const t = useText();
  return (
    <Options label={label}>
      {(name) => (
        <div className="device-editor-pair">
          {options.map((option, index) => (
            <label key={option}>
              <input
                type="radio"
                name={name}
                checked={second === (index === 1)}
                disabled={disabled}
                onChange={() => onChange(index === 1)}
              />
              <span>{t(option)}</span>
            </label>
          ))}
        </div>
      )}
    </Options>
  );
}
