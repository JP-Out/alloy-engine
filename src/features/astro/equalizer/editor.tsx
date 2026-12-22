import { useEffect, useRef, useState, type CSSProperties } from "react";
import type { EqBand, EqBands, EqResponsePoint } from "../../../lib/contracts";
import { useText } from "../../../lib/i18n";
import { rangeKeys, useRangeGesture } from "../../../lib/range-gesture";
import { Help } from "../controls";
import { calculateEqResponse } from "../equalizer-ipc";
import { undoKey } from "./undo-key";
import {
  bandValue,
  clamp,
  curveLimit,
  frequencyPosition,
  draggedBand,
  plotY,
  MAX_FREQUENCY,
  MAX_GAIN,
  MIN_FREQUENCY,
  MIN_GAIN,
  Q12,
} from "./model";

type EditorProps = {
  bands: EqBands;
  band: number;
  select: (band: number) => void;
  update: (
    band: number,
    values: Partial<Pick<EqBand, "gainDb" | "frequencyHz" | "bandwidthRaw">>,
  ) => void;
  finish: () => void;
  /** Descarta o ajuste em andamento; retorna se havia algo a descartar. */
  cancel: () => boolean;
};

function gain(value: number) {
  return value > 0 ? `+${value}` : String(value).replace("-", "−");
}

/**
 * Ganho digitado no modo Básico (REF-028): o valor de cada banda vira campo de
 * texto no mesmo quadro, com a regra do campo Ganho do modo Avançado (inteiro
 * de −7 a +7 dB). Aceita o sinal tipográfico (−) e o sufixo "dB"; Enter ou a
 * saída do campo confirmam como uma edição (entra no Desfazer), e Esc devolve
 * o valor atual.
 */
function GainField({
  label,
  band,
  select,
  save,
}: {
  label: string;
  band: EqBand;
  select: () => void;
  save: (gainDb: number) => void;
}) {
  const t = useText();
  const [input, setInput] = useState<string | null>(null);
  const value =
    input === null
      ? null
      : bandValue(
          "gainDb",
          input.replace(/\s*db\s*$/i, "").replace("−", "-"),
          band,
        );
  const invalid = input !== null && value === null;
  const shown = input ?? gain(band.gainDb);
  function commit() {
    if (value === null) return;
    if (value !== band.gainDb) save(value);
    setInput(null);
  }
  return (
    <label className="eq-fader-value" data-eq-undo="">
      <input
        type="text"
        inputMode="numeric"
        aria-label={`${label}, ${t("Ganho")} (dB)`}
        aria-invalid={invalid}
        value={shown}
        // A largura acompanha o texto, para "valor dB" ficar centralizado no
        // quadro como no <output> anterior.
        style={{ inlineSize: `${Math.max(1, shown.length) + 0.25}ch` }}
        onFocus={(event) => {
          select();
          event.currentTarget.select();
        }}
        onChange={(event) => setInput(event.currentTarget.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.nativeEvent.isComposing) commit();
          if (event.key === "Escape") setInput(null);
          // REF-029: com texto pendente, Ctrl+Z o descarta; sem, segue para o
          // Desfazer do editor (veja `undoShortcut`).
          if (undoKey(event) && input !== null) {
            event.preventDefault();
            setInput(null);
          }
        }}
      />
      <span aria-hidden="true" className="eq-wide-label">
        dB
      </span>
    </label>
  );
}

