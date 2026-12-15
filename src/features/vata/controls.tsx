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
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react";
import type { DirectionSet, EffectModel } from "../../lib/contracts";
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
import { catalogKey } from "./catalog-keys";
import { onPointerRelease, rangeKeys } from "../../lib/range-gesture";
import {
  directionLabels,
  effectName,
  snapLevel,
  type DirectionChoice,
} from "./model";

/**
 * Slider de níveis inteiros brutos (0–N). Mostra o nível, nunca uma
 * porcentagem. Com `onCommit`, o arraste é um rascunho local preso aos níveis
 * `allowed`, e a intenção sai só ao fim do gesto (soltar, tecla ou saída).
 */
export function SteppedSlider({
  label,
  value,
  max,
  disabled,
  onChange,
  allowed,
  onCommit,
}: {
  label: Text;
  value: number;
  max: number;
  disabled: boolean;
  onChange?: (value: number) => void;
  allowed?: readonly number[];
  onCommit?: (value: number) => void;
}) {
  const t = useText();
  const id = useId();
  const [drag, setDrag] = useState<number | null>(null);
  // Esc descarta o rascunho e o gesto em curso (arraste ou tecla mantida):
  // o restante dele não recria nem confirma o rascunho.
  const cancelled = useRef<"pointer" | "key" | null>(null);
  const pointer = useRef(false);
  const shown = drag ?? value;
  const confirm = () => {
    if (drag === null) return;
    setDrag(null);
    if (drag !== value) onCommit?.(drag);
  };
  // Fim do gesto: confirma o rascunho, salvo se o Esc o descartou.
  const commit = (event?: { type: string; key?: unknown }) => {
    if (event?.type === "keyup") {
      if (event.key === "Escape") return;
      if (
        cancelled.current === "key" &&
        typeof event.key === "string" &&
        rangeKeys.has(event.key)
      ) {
        cancelled.current = null;
        return;
      }
    }
    if (cancelled.current === null) confirm();
  };
  return (
    <div className="astro-slider vata-slider">
      <div className="astro-row">
        <span className="astro-label">
          <label htmlFor={id}>{t(label)}</label>
        </span>
        <output className="astro-value" htmlFor={id}>
          {shown}
        </output>
      </div>
      <div
        className="astro-slider-track"
        data-value="true"
        style={{ "--fill-width": `${(shown / max) * 100}%` } as CSSProperties}
      >
        <span aria-hidden className="astro-rail">
          <span />
        </span>
        <input
          id={id}
          type="range"
          min={0}
          max={max}
          step={1}
          value={shown}
          disabled={disabled}
          aria-valuetext={`${shown} / ${max}`}
          onChange={(event) => {
            const next = event.currentTarget.valueAsNumber;
            if (!onCommit) onChange?.(next);
            else if (!cancelled.current)
              setDrag(snapLevel(next, shown, allowed ?? []));
          }}
          onPointerDown={() => {
            pointer.current = true;
            cancelled.current = null;
            onPointerRelease(() => {
              pointer.current = false;
              if (cancelled.current === "pointer") cancelled.current = null;
            });
          }}
          onKeyDown={(event) => {
            if (event.key !== "Escape") {
              // Uma nova tecla de ajuste inicia outro gesto de teclado.
              if (
                cancelled.current === "key" &&
                !event.repeat &&
                rangeKeys.has(event.key)
              )
                cancelled.current = null;
              return;
            }
            if (drag === null) return;
            event.preventDefault();
            cancelled.current = pointer.current ? "pointer" : "key";
            setDrag(null);
          }}
          onPointerUp={commit}
          onKeyUp={commit}
          onBlur={() => {
            cancelled.current = null;
            confirm();
          }}
        />
      </div>
      <div className="astro-scale" aria-hidden>
        <span>0</span>
        <span />
        <span>{max}</span>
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
  const [open, setOpen] = useState(false);
  const [placement, setPlacement] = useState<"below" | "above">("below");
  const selected = Math.max(
    0,
    effects.findIndex((effect) => effect.id === mode),
  );
  const [active, setActive] = useState(selected);
  const current =
    mode === null ? placeholder : effectName(mode, t("Efeito desconhecido"));

  function show() {
    if (disabled) return;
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
  }, [open, active]);

  useEffect(() => {
    if (!open) return;
    function outside(event: globalThis.PointerEvent) {
      const target = event.target as Node;
      if (!list.current?.contains(target) && !trigger.current?.contains(target))
        setOpen(false);
    }
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);

  function navigate(event: KeyboardEvent<HTMLUListElement>) {
    const action = catalogKey(event.key, active, effects.length - 1);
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
          ref={list}
          id={listId}
          role="listbox"
          tabIndex={-1}
          aria-labelledby={labelId}
          aria-activedescendant={`${listId}-${effects[active]?.id}`}
          className="vata-catalog alloy-popover"
          data-placement={placement}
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
  spread_gather: [Maximize2, Minimize2],
  left_right: [ArrowLeft, ArrowRight],
} as const satisfies Record<DirectionSet, readonly unknown[]>;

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
  const choices: readonly DirectionChoice[] = ["first", "second"];
  return (
    <div role="radiogroup" aria-labelledby={labelId} className="vata-segmented">
      {choices.map((choice, index) => {
        const Icon = directionIcons[set][index === 0 ? 0 : 1];
        const label = directionLabels[set][index === 0 ? 0 : 1];
        return (
          <button
            key={choice}
            type="button"
            role="radio"
            aria-checked={value === choice}
            disabled={disabled}
            className="alloy-button"
            onClick={() => onChange(choice)}
          >
            <Icon aria-hidden size={16} />
            {t(label)}
          </button>
        );
      })}
    </div>
  );
}

/** Amostra e HEX abaixo do rótulo; o clique abre o editor. */
export function ColorField({
  color,
  disabled,
  labelId,
  onOpen,
}: {
  color: Rgb;
  disabled: boolean;
  labelId: string;
  onOpen: () => void;
}) {
  const hex = rgbToHex(color);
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
        style={{ background: hex } as CSSProperties}
      />
      <span id={hexId} className="vata-hex">
        {hex}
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
  applied,
  onApply,
  onClose,
}: {
  applied: Rgb;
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
    if (!valid) {
      setInvalid(true);
      field.current?.focus();
      return;
    }
    if (!sameColor(draft, applied)) onApply(draft);
    onClose();
  };

  return (
    <SettingsDialog
      label="Cor das teclas"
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
            onClick={apply}
          >
            {t("Aplicar cor")}
          </button>
        </div>
      </div>
    </SettingsDialog>
  );
}

/** Quatro posições de paleta, cada uma com cor e nome (Surmount). */
export function PaletteControl({
  choices,
  value,
  disabled,
  labelId,
  onChange,
}: {
  choices: ReadonlyArray<{ name: Text; color: Rgb }>;
  value: number;
  disabled: boolean;
  labelId: string;
  onChange: (index: number) => void;
}) {
  const t = useText();
  return (
    <div role="radiogroup" aria-labelledby={labelId} className="vata-palette">
      {choices.map((choice, index) => (
        <button
          key={choice.name}
          type="button"
          role="radio"
          aria-checked={value === index}
          disabled={disabled}
          className="alloy-button"
          onClick={() => onChange(index)}
        >
          <span
            aria-hidden
            className="vata-swatch vata-swatch-small"
            style={{ background: rgbToHex(choice.color) }}
          />
          {t(choice.name)}
        </button>
      ))}
    </div>
  );
}

export function Note({ children }: { children: ReactNode }) {
  return <p className="vata-note">{children}</p>;
}
