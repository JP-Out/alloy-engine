import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Check,
  ChevronDown,
  Maximize2,
  Minimize2,
} from "lucide-react";
import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from "react";
import type { DirectionSet, EffectModel } from "../../lib/contracts";
import { useLeaveRef } from "../../lib/motion";
import { useText, type Text } from "../../lib/i18n";
import { SettingsDialog } from "../settings/controls";
import {
  hsvToRgb,
  parseHex,
  rgbToHex,
  rgbToHsv,
  sameColor,
  type Hsv,
  type Rgb,
} from "./color";
import { catalogGrid, catalogKey } from "./catalog-keys";
import {
  levelForKey,
  levelPercent,
  levelPosition,
  moveLevel,
  nearestLevel,
  type Direction,
  type Levels,
} from "../../lib/level-scale";
import { rangeKeys, useRangeGesture } from "../../lib/range-gesture";
import {
  directionLabels,
  directionOrder,
  effectName,
  type DirectionChoice,
} from "./model";
import { PALETTES, paletteEnds } from "./surmount";

/**
 * Cada alteração desabilita o controle enquanto está pendente, e o navegador
 * tira o foco dele. Devolve o foco ao reabilitar, para as teclas seguirem
 * valendo, salvo se o usuário já focou outro elemento. `control` é o próprio
 * campo ou o grupo que contém as opções.
 */
function useRefocus(
  control: RefObject<HTMLElement | null>,
  unavailable: boolean,
) {
  const refocus = useRef<{ from: HTMLElement; focusVisible: boolean } | null>(
    null,
  );
  useLayoutEffect(() => {
    const active = document.activeElement;
    if (unavailable) {
      refocus.current =
        active instanceof HTMLElement && control.current?.contains(active)
          ? { from: active, focusVisible: active.matches(":focus-visible") }
          : null;
    } else if (refocus.current) {
      // O contorno de teclado volta só se estava visível.
      const { from, focusVisible } = refocus.current;
      const options = { preventScroll: true, focusVisible };
      refocus.current = null;
      if (active === null || active === document.body) from.focus(options);
    }
  }, [control, unavailable]);
}

/**
 * Slider de níveis em escala percentual (REF-040). `levels` são os níveis que
 * o núcleo oferece: 0% é o menor e 100% o maior, com uma marca em cada um. O
 * nível nativo só aparece no texto do leitor de tela. Com `onCommit`, o arraste
 * é um rascunho local e a intenção sai só ao fim do gesto (soltar, tecla ou
 * saída).
 */