export function BasicEditor({
  bands,
  select,
  update,
  finish,
  cancel,
}: EditorProps) {
  const t = useText();
  // Um gesto para o grupo: só um fader tem foco ou arraste por vez.
  const gesture = useRangeGesture();
  return (
    <div className="eq-faders">
      <div className="eq-fader-labels" aria-hidden="true">
        <span className="eq-fader-hz">Hz</span>
        <span>dB</span>
        <div>
          {[7, 4, 0, -4, -7].map((value) => (
            <span key={value} style={{ top: `${((7 - value) / 14) * 100}%` }}>
              {gain(value)}
            </span>
          ))}
        </div>
      </div>
      {bands.map((band, i) => {
        const label = `${t("Banda")} ${band.index}`;
        return (
          <div className="eq-fader" key={band.index}>
            <span className="eq-caption">
              <span className="eq-wide-label">{t("Banda")} </span>
              {band.index}
            </span>
            <span>
              {band.frequencyHz.toLocaleString(document.documentElement.lang)}
              <span className="eq-wide-label"> Hz</span>
            </span>
            <GainField
              label={label}
              band={band}
              select={() => select(i)}
              save={(gainDb) => {
                update(i, { gainDb });
                finish();
              }}
            />
            <div className="eq-fader-track">
              <span aria-hidden="true" className="eq-fader-ticks" />
              <span
                aria-hidden="true"
                className="eq-fader-fill"
                style={{
                  top: `${50 - (Math.max(0, band.gainDb) * 100) / 14}%`,
                  height: `${(Math.abs(band.gainDb) * 100) / 14}%`,
                }}
              />
              <input
                type="range"
                aria-label={`${label}, ${t("Ganho")}`}
                aria-valuetext={`${gain(band.gainDb)} dB`}
                min={MIN_GAIN}
                max={MAX_GAIN}
                value={band.gainDb}
                onFocus={() => select(i)}
                onChange={(event) => {
                  if (gesture.ignoring) return;
                  update(i, { gainDb: event.currentTarget.valueAsNumber });
                }}
                onPointerDown={(event) => gesture.down(event)}
                onPointerUp={() => {
                  if (!gesture.ignoring) finish();
                }}
                onPointerCancel={cancel}
                onKeyUp={(event) => {
                  if (!gesture.up(event) && rangeKeys.has(event.key)) finish();
                }}
                onBlur={() => {
                  gesture.blur();
                  finish();
                }}
                onKeyDown={(event) => {
                  if (gesture.escape(event, cancel)) return;
                  if (gesture.down(event) && rangeKeys.has(event.key))
                    event.preventDefault();
                }}
              />
            </div>
          </div>
        );
      })}
    </div>
  );
}

function useResponse(bands: EqBands) {
  const job = useRef<{
    bands: EqBands;
    timer?: ReturnType<typeof setTimeout>;
    running: boolean;
    active: boolean;
  }>({ bands, running: false, active: false });
  const [points, setPoints] = useState<EqResponsePoint[]>([]);
  const [error, setError] = useState(false);

  useEffect(() => {
    const current = job.current;
    current.active = true;
    return () => {
      current.active = false;
      clearTimeout(current.timer);
      current.timer = undefined;
    };
  }, []);

  useEffect(() => {
    const current = job.current;
    current.bands = bands;
    function schedule() {
      if (!current.active || current.running || current.timer !== undefined)
        return;
      current.timer = setTimeout(async () => {
        current.timer = undefined;
        current.running = true;
        const requested = current.bands;
        try {
          const result = await calculateEqResponse({
            bands: requested,
            sampleCount: 192,
          });
          if (current.active && current.bands === requested) {
            setPoints(result);
            setError(false);
          }
        } catch {
          if (current.active && current.bands === requested) {
            setPoints([]);
            setError(true);
          }
        } finally {
          current.running = false;
          if (current.bands !== requested) schedule();
        }
      }, 32);
    }
    schedule();
  }, [bands]);

  return { points, error };
}

const axisHz = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];

type Drag = {
  pointer: number;
  band: EqBand;
  scaleAtPress: number;
  origin: { x: number; y: number };
};

function plotCoordinates(
  plot: HTMLElement,
  event: { clientX: number; clientY: number },
) {
  const bounds = plot.getBoundingClientRect();
  return {
    x: (event.clientX - bounds.left) / bounds.width,
    y: (event.clientY - bounds.top) / bounds.height,
  };
}

