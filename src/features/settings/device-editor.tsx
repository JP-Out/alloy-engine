import { Check, LoaderCircle, RotateCcw, Upload, X } from "lucide-react";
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
  DevicePictureEvent,
  DevicePictureRefusal,
  Finish,
  LocalDevicePreference,
} from "../../lib/contracts";
import {
  deviceVisuals,
  drawingName,
  effectiveAppearance,
} from "../../lib/device-visuals";
import { useText, type Text } from "../../lib/i18n";
import {
  chooseDevicePicture,
  discardDevicePicture,
  watchDevicePicture,
  type Personalization,
} from "../../lib/ipc";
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

const refusals = {
  format: "Use uma imagem PNG, JPEG ou WebP.",
  too_large: "Use uma imagem de até 20 MB e 64 megapixels.",
  unreadable: "Não foi possível abrir a imagem.",
  multiple: "Use uma imagem por vez.",
} as const satisfies Record<DevicePictureRefusal, Text>;

/** Um objeto por recusa: a mesma, repetida, volta a ser mostrada. */
type Refusal = { text: Text };

/**
 * Janela Editar dispositivo (REFs 065 e 066): nome, desenho Alloy Core e imagem
 * do usuário, com prévia. Tudo é rascunho até Confirmar, que grava junto. As opções descrevem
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
  const savedName = preferences?.customName;
  // Sem nome personalizado, o original só vira um nome salvo se for digitado.
  const [name, setName] = useState<DeviceNameDraft>(() =>
    savedName
      ? { value: savedName }
      : { value: original, restoreOriginal: true },
  );
  const [appearance, setAppearance] = useState(() =>
    effectiveAppearance(model, preferences?.appearance),
  );
  const [custom, setCustom] = useState(preferences?.picture?.active ?? false);
  const [picture, setPicture] = useState<{ id: string; name: string } | null>(
    preferences?.picture ?? null,
  );
  const [over, setOver] = useState(false);
  const [importing, setImporting] = useState(false);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [invalid, setInvalid] = useState(false);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const locked = busy || saving;

  // O botão desabilitado durante a gravação perde o foco; na falha, ele volta.
  useEffect(() => {
    if (failed && !locked) confirm.current?.focus({ preventScroll: true });
  }, [failed, locked]);

  function follow(event: DevicePictureEvent) {
    setOver(event.kind === "over");
    if (event.kind === "importing") {
      setImporting(true);
      setRefusal(null);
    } else if (event.kind === "imported") {
      setImporting(false);
      setRefusal(null);
      setPicture({ id: event.id, name: event.name });
    } else if (event.kind === "refused") {
      setImporting(false);
      setRefusal({ text: refusals[event.reason] });
    }
  }

  // Um arquivo solto só vale com Imagem personalizada escolhida.
  const accepting = custom && !locked && !restoring;
  useEffect(() => {
    if (!accepting) return;
    const { close } = watchDevicePicture(follow);
    return () => {
      close();
      setOver(false);
    };
  }, [accepting]);

  // Fechar por qualquer caminho descarta o que não foi confirmado.
  useEffect(() => () => interruptImport(), []);

  function choose() {
    setRefusal(null);
    chooseDevicePicture(follow).catch(() =>
      setRefusal({ text: refusals.unreadable }),
    );
  }

  const incomplete = importing || (custom && !picture);

  async function save(event: FormEvent) {
    event.preventDefault();
    if (locked || incomplete) return;
    const next = nameForSave(name);
    if (next === undefined) {
      setInvalid(true);
      input.current?.focus();
      return;
    }
    setFailed(false);
    setSaving(true);
    const saved = await onSave({
      name: next,
      appearance: stored(appearance),
      picture: picture && { id: picture.id, active: custom },
    });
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
    setCustom(false);
    setPicture(null);
    setRefusal(null);
    if (importing) {
      setImporting(false);
      interruptImport();
    }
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
              <Pair
                label="Aparência"
                options={["Alloy Core", "Imagem personalizada"]}
                second={custom}
                disabled={locked}
                uneven
                onChange={setCustom}
              />
              {custom && (
                <PictureSource
                  name={picture?.name}
                  over={over}
                  importing={importing}
                  refusal={refusal}
                  disabled={locked}
                  onChoose={choose}
                />
              )}
              {!custom && appearance && (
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
                data-over={(over && picture !== null) || undefined}
              >
                <DeviceImage
                  model={model}
                  appearance={appearance}
                  picture={picture && { ...picture, active: custom }}
                />
              </div>
              <div className="device-editor-caption">
                <p>{name.value.trim() || original}</p>
                <p>
                  {t(
                    custom
                      ? "O uso das imagens importadas é de responsabilidade do usuário."
                      : "Alloy Core",
                  )}
                </p>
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
                disabled={locked || incomplete}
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
          {picture && <p>{t("A imagem importada será removida.")}</p>}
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

const interruptImport = () =>
  void discardDevicePicture().catch(() => undefined);

/** Área para soltar ou selecionar o arquivo e, com uma imagem, a troca dela. */
function PictureSource({
  name,
  over,
  importing,
  refusal,
  disabled,
  onChoose,
}: {
  name: string | undefined;
  over: boolean;
  importing: boolean;
  refusal: Refusal | null;
  disabled: boolean;
  onChoose: () => void;
}) {
  const t = useText();
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const chosen = useRef(false);
  const message = useRef<HTMLParagraphElement>(null);
  // Na janela baixa, o erro nasceria fora da parte visível do conteúdo.
  useEffect(() => {
    message.current?.scrollIntoView({ block: "nearest" });
  }, [refusal]);
  // O botão sai ou fica desabilitado enquanto importa; depois, o foco volta.
  useEffect(() => {
    if (importing || !chosen.current) return;
    chosen.current = false;
    button.current?.focus({ preventScroll: true });
  }, [importing, refusal]);
  const choose = () => {
    onChoose();
    chosen.current = true;
  };
  const describedBy = refusal ? `${id}-refusal` : undefined;
  return (
    <div className="device-editor-picture">
      {name === undefined ? (
        <div className="device-editor-drop" data-over={over || undefined}>
          {importing ? (
            <>
              <LoaderCircle size={24} className="animate-spin" aria-hidden />
              <strong role="status">{t("Importando…")}</strong>
            </>
          ) : over ? (
            <>
              <Upload size={24} aria-hidden />
              <strong>{t("Solte a imagem aqui")}</strong>
            </>
          ) : (
            <>
              <Upload size={24} aria-hidden />
              <strong>{t("Arraste e solte sua imagem")}</strong>
              <span>{t("PNG, JPEG ou WebP")}</span>
              <Button
                ref={button}
                disabled={disabled}
                aria-describedby={describedBy}
                onClick={choose}
              >
                {t("Selecionar arquivo")}
              </Button>
            </>
          )}
        </div>
      ) : (
        <div className="device-editor-file">
          <span data-tooltip={name}>{name}</span>
          <Button
            ref={button}
            disabled={disabled || importing}
            aria-describedby={describedBy}
            onClick={choose}
          >
            {t(importing ? "Importando…" : "Substituir imagem")}
          </Button>
        </div>
      )}
      {refusal && (
        <p
          ref={message}
          id={`${id}-refusal`}
          className="text-error"
          role="alert"
        >
          {t(refusal.text)}
        </p>
      )}
    </div>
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
  uneven,
  onChange,
}: {
  label: Text;
  options: readonly [Text, Text];
  second: boolean;
  disabled: boolean;
  /** Em janela estreita, a segunda opção ocupa o próprio texto. */
  uneven?: boolean;
  onChange: (second: boolean) => void;
}) {
  const t = useText();
  return (
    <Options label={label}>
      {(name) => (
        <div className="device-editor-pair" data-uneven={uneven}>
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
