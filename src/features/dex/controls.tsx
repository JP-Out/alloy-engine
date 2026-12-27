import { useContext, useId, useRef, useState, type CSSProperties } from "react";
import { LocaleContext, useText, type Text } from "../../lib/i18n";
import { rangeKeys, useRangeGesture } from "../../lib/range-gesture";
import { dpiIndex, dpiText } from "./model";

/** Marcas do trilho, espaçadas por igual (REF-050). */
const MARKS = [0, 20, 40, 60, 80, 100];

/**
 * Slider de DPI sobre os valores que o mouse aceita. Envia um valor por gesto
 * concluído: ao soltar o ponteiro ou a tecla. Esc descarta o gesto (REF-004).
 */
export function DpiSlider({
  label,
  value,
  other,
  values,
  disabled,
  onCommit,
}: {
  label: Text;
  value: number | null;
  /** DPI do outro eixo, quando o slider ajusta os dois juntos. */
  other?: number;
  values: readonly number[];
  disabled: boolean;
  onCommit: (value: number) => Promise<void>;
}) {
  const t = useText();
  const id = useId();
  const locale = useContext(LocaleContext);
  const format = new Intl.NumberFormat(locale);
  const range = useRangeGesture();
  const [draft, setDraft] = useState<number | null>(null);
  const draftValue = useRef<number | null>(null);
  const gesture = useRef(false);
  const heldKey = useRef<string | null>(null);
  const serial = useRef(0);

  const last = Math.max(values.length - 1, 1);
  const index = draft ?? (value === null ? 0 : dpiIndex(value, values));
  const shown = draft === null ? value : (values[draft] ?? value);
  const text =
    shown === null
      ? "—"
      : dpiText(shown, draft === null ? (other ?? shown) : shown, format);

  function clear() {
    gesture.current = false;
    heldKey.current = null;
    draftValue.current = null;
    setDraft(null);
  }

  async function finish() {
    if (!gesture.current) return;
    gesture.current = false;
    heldKey.current = null;
    const next = values[draftValue.current ?? -1];
    if (next === undefined) return clear();
    const request = ++serial.current;
    await onCommit(next);
    // Um gesto novo, começado durante o envio, continua à vista.
    if (serial.current === request && !gesture.current) clear();
  }

  return (
    <div className="astro-slider vata-slider dex-slider" data-off={disabled}>
      <div className="astro-row">
        <span className="astro-label">
          <label htmlFor={id}>{t(label)}</label>
        </span>
        <output className="astro-value" htmlFor={id}>
          {text}
        </output>
      </div>
      <div
        className="astro-slider-track"
        data-value={value !== null}
        style={
          {
            "--fill-start": "0%",
            "--fill-width": `${(index / last) * 100}%`,
          } as CSSProperties
        }
      >
        <span aria-hidden className="astro-rail">
          <span />
          {MARKS.map((mark) => (
            <i key={mark} style={{ insetInlineStart: `${mark}%` }} />
          ))}
        </span>
        <input
          id={id}
          type="range"
          min={0}
          max={last}
          step={1}
          value={index}
          aria-valuetext={text}
          disabled={disabled}
          onPointerDown={(event) => {
            if (!range.down(event)) gesture.current = true;
          }}
          onPointerUp={() => {
            if (!range.ignoring) void finish();
          }}
          onPointerCancel={clear}
          onBlur={() => {
            range.blur();
            if (gesture.current) clear();
          }}
          onKeyDown={(event) => {
            if (
              range.escape(event, () => {
                if (!gesture.current) return false;
                clear();
                return true;
              }) ||
              !rangeKeys.has(event.key)
            )
              return;
            if (
              range.down(event) ||
              (event.repeat && heldKey.current !== event.key)
            ) {
              event.preventDefault();
              return;
            }
            heldKey.current = event.key;
            gesture.current = true;
          }}
          onKeyUp={(event) => {
            if (!range.up(event) && event.key === heldKey.current)
              void finish();
          }}
          onChange={(event) => {
            if (range.ignoring) return;
            const next = event.currentTarget.valueAsNumber;
            draftValue.current = next;
            setDraft(next);
            // Mudança sem ponteiro nem tecla, como a de um leitor de tela.
            if (!gesture.current) {
              gesture.current = true;
              void finish();
            }
          }}
        />
      </div>
      <div className="astro-scale" aria-hidden>
        <span>{values.length ? format.format(values[0]!) : "—"}</span>
        <span>{values.length ? format.format(values.at(-1)!) : "—"}</span>
      </div>
    </div>
  );
}