export function SteppedSlider({
  label,
  value,
  levels,
  disabled,
  paused = false,
  choosing = false,
  onChange,
  onCommit,
}: {
  label: Text;
  /** `null` à espera da leitura. */
  value: number | null;
  levels: Levels;
  disabled: boolean;
  /** Relendo: espera sem se apagar. */
  paused?: boolean;
  /**
   * O valor atual não é um nível do controle, mas um nível pode ser escolhido
   * (iluminação apagada sem referência para religar). Sem isso, um valor fora
   * da lista deixa o controle indisponível.
   */
  choosing?: boolean;
  onChange?: (value: number) => void;
  onCommit?: (value: number) => void;
}) {
  const t = useText();
  const id = useId();
  const [drag, setDrag] = useState<number | null>(null);
  // Esc descarta o rascunho e o gesto em curso; o restante dele não o
  // recria nem o confirma (REF-004).
  const gesture = useRangeGesture();
  // Ponteiro em curso e o último ponto dele, que dá o sentido do gesto.
  const pointer = useRef<{ last: number | null } | null>(null);
  const shown =
    drag ?? (value !== null && levels.includes(value) ? value : null);
  const min = levels[0] ?? 0;
  const max = levels.at(-1) ?? 0;
  const single = min === max;
  const idle =
    disabled || single || (shown === null && !choosing) || levels.length === 0;
  const unavailable = idle || paused;
  const input = useRef<HTMLInputElement>(null);
  useRefocus(input, unavailable);
  const position = shown === null ? 0 : levelPosition(shown, levels);
  const percent = shown === null ? "—" : `${levelPercent(shown, levels)}%`;
  const spoken =
    shown === null
      ? percent
      : `${percent}, ${
          single
            ? `${t("nível")} ${shown}`
            : t("nível {level} de {min} a {max}")
                .replace("{level}", String(shown))
                .replace("{min}", String(min))
                .replace("{max}", String(max))
        }`;
  const choose = (next: number | null) => {
    if (next === null) return;
    if (onCommit) setDrag(next);
    else if (next !== value) onChange?.(next);
  };
  const confirm = () => {
    if (drag === null) return;
    setDrag(null);
    if (drag !== value) onCommit?.(drag);
  };
  return (
    <div
      className="astro-slider vata-slider"
      data-rereading={(paused && !idle) || undefined}
    >
      <div className="astro-row">
        <span className="astro-label">
          <label htmlFor={id}>{t(label)}</label>
        </span>
        <output className="astro-value" htmlFor={id}>
          {percent}
        </output>
      </div>
      <div
        className="astro-slider-track"
        data-value={shown !== null}
        style={{ "--fill-width": `${position}%` } as CSSProperties}
      >
        <span aria-hidden className="astro-rail">
          <span />
          {levels.map((level) => (
            <i
              key={level}
              style={{ insetInlineStart: `${levelPosition(level, levels)}%` }}
            />
          ))}
        </span>
        <input
          ref={input}
          id={id}
          type="range"
          // Com um só nível, a alça fica em 100%.
          min={single ? min - 1 : min}
          max={max}
          // O ponto exato do gesto escolhe o nível legal mais próximo.
          step="any"
          value={shown ?? min}
          disabled={unavailable}
          aria-valuetext={spoken}
          onChange={(event) => {
            if (gesture.ignoring) return;
            const point = event.currentTarget.valueAsNumber;
            const active = pointer.current;
            if (active) {
              const direction =
                active.last === null ? 0 : Math.sign(point - active.last);
              active.last = point;
              choose(nearestLevel(point, levels, direction as Direction));
            } else {
              // Incremento de tecnologia assistiva: anda ao menos um nível.
              choose(moveLevel(shown ?? min, point, levels));
            }
          }}
          onPointerDown={(event) => {
            if (!gesture.down(event) && event.button === 0)
              pointer.current ??= { last: null };
          }}
          onPointerUp={() => {
            const active = pointer.current;
            pointer.current = null;
            if (gesture.ignoring) return;
            // Sem valor, um clique no início não muda o campo: escolhe o menor.
            if (active && active.last === null && shown === null)
              onCommit?.(min);
            else confirm();
          }}
          onPointerCancel={() => {
            pointer.current = null;
            setDrag(null);
          }}
          onKeyDown={(event) => {
            if (
              gesture.escape(event, () => {
                if (drag === null) return false;
                pointer.current = null;
                setDrag(null);
                return true;
              })
            )
              return;
            const ignoring = gesture.down(event);
            if (!rangeKeys.has(event.key)) return;
            if (ignoring) event.preventDefault();
            else if (!event.ctrlKey && !event.altKey && !event.metaKey) {
              event.preventDefault();
              choose(levelForKey(event.key, shown, levels));
            }
          }}
          onKeyUp={(event) => {
            // Só a soltura de uma tecla de ajuste encerra um gesto de teclado.
            if (!gesture.up(event) && rangeKeys.has(event.key)) confirm();
          }}
          onBlur={() => {
            pointer.current = null;
            gesture.blur();
            confirm();
          }}
        />
      </div>
      <div className="astro-scale" aria-hidden>
        <span>0%</span>
        <span>100%</span>
      </div>
    </div>
  );
}

/** Rótulo de um campo no padrão do Figma (Control Label 16/22). */
export function FieldLabel({ id, text }: { id: string; text: Text }) {
  const t = useText();
  return (
    <span className="vata-label" id={id}>
      {t(text)}
    </span>
  );
}

