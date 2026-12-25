import {
  Check,
  LoaderCircle,
  RotateCcw,
  RotateCcwSquare,
  RotateCwSquare,
  Upload,
  X,
} from "lucide-react";
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { DeviceImage } from "../../components/device-image";
import { flushSync } from "react-dom";
import { Button } from "../../components/ui/button";
import type {
  DeviceAppearance,
  DeviceModel,
  DevicePictureEvent,
  DevicePictureRefusal,
  Finish,
  LocalDevicePreference,
  PictureFraming,
} from "../../lib/contracts";
import {
  deviceVisuals,
  drawingName,
  effectiveAppearance,
} from "../../lib/device-visuals";
import {
  clampFraming,
  cropAspect,
  framingLimits,
  initialFraming,
  parseFraming,
  quarterTurn,
  showFraming,
  wheelScale,
} from "../../lib/framing";
import { useText, type Text } from "../../lib/i18n";
import {
  chooseDevicePicture,
  discardDevicePicture,
  watchDevicePicture,
  type Personalization,
} from "../../lib/ipc";
import { useRangeGesture } from "../../lib/range-gesture";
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
 * Janela Editar dispositivo (REFs 065 a 067): nome, desenho Alloy Core e imagem
 * do usuário, com enquadramento e prévia. Tudo é rascunho até Confirmar, que
 * grava junto. As opções descrevem só o desenho; nada é enviado ao aparelho nem
 * muda as preferências dele.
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
  const [framing, setFraming] = useState(
    preferences?.picture?.framing ?? initialFraming,
  );
  /** Texto dos campos de enquadramento enquanto não vira um valor. */
  const [typed, setTyped] = useState<TypedFraming>({});
  const stage = useRef<HTMLDivElement>(null);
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
      setFraming(initialFraming);
      setTyped({});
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

  const framed = custom && picture !== null;

  function frame(next: PictureFraming) {
    const image = stage.current?.querySelector("img");
    const ratio = image?.naturalHeight
      ? image.naturalWidth / image.naturalHeight
      : 1;
    setFraming(
      clampFraming(next, ratio, cropAspect[deviceVisuals[model].width]),
    );
  }

  function resetFraming() {
    setFraming(initialFraming);
    setTyped({});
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
    const wrong = framingFields.filter((field) => misread(field, typed[field]));
    if (framed && wrong[0]) {
      // O erro precisa existir para vir à vista na janela baixa.
      flushSync(() => setTyped((texts) => flag(texts, wrong)));
      const field = `${id}-${wrong[0]}`;
      document.getElementById(field)?.focus();
      document
        .getElementById(`${field}-error`)
        ?.scrollIntoView({ block: "nearest" });
      return;
    }
    setFailed(false);
    setSaving(true);
    const saved = await onSave({
      name: next,
      appearance: stored(appearance),
      picture: picture && { id: picture.id, active: custom, framing },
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
    resetFraming();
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

  const framingOptions = framed && (
    <FramingOptions
      id={id}
      value={framing}
      typed={typed}
      disabled={locked}
      onType={setTyped}
      onChange={frame}
    />
  );
  const untouched =
    Object.values(typed).every((entry) => entry === undefined) &&
    framingKeys.every((key) => framing[key] === initialFraming[key]);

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
                onChange={(next) => {
                  setCustom(next);
                  // Um texto inválido não segue escondido: vale o último valor.
                  setTyped({});
                }}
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
              {framingOptions}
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
              <div className="device-editor-preview-title">
                <h3 id={`${id}-preview`}>
                  {t(framed ? "Enquadramento" : "Prévia")}
                </h3>
                {framed && (
                  <Button
                    variant="ghost"
                    className="device-editor-reset"
                    disabled={locked || untouched}
                    onClick={() => {
                      resetFraming();
                      // O botão se desabilita: o foco segue para a imagem.
                      stage.current?.focus({ preventScroll: true });
                    }}
                  >
                    {t("Redefinir")}
                  </Button>
                )}
              </div>
              <div className="device-editor-area">
                <Stage
                  ref={stage}
                  size={deviceVisuals[model].width}
                  over={over && picture !== null}
                  framing={framed ? framing : null}
                  disabled={locked}
                  labelledBy={`${id}-preview`}
                  describedBy={`${id}-drag`}
                  onChange={frame}
                  onZoom={(next) => {
                    setTyped((texts) => ({ ...texts, scale: undefined }));
                    frame(next);
                  }}
                >
                  <DeviceImage
                    model={model}
                    appearance={appearance}
                    picture={picture && { ...picture, active: custom, framing }}
                    draggable={false}
                  />
                </Stage>
                {framed && (
                  <p id={`${id}-drag`} className="device-editor-hint">
                    {t("Arraste para posicionar")}
                  </p>
                )}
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

const framingKeys = ["scale", "rotation", "x", "y"] as const;
const framingFields = ["scale", "rotation"] as const;
type FramingField = (typeof framingFields)[number];
type TypedFraming = Partial<
  Record<FramingField, { text: string; flagged: boolean }>
>;

const framingLabels = {
  scale: "Escala",
  rotation: "Rotação",
} as const satisfies Record<FramingField, Text>;

const framingErrors = {
  scale: "Use de 50 a 200%.",
  rotation: "Use de −180° a 180°.",
} as const satisfies Record<FramingField, Text>;

const misread = (field: FramingField, typed: TypedFraming[FramingField]) =>
  typed !== undefined && parseFraming(field, typed.text) === null;

/** Mostra o erro dos campos dados, se ainda têm texto. */
function flag(typed: TypedFraming, fields: readonly FramingField[]) {
  const next = { ...typed };
  for (const field of fields) {
    const entry = next[field];
    if (entry) next[field] = { ...entry, flagged: true };
  }
  return next;
}

/**
 * Escala, rotação e volta ao inicial. Campo, controle e prévia mudam juntos a
 * cada valor válido. O erro espera a saída do campo: "1" é o começo de "115".
 */
function FramingOptions({
  id,
  value,
  typed,
  disabled,
  onType,
  onChange,
}: {
  id: string;
  value: PictureFraming;
  typed: TypedFraming;
  disabled: boolean;
  onType: (change: (typed: TypedFraming) => TypedFraming) => void;
  onChange: (value: PictureFraming) => void;
}) {
  const t = useText();
  const clear = (field: FramingField) =>
    onType((texts) => ({ ...texts, [field]: undefined }));
  const set = (field: FramingField, next: number) => {
    clear(field);
    onChange({ ...value, [field]: next });
  };
  const failing = (field: FramingField) =>
    typed[field]?.flagged === true && misread(field, typed[field]);

  const input = (field: FramingField) => (
    <input
      id={`${id}-${field}`}
      type="text"
      inputMode="numeric"
      autoComplete="off"
      className="device-editor-value"
      value={typed[field]?.text ?? showFraming(field, value[field])}
      aria-invalid={failing(field)}
      aria-describedby={failing(field) ? `${id}-${field}-error` : undefined}
      disabled={disabled}
      // Um clique seleciona o valor inteiro: no WebKitGTK, soltar o botão
      // desfaria a seleção feita no foco. O segundo clique põe o cursor.
      onMouseDown={(event) => {
        if (document.activeElement === event.currentTarget) return;
        event.preventDefault();
        event.currentTarget.focus();
      }}
      onFocus={(event) => event.currentTarget.select()}
      onChange={(event) => {
        const text = event.currentTarget.value;
        const next = parseFraming(field, text);
        onType((texts) => ({
          ...texts,
          [field]: {
            text,
            flagged: next === null && texts[field]?.flagged === true,
          },
        }));
        if (next !== null) onChange({ ...value, [field]: next });
      }}
      onBlur={() =>
        misread(field, typed[field])
          ? onType((texts) => flag(texts, [field]))
          : clear(field)
      }
    />
  );
  const error = (field: FramingField) =>
    failing(field) && (
      <p id={`${id}-${field}-error`} className="text-error" role="alert">
        {t(framingErrors[field])}
      </p>
    );

  const turn = (direction: 1 | -1) => {
    const label = t(
      direction === 1
        ? "Girar 90° para a direita"
        : "Girar 90° para a esquerda",
    );
    const Icon = direction === 1 ? RotateCwSquare : RotateCcwSquare;
    return (
      <Button
        size="icon"
        className="device-editor-turn"
        aria-label={label}
        data-tooltip={label}
        disabled={disabled}
        onClick={() => set("rotation", quarterTurn(value.rotation, direction))}
      >
        <Icon size={18} aria-hidden />
      </Button>
    );
  };

  return (
    <div className="device-editor-framing">
      {framingFields.map((field) => (
        <div key={field} className="astro-slider vata-slider">
          <div className="astro-row">
            <label htmlFor={`${id}-${field}`}>{t(framingLabels[field])}</label>
            {field === "rotation" && (
              <>
                {turn(-1)}
                {turn(1)}
              </>
            )}
            {input(field)}
          </div>
          <FramingSlider
            field={field}
            value={value}
            disabled={disabled}
            onChange={(next) => {
              clear(field);
              onChange(next);
            }}
          />
          <div className="astro-scale" aria-hidden>
            <span>{showFraming(field, framingLimits[field].min)}</span>
            <span>{showFraming(field, framingLimits[field].max)}</span>
          </div>
          {error(field)}
        </div>
      ))}
    </div>
  );
}

/**
 * Controle deslizante da escala ou da rotação. O gesto é de cada um: ao passar
 * direto de um para o outro, o primeiro só perde o foco depois do `pointerdown`
 * do segundo, e não pode encerrar o gesto que já começou nele.
 */
function FramingSlider({
  field,
  value,
  disabled,
  onChange,
}: {
  field: FramingField;
  value: PictureFraming;
  disabled: boolean;
  onChange: (value: PictureFraming) => void;
}) {
  const t = useText();
  const gesture = useRangeGesture();
  // Enquadramento do começo do gesto: Esc volta a ele sem fechar a janela (REF-004).
  const start = useRef<PictureFraming | null>(null);
  const { min, max } = framingLimits[field];
  const place = (at: number) => ((at - min) / (max - min)) * 100;
  // A rotação parte do meio: o trecho pintado mostra o lado do giro.
  const from = field === "rotation" ? place(0) : 0;
  const at = place(value[field]);
  return (
    <div
      className="astro-slider-track"
      style={
        {
          "--fill-start": `${Math.min(from, at)}%`,
          "--fill-width": `${Math.abs(at - from)}%`,
        } as CSSProperties
      }
    >
      <span aria-hidden className="astro-rail">
        <span />
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={1}
        value={value[field]}
        aria-label={t(framingLabels[field])}
        aria-valuetext={showFraming(field, value[field])}
        disabled={disabled}
        onPointerDown={(event) => {
          if (!gesture.down(event)) start.current = value;
        }}
        onPointerUp={() => (start.current = null)}
        onPointerCancel={() => (start.current = null)}
        onBlur={() => {
          gesture.blur();
          start.current = null;
        }}
        onKeyDown={(event) => {
          gesture.escape(event, () => {
            if (start.current === null) return false;
            onChange(start.current);
            start.current = null;
            return true;
          });
        }}
        onChange={(event) => {
          // O limite pode aproximar a posição no meio do gesto: cada passo
          // parte do começo dele, e voltar ao valor devolve a posição.
          if (!gesture.ignoring)
            onChange({
              ...(start.current ?? value),
              [field]: event.currentTarget.valueAsNumber,
            });
        }}
      />
    </div>
  );
}

const arrows: Record<string, readonly [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** Sem rolar por este tempo, a próxima volta da roda é outra sequência. */
const SCROLL_PAUSE_MS = 300;

/**
 * Área da prévia. Com uma imagem para enquadrar, arrastar ou usar as setas (1%,
 * com Shift 10%) muda a posição; Esc durante o arraste volta ao começo dele. A
 * roda do mouse muda a escala.
 */
function Stage({
  ref,
  size,
  over,
  framing,
  disabled,
  labelledBy,
  describedBy,
  onChange,
  onZoom,
  children,
}: {
  ref: RefObject<HTMLDivElement | null>;
  size: string;
  over: boolean;
  framing: PictureFraming | null;
  disabled: boolean;
  labelledBy: string;
  describedBy: string;
  onChange: (value: PictureFraming) => void;
  onZoom: (value: PictureFraming) => void;
  children: ReactNode;
}) {
  const t = useText();
  const id = useId();
  const crop = useRef<HTMLDivElement>(null);
  const drag = useRef<{
    pointer: number;
    left: number;
    top: number;
    from: PictureFraming;
  } | null>(null);
  // Escala pela roda. Como no controle deslizante, cada passo parte de onde a
  // roda começou: reduzir e ampliar de volta devolve também a posição. `scale`
  // guarda a fração que um touchpad ainda não completou.
  const zoom = useRef<{
    from: PictureFraming;
    scale: number;
    /** Última escala pedida: a tela pode ainda não ter chegado a ela. */
    asked: number;
  } | null>(null);
  const zooming = useRef(false);
  useEffect(() => {
    // Qualquer outra mudança encerra a sequência.
    if (!zooming.current) zoom.current = null;
    zooming.current = false;
  }, [framing]);
  // Quem rola a janela estreita não muda a foto que passa sob o ponteiro: uma
  // sequência que começou fora da área continua só rolando.
  const scrolling = useRef(-Infinity);
  useEffect(() => {
    const scroll = (event: WheelEvent) => {
      const inside = ref.current?.contains(event.target as Node);
      if (!inside || event.timeStamp - scrolling.current < SCROLL_PAUSE_MS)
        scrolling.current = event.timeStamp;
    };
    window.addEventListener("wheel", scroll, { capture: true, passive: true });
    return () => window.removeEventListener("wheel", scroll, { capture: true });
  }, [ref]);
  useEffect(() => {
    const area = ref.current;
    if (!area || !framing || disabled) return;
    const turn = (event: WheelEvent) => {
      if (event.deltaY === 0 || scrolling.current === event.timeStamp) return;
      // A janela não rola junto. O React registra a roda como passiva.
      event.preventDefault();
      zoom.current ??= {
        from: framing,
        scale: framing.scale,
        asked: framing.scale,
      };
      zoom.current.scale = wheelScale(zoom.current.scale, event);
      const scale = Math.round(zoom.current.scale);
      if (scale === zoom.current.asked) return;
      zoom.current.asked = scale;
      zooming.current = true;
      onZoom({ ...zoom.current.from, scale });
    };
    area.addEventListener("wheel", turn, { passive: false });
    return () => area.removeEventListener("wheel", turn);
  });
  const common = {
    ref,
    className: "device-editor-stage",
    "data-size": size,
    "data-over": over || undefined,
  };
  if (!framing) return <div {...common}>{children}</div>;

  const end = () => (drag.current = null);
  function begin(event: PointerEvent<HTMLDivElement>) {
    if (disabled || !framing || event.button !== 0 || drag.current) return;
    // Sem seleção de texto; o foco, que isto também impede, vai à mão.
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      pointer: event.pointerId,
      left: event.clientX,
      top: event.clientY,
      from: framing,
    };
  }
  function move(event: PointerEvent) {
    const side = crop.current?.offsetWidth;
    if (!side || drag.current?.pointer !== event.pointerId) return;
    const { left, top, from } = drag.current;
    onChange({
      ...(framing ?? from),
      x: from.x + ((event.clientX - left) / side) * 1000,
      y: from.y + ((event.clientY - top) / side) * 1000,
    });
  }
  function press(event: KeyboardEvent) {
    if (disabled || !framing) return;
    if (event.key === "Escape" && drag.current) {
      event.preventDefault();
      onChange(drag.current.from);
      return end();
    }
    const arrow = arrows[event.key];
    if (!arrow || event.ctrlKey || event.altKey || event.metaKey) return;
    event.preventDefault();
    const step = event.shiftKey ? 100 : 10;
    onChange({
      ...framing,
      x: framing.x + arrow[0] * step,
      y: framing.y + arrow[1] * step,
    });
  }
  const percent = (value: number) =>
    String(Math.round(value / 10)).replace("-", "−");
  return (
    <div
      {...common}
      role="group"
      tabIndex={disabled ? -1 : 0}
      aria-labelledby={labelledBy}
      aria-describedby={`${describedBy} ${id}`}
      onPointerDown={begin}
      onPointerMove={move}
      onPointerUp={end}
      onPointerCancel={end}
      onLostPointerCapture={end}
      onKeyDown={press}
    >
      <div ref={crop} className="device-editor-crop">
        {children}
      </div>
      <output id={id} className="sr-only">
        {t("Horizontal {x}%, vertical {y}%")
          .replace("{x}", percent(framing.x))
          .replace("{y}", percent(framing.y))}
      </output>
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