function Curve({ bands, band, select, update, finish, cancel }: EditorProps) {
  const t = useText();
  const plot = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  // Setas mantidas no Esc ficam descartadas até a soltura (REF-004).
  const keys = useRangeGesture();
  const { points, error } = useResponse(bands);
  const limit = curveLimit(points);
  const positions = points
    .map(
      ({ frequencyHz, calculatedGainDb }) =>
        `${1000 * frequencyPosition(frequencyHz)},${10 * plotY(calculatedGainDb, limit)}`,
    )
    .join(" ");
  const ticks = [limit, limit / 2, 0, -limit / 2, -limit];
  return (
    <div className="eq-curve">
      <div className="eq-curve-title">
        <span className="eq-curve-caption">
          {t("Resposta calculada\u00a0· Canal\u00a0Game")}
          <Help
            label="Como ler o gráfico do equalizador"
            text="Cada ponto mostra a frequência e o ganho de uma banda. A linha mostra a resposta calculada dos cinco filtros em conjunto. Por isso, um ponto pode ficar fora da linha. O gráfico usa um modelo visual, sem medição do DSP."
          />
        </span>
        <span>dB</span>
      </div>
      <div className="eq-chart">
        {error && (
          <p role="status" className="eq-curve-error">
            {t("Não foi possível calcular a curva.")}
          </p>
        )}
        <div
          className="eq-plot"
          ref={plot}
          onPointerMove={(event) => {
            if (drag.current?.pointer !== event.pointerId) return;
            const { x, y } = plotCoordinates(event.currentTarget, event);
            const { band, scaleAtPress, origin } = drag.current;
            update(
              band.index - 1,
              draggedBand(band, scaleAtPress, {
                x: x - origin.x,
                y: y - origin.y,
              }),
            );
          }}
          onPointerUp={(event) => {
            if (drag.current?.pointer !== event.pointerId) return;
            drag.current = null;
            finish();
          }}
          onLostPointerCapture={(event) => {
            if (drag.current?.pointer !== event.pointerId) return;
            drag.current = null;
            cancel();
          }}
        >
          {ticks.map((db) => (
            <div
              key={db}
              aria-hidden="true"
              className="eq-grid-horizontal"
              data-zero={db === 0}
              style={{ top: `${plotY(db, limit)}%` }}
            >
              <span>{gain(db)}</span>
            </div>
          ))}
          {axisHz.map((hz) => (
            <div
              key={hz}
              aria-hidden="true"
              className="eq-grid-vertical"
              style={{ left: `${100 * frequencyPosition(hz)}%` }}
            >
              <span>{hz >= 1000 ? `${hz / 1000}k` : hz}</span>
            </div>
          ))}
          <span className="eq-axis-unit" aria-hidden="true">
            Hz
          </span>
          <svg
            aria-hidden="true"
            viewBox="0 0 1000 1000"
            preserveAspectRatio="none"
          >
            {positions && (
              <>
                <polygon points={`0,500 ${positions} 1000,500`} />
                <polyline
                  points={positions}
                  vectorEffect="non-scaling-stroke"
                />
              </>
            )}
          </svg>
          {bands.map((item, index) => (
            <button
              type="button"
              className="eq-point"
              key={item.index}
              aria-pressed={band === index}
              aria-label={`${t("Banda")} ${item.index}, ${item.frequencyHz} Hz, ${gain(item.gainDb)} dB`}
              style={{
                left: `${100 * frequencyPosition(item.frequencyHz)}%`,
                top: `${plotY(item.gainDb, limit)}%`,
              }}
              onClick={() => select(index)}
              onPointerDown={(event) => {
                if (event.button !== 0 || !event.isPrimary || !plot.current)
                  return;
                select(index);
                drag.current = {
                  pointer: event.pointerId,
                  band: item,
                  scaleAtPress: limit,
                  origin: plotCoordinates(plot.current, event),
                };
                plot.current.setPointerCapture(event.pointerId);
              }}
              onKeyDown={(event) => {
                const direction =
                  event.key === "ArrowUp" || event.key === "ArrowRight"
                    ? 1
                    : -1;
                if (event.key === "Escape") {
                  const dragging = drag.current;
                  if (
                    keys.escape(event, () => cancel() || dragging !== null) &&
                    dragging
                  )
                    plot.current?.releasePointerCapture(dragging.pointer);
                  return;
                }
                if (
                  !["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(
                    event.key,
                  )
                )
                  return;
                event.preventDefault();
                if (keys.down(event)) return;
                select(index);
                update(
                  index,
                  event.key === "ArrowUp" || event.key === "ArrowDown"
                    ? {
                        gainDb: clamp(
                          item.gainDb + direction,
                          MIN_GAIN,
                          MAX_GAIN,
                        ),
                      }
                    : {
                        frequencyHz: clamp(
                          item.frequencyHz +
                            direction * (event.shiftKey ? 50 : 1),
                          MIN_FREQUENCY,
                          MAX_FREQUENCY,
                        ),
                      },
                );
              }}
              onKeyUp={(event) => {
                if (keys.up(event)) return;
                if (event.key.startsWith("Arrow")) finish();
              }}
              onBlur={() => {
                keys.blur();
                if (!drag.current) finish();
              }}
            >
              {item.index}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

const fields = [
  ["frequencyHz", "Frequência", "Hz"],
  ["gainDb", "Ganho", "dB"],
  ["bandwidthRaw", "Largura de banda", ""],
] as const;

type Field = (typeof fields)[number];

function NumericField({
  field: [name, label, unit],
  band,
  update,
  finish,
}: {
  field: Field;
  band: EqBand;
  update: EditorProps["update"];
  finish: () => void;
}) {
  const t = useText();
  const current =
    name === "bandwidthRaw"
      ? (band.bandwidthRaw / Q12).toLocaleString(
          document.documentElement.lang,
          { minimumFractionDigits: 2, maximumFractionDigits: 2 },
        )
      : String(band[name]);
  const [input, setInput] = useState<string | null>(null);
  const invalid = input !== null && bandValue(name, input, band) === null;
  function save() {
    if (input === null || invalid) return;
    const value = bandValue(name, input, band);
    if (value === null) return;
    update(band.index - 1, { [name]: value });
    finish();
    setInput(null);
  }
  return (
    <label className="eq-field">
      <span>{t(label)}</span>
      <span className="eq-field-box" data-eq-undo="">
        <input
          type="text"
          inputMode={name === "bandwidthRaw" ? "decimal" : "numeric"}
          aria-invalid={invalid}
          value={input ?? current}
          onChange={(event) => setInput(event.currentTarget.value)}
          onBlur={save}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing) save();
            if (event.key === "Escape") setInput(null);
            if (undoKey(event) && input !== null) {
              event.preventDefault();
              setInput(null);
            }
          }}
        />
        {unit && <span aria-hidden="true">{unit}</span>}
      </span>
      {invalid && (
        <span className="text-error">
          {t("Valor fora da faixa ou do incremento.")}
        </span>
      )}
    </label>
  );
}

export function AdvancedEditor(props: EditorProps) {
  const t = useText();
  const band = props.bands[props.band] ?? props.bands[0];
  return (
    <>
      <Curve {...props} />
      <div
        className="eq-fields"
        style={
          { "--eq-fields": band.kind === "peaking" ? 4 : 3 } as CSSProperties
        }
      >
        <div>
          <strong>
            {t("Banda")} {band.index}
          </strong>
          <span>
            {
              {
                low_shelf: "Low Shelf",
                peaking: "Peaking",
                high_shelf: "High Shelf",
              }[band.kind]
            }
          </span>
        </div>
        {fields
          .filter(
            ([name]) => name !== "bandwidthRaw" || band.kind === "peaking",
          )
          .map((field) => (
            <NumericField
              key={`${band.index}:${field[0]}`}
              field={field}
              band={band}
              update={props.update}
              finish={props.finish}
            />
          ))}
      </div>
    </>
  );
}