/* Medidas da lista em colunas, em px (REF-041): coluna de 192 com vão de 4,
   mais o recuo e a borda da lista. Iguais às de `.vata-catalog`. */
const catalogGap = 4;
const catalogStep = 192 + catalogGap;
const catalogEdge = 10;

/** Seletor do catálogo de efeitos. A superfície inteira abre a lista. */
export function EffectPicker({
  effects,
  mode,
  placeholder = "",
  disabled,
  onSelect,
  labelId,
}: {
  effects: readonly EffectModel[];
  /** `null` quando não há leitura: o seletor mostra `placeholder` e fica sem seleção. */
  mode: number | null;
  placeholder?: string;
  disabled: boolean;
  onSelect: (id: number) => void;
  labelId: string;
}) {
  const t = useText();
  const listId = useId();
  const valueId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const listRef = useLeaveRef(list);
  const [open, setOpen] = useState(false);
  const [placement, setPlacement] = useState<"below" | "above">("below");
  const [fit, setFit] = useState(1);
  const { columns, rows } = catalogGrid(effects.length, fit);
  const selected = Math.max(
    0,
    effects.findIndex((effect) => effect.id === mode),
  );
  const [active, setActive] = useState(selected);
  const current =
    mode === null ? placeholder : effectName(mode, t("Efeito desconhecido"));

  /** Quantas colunas cabem do seletor até a borda da área do cartão. */
  const measure = useCallback(() => {
    const button = trigger.current;
    const area = button?.closest(".vata-grid")?.getBoundingClientRect();
    if (!button || !area) return;
    const width = area.right - button.getBoundingClientRect().left;
    setFit(Math.floor((width - catalogEdge + catalogGap) / catalogStep));
  }, []);

  function show() {
    if (disabled) return;
    measure();
    const box = trigger.current?.getBoundingClientRect();
    if (box) {
      const below = window.innerHeight - box.bottom;
      setPlacement(below < 320 && box.top > below ? "above" : "below");
    }
    setActive(selected);
    setOpen(true);
  }

  function close(restoreFocus: boolean) {
    setOpen(false);
    if (restoreFocus) trigger.current?.focus({ preventScroll: true });
  }

  function choose(index: number) {
    const effect = effects[index];
    if (effect) onSelect(effect.id);
    close(true);
  }

  useLayoutEffect(() => {
    if (!open) return;
    list.current?.focus({ preventScroll: true });
    list.current
      ?.querySelector<HTMLElement>('[role="option"][data-active="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [open, active, rows]);

  useEffect(() => {
    if (!open) return;
    function outside(event: globalThis.PointerEvent) {
      const target = event.target as Node;
      if (!list.current?.contains(target) && !trigger.current?.contains(target))
        setOpen(false);
    }
    document.addEventListener("pointerdown", outside);
    window.addEventListener("resize", measure);
    return () => {
      document.removeEventListener("pointerdown", outside);
      window.removeEventListener("resize", measure);
    };
  }, [open, measure]);

  function navigate(event: KeyboardEvent<HTMLUListElement>) {
    const action = catalogKey(event.key, active, effects.length - 1, rows);
    if (!action) return;
    // Tab e Shift+Tab seguem o padrão do navegador, a partir do botão.
    if (action.type !== "leave") event.preventDefault();
    if (action.type === "move") setActive(action.index);
    else if (action.type === "choose") choose(active);
    else close(true);
  }

  return (
    <div className="vata-picker-wrap">
      <button
        ref={trigger}
        type="button"
        className="vata-picker alloy-button"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-labelledby={`${labelId} ${valueId}`}
        data-state={open ? "open" : undefined}
        disabled={disabled}
        onClick={() => (open ? close(false) : show())}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            event.preventDefault();
            show();
          }
        }}
      >
        <span id={valueId}>{current}</span>
        <ChevronDown
          aria-hidden
          size={18}
          className="vata-chevron"
          data-open={open}
        />
      </button>
      {open && (
        <ul
          ref={listRef}
          id={listId}
          role="listbox"
          tabIndex={-1}
          aria-labelledby={labelId}
          aria-activedescendant={`${listId}-${effects[active]?.id}`}
          className="vata-catalog alloy-popover"
          data-placement={placement}
          data-columns={columns > 1 ? columns : undefined}
          style={
            columns > 1
              ? {
                  gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
                  gridTemplateRows: `repeat(${rows}, auto)`,
                  inlineSize: columns * catalogStep - catalogGap + catalogEdge,
                }
              : undefined
          }
          onKeyDown={navigate}
        >
          {effects.map((effect, index) => (
            <li
              key={effect.id}
              id={`${listId}-${effect.id}`}
              role="option"
              aria-selected={effect.id === mode}
              data-active={index === active}
              onPointerEnter={() => setActive(index)}
              onClick={() => choose(index)}
            >
              <span>{effect.name}</span>
              {effect.id === mode && <Check aria-hidden size={16} />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

const directionIcons = {
  up_down: [ArrowUp, ArrowDown],
  gather_spread: [Minimize2, Maximize2],
  left_right: [ArrowLeft, ArrowRight],
  right_left: [ArrowRight, ArrowLeft],
} as const satisfies Record<DirectionSet, readonly unknown[]>;

const choiceSteps: Record<string, 1 | -1> = {
  ArrowLeft: -1,
  ArrowUp: -1,
  ArrowRight: 1,
  ArrowDown: 1,
};

/**
 * Grupo de opções com o teclado de um grupo de rádio (REF-083): Tab entra pela
 * opção marcada, e as setas escolhem a vizinha, dando a volta nas pontas. Cada
 * escolha é uma alteração no teclado: segurar a seta vale um passo só.
 */
function ChoiceGroup({
  className,
  labelId,
  disabled,
  children,
}: {
  className: string;
  labelId: string;
  disabled: boolean;
  children: ReactNode;
}) {
  const group = useRef<HTMLDivElement>(null);
  useRefocus(group, disabled);
  return (
    <div
      ref={group}
      role="radiogroup"
      aria-labelledby={labelId}
      className={className}
      onKeyDown={(event) => {
        const step = choiceSteps[event.key];
        if (!step || event.ctrlKey || event.altKey || event.metaKey) return;
        event.preventDefault();
        if (event.repeat) return;
        const options = [
          ...event.currentTarget.querySelectorAll<HTMLElement>(
            '[role="radio"]',
          ),
        ];
        const from = options.findIndex((option) => option === event.target);
        const next = options.at((from + step) % options.length);
        next?.focus();
        next?.click();
      }}
    >
      {children}
    </div>
  );
}

/** Duas opções com ícone e texto. Sem valor reconhecido, nenhuma fica ativa. */
export function DirectionControl({
  set,
  value,
  disabled,
  labelId,
  onChange,
}: {
  set: DirectionSet;
  value: DirectionChoice | null;
  disabled: boolean;
  labelId: string;
  onChange: (value: DirectionChoice) => void;
}) {
  const t = useText();
  const order = directionOrder(set);
  return (
    <ChoiceGroup
      className="vata-segmented"
      labelId={labelId}
      disabled={disabled}
    >
      {order.map((choice) => {
        const index = choice === "first" ? 0 : 1;
        const Icon = directionIcons[set][index];
        const label = directionLabels[set][index];
        return (
          <button
            key={choice}
            type="button"
            role="radio"
            aria-checked={value === choice}
            tabIndex={choice === (value ?? order[0]) ? 0 : -1}
            disabled={disabled}
            className="alloy-button"
            onClick={() => onChange(choice)}
          >
            <Icon aria-hidden size={16} />
            {t(label)}
          </button>
        );
      })}
    </ChoiceGroup>
  );
}

function paletteSample(position: number) {
  const { rest, strong } = paletteEnds(position);
  return `linear-gradient(135deg, ${rgbToHex(rest)} 50%, ${rgbToHex(strong)} 50%)`;
}

/** Amostra e HEX abaixo do rótulo; o clique abre o editor. */
export function ColorField({
  color,
  disabled,
  labelId,
  onOpen,
}: {
  /** `null` à espera da leitura. */
  color: Rgb | null;
  disabled: boolean;
  labelId: string;
  onOpen: () => void;
}) {
  const hex = color && rgbToHex(color);
  const hexId = useId();
  return (
    <button
      type="button"
      className="vata-color-field alloy-button"
      aria-labelledby={`${labelId} ${hexId}`}
      aria-haspopup="dialog"
      disabled={disabled}
      onClick={onOpen}
    >
      <span
        aria-hidden
        className="vata-swatch"
        style={{ background: hex ?? "transparent" } as CSSProperties}
      />
      <span id={hexId} className="vata-hex">
        {hex ?? "—"}
      </span>
    </button>
  );
}

const SV_STEP = 0.01;

function clamp01(value: number) {
  return Math.min(1, Math.max(0, value));
}

/**
 * Editor HSV com rascunho local. Arrastar, digitar ou usar o teclado só altera o
 * rascunho; **Aplicar cor** (ou Enter com HEX válido) confirma uma vez.
 */
export function ColorEditor({
  title,
  applied,
  paused = false,
  mixed = false,
  onApply,
  onClose,
}: {
  title?: string;
  applied: Rgb;
  /** Relendo o teclado: a cor não seria enviada. */
  paused?: boolean;
  /** `applied` é só uma das cores atuais: aplicar a mesma também é mudança. */
  mixed?: boolean;
  onApply: (color: Rgb) => void;
  onClose: () => void;
}) {
  const t = useText();
  const hexId = useId();
  const hintId = useId();
  const errorId = useId();
  const field = useRef<HTMLInputElement>(null);
  const plane = useRef<HTMLDivElement>(null);
  const [hsv, setHsv] = useState<Hsv>(() => rgbToHsv(applied));
  const [text, setText] = useState(() => rgbToHex(applied));
  const [invalid, setInvalid] = useState(false);
  const draft = hsvToRgb(hsv);

  function update(next: Hsv) {
    setHsv(next);
    setText(rgbToHex(hsvToRgb(next)));
    setInvalid(false);
  }

  function pick(event: PointerEvent<HTMLDivElement>) {
    const box = plane.current?.getBoundingClientRect();
    if (!box) return;
    update({
      h: hsv.h,
      s: clamp01((event.clientX - box.left) / box.width),
      v: clamp01(1 - (event.clientY - box.top) / box.height),
    });
  }

  function planeKey(event: KeyboardEvent<HTMLDivElement>) {
    const big = event.shiftKey ? 10 : 1;
    const delta: Record<string, [number, number]> = {
      ArrowLeft: [-SV_STEP * big, 0],
      ArrowRight: [SV_STEP * big, 0],
      ArrowUp: [0, SV_STEP * big],
      ArrowDown: [0, -SV_STEP * big],
    };
    const change = delta[event.key];
    if (!change) return;
    event.preventDefault();
    update({
      h: hsv.h,
      s: clamp01(hsv.s + change[0]),
      v: clamp01(hsv.v + change[1]),
    });
  }

  function edit(value: string) {
    setText(value);
    const parsed = parseHex(value);
    // O erro só aparece ao sair do campo ou ao aplicar; digitar o corrige.
    if (parsed) {
      setInvalid(false);
      setHsv(rgbToHsv(parsed, hsv.h));
    }
  }

  const valid = parseHex(text) !== null;
  const hex = rgbToHex(draft);
  const apply = () => {
    if (paused) return;
    if (!valid) {
      setInvalid(true);
      field.current?.focus();
      return;
    }
    if (mixed || !sameColor(draft, applied)) onApply(draft);
    onClose();
  };

  return (
    <SettingsDialog
      label="Cor das teclas"
      title={title}
      className="vata-color-dialog"
      onClose={onClose}
    >
      <div className="vata-editor">
        <div
          ref={plane}
          className="vata-plane"
          role="slider"
          tabIndex={0}
          aria-label={t("Saturação e valor")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(hsv.s * 100)}
          aria-valuetext={`${t("Saturação")} ${Math.round(hsv.s * 100)}%, ${t("Valor")} ${Math.round(hsv.v * 100)}%`}
          style={
            {
              "--hue": rgbToHex(hsvToRgb({ h: hsv.h, s: 1, v: 1 })),
              "--x": `${hsv.s * 100}%`,
              "--y": `${(1 - hsv.v) * 100}%`,
            } as CSSProperties
          }
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture(event.pointerId);
            pick(event);
          }}
          onPointerMove={(event) => {
            if (event.currentTarget.hasPointerCapture(event.pointerId))
              pick(event);
          }}
          onKeyDown={planeKey}
        >
          <span aria-hidden className="vata-plane-cursor" />
        </div>
        <input
          className="vata-hue"
          type="range"
          min={0}
          max={359}
          step={1}
          value={Math.round(hsv.h) % 360}
          aria-label={t("Matiz")}
          onChange={(event) =>
            update({ ...hsv, h: event.currentTarget.valueAsNumber })
          }
        />
        <div className="vata-editor-value">
          <span className="vata-editor-sample">
            <span
              aria-hidden
              className="vata-swatch vata-swatch-draft"
              style={{ background: hex }}
            />
            <span>{t("Cor selecionada")}</span>
          </span>
          <label
            className="vata-hex-field"
            htmlFor={hexId}
            data-invalid={invalid}
          >
            <span>HEX</span>
            <input
              ref={field}
              id={hexId}
              value={text}
              maxLength={7}
              spellCheck={false}
              autoComplete="off"
              aria-invalid={invalid}
              aria-describedby={invalid ? `${hintId} ${errorId}` : hintId}
              onChange={(event) => edit(event.currentTarget.value)}
              onBlur={() => {
                const parsed = parseHex(text);
                if (parsed) setText(rgbToHex(parsed));
                else setInvalid(true);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  apply();
                }
              }}
            />
          </label>
        </div>
        <span id={hintId} className="sr-only">
          {t("Formato: #RRGGBB.")}
        </span>
        {invalid && (
          <p id={errorId} role="alert" className="vata-error">
            {t("Use seis dígitos hexadecimais, como #FF0000.")}
          </p>
        )}
        <div className="vata-editor-actions">
          <button type="button" className="alloy-button" onClick={onClose}>
            {t("Cancelar")}
          </button>
          <button
            type="button"
            className="alloy-button vata-apply"
            aria-disabled={paused || undefined}
            onClick={apply}
          >
            {t("Aplicar cor")}
          </button>
        </div>
      </div>
    </SettingsDialog>
  );
}

/**
 * Quatro posições de paleta (Surmount). A amostra traz a cor com o teclado
 * parado e a cor com digitação. Sem posição reconhecida, nenhuma fica ativa.
 */
export function PaletteControl({
  value,
  disabled,
  labelId,
  onChange,
}: {
  value: number | null;
  disabled: boolean;
  labelId: string;
  onChange: (index: number) => void;
}) {
  const t = useText();
  return (
    <ChoiceGroup className="vata-palette" labelId={labelId} disabled={disabled}>
      {PALETTES.map((choice, index) => (
        <button
          key={choice.name}
          type="button"
          role="radio"
          aria-checked={value === index}
          tabIndex={index === (value ?? 0) ? 0 : -1}
          disabled={disabled}
          className="alloy-button"
          onClick={() => onChange(index)}
        >
          <span
            aria-hidden
            className="vata-swatch vata-swatch-small"
            style={{ background: paletteSample(index) }}
          />
          {t(choice.name)}
        </button>
      ))}
    </ChoiceGroup>
  );
}

export function Note({ children }: { children: ReactNode }) {
  return <p className="vata-note">{children}</p>;
}
