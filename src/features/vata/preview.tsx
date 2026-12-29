import {
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import type {
  KeyGeometry,
  KeyRect,
  KeyboardGeometry,
  PreviewRate,
} from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { useWindowShown } from "../../lib/window-shown";
import { emissionTones, hsvToRgb, parseHex, type Rgb } from "./color";
import {
  NO_LIGHT,
  hasColor,
  keyAt,
  keyColor,
  keysInArea,
  neighborKey,
  toggleKey,
  type Area,
} from "./keys";
import {
  isEmitting,
  previewFps,
  sameEmission,
  spectrumColor,
  spectrumCycleColor,
  transitionMs,
  type Emission,
} from "./model";
import {
  MOTIONS,
  PRESS_STEPS,
  cellsOf,
  pressLevel,
  type Motion,
  type Pulse,
} from "./motion";
import { onKeyPress, usePressedKeys } from "./pressed-keys";
import { SURMOUNT_STEP_MS, paletteColor, typingHeat } from "./surmount";

const RADIUS = 6;

type Point = readonly [number, number];

/** Contorno de uma tecla: retângulo, ou o L formado por retângulos empilhados de mesma borda direita. */
export function keyPath(rects: readonly KeyRect[], radius = RADIUS) {
  const first = rects[0];
  const last = rects[rects.length - 1];
  if (!first || !last) return "";
  const points: Point[] =
    rects.length === 1
      ? [
          [first.x, first.y],
          [first.x + first.w, first.y],
          [first.x + first.w, first.y + first.h],
          [first.x, first.y + first.h],
        ]
      : [
          [first.x, first.y],
          [first.x + first.w, first.y],
          [last.x + last.w, last.y + last.h],
          [last.x, last.y + last.h],
          [last.x, first.y + first.h],
          [first.x, first.y + first.h],
        ];
  return roundedPolygon(points, radius);
}

/** Contorno `gap` px para fora da tecla. */
function outsidePath(rects: readonly KeyRect[], gap: number) {
  return keyPath(
    rects.map(({ x, y, w, h }) => ({
      x: x - gap,
      y: y - gap,
      w: w + 2 * gap,
      h: h + 2 * gap,
    })),
    RADIUS + gap,
  );
}

function roundedPolygon(points: readonly Point[], radius: number) {
  const count = points.length;
  const toward = (from: Point, to: Point): Point => {
    const dx = to[0] - from[0];
    const dy = to[1] - from[1];
    const step = Math.min(radius, Math.hypot(dx, dy) / 2);
    const length = Math.hypot(dx, dy);
    return [from[0] + (dx / length) * step, from[1] + (dy / length) * step];
  };
  let path = "";
  points.forEach((current, index) => {
    const previous = points[(index + count - 1) % count] ?? current;
    const next = points[(index + 1) % count] ?? current;
    const start = toward(current, previous);
    const end = toward(current, next);
    path += `${index === 0 ? "M" : "L"}${start[0]} ${start[1]}Q${current[0]} ${current[1]} ${end[0]} ${end[1]}`;
  });
  return `${path}Z`;
}

/** Uma tecla de 1u, em pixels de referência. */
const UNIT = 32;
/** Legendas que não cabem numa tecla de 1u no tamanho comum. */
const COMPACT = new Set(["Pause", "Home", "AltGr", "Enter"]);

function legendSize(key: KeyGeometry, width: number) {
  if (key.legendSecondary) return key.legend.length > 2 ? 11 : 12;
  if (key.legend.length <= 1) return 13;
  if (key.legend.length <= 3) return 12;
  return width <= UNIT && COMPACT.has(key.legend) ? 10 : 11;
}

function tones(color: Rgb) {
  const dark = emissionTones(color, "dark");
  const light = emissionTones(color, "light");
  return {
    "--legend-dark": dark.legend,
    "--glow-dark": dark.glow,
    "--legend-light": light.legend,
    "--glow-light": light.glow,
  };
}

/**
 * Valores que o movimento troca antes do primeiro quadro. Diferentes de toda
 * cor, fazem o React escrever a cor seguinte, qualquer que ela seja.
 */
const PAINTED = {
  "--legend-dark": "unset",
  "--glow-dark": "unset",
  "--legend-light": "unset",
  "--glow-light": "unset",
};

function setTones(element: SVGGElement, values: ReturnType<typeof tones>) {
  for (const [name, value] of Object.entries(values))
    element.style.setProperty(name, value);
}

function Key({
  geometry,
  lit,
  color,
  option,
}: {
  geometry: KeyGeometry;
  lit: boolean;
  /**
   * Cor própria; `null` herda a do grupo (Spectrum em movimento) e `painted`
   * é a que o movimento pinta por fora do React.
   */
  color: Rgb | "painted" | null;
  /** A tecla pode ser escolhida para receber cor. */
  option?: { id: string; chosen: boolean };
}) {
  const t = useText();
  const rects = geometry.rects;
  // A legenda fica no último retângulo: a base do Enter em L, como no protótipo.
  const label = rects[rects.length - 1] ?? { x: 0, y: 0, w: 0, h: 0 };
  const centerX = label.x + label.w / 2;
  const centerY = label.y + label.h / 2;
  const path = keyPath(rects);
  const size = legendSize(geometry, label.w);
  return (
    <g
      className="vata-key"
      data-lit={lit}
      {...(option && {
        id: option.id,
        role: "checkbox",
        "aria-checked": option.chosen,
        "aria-label":
          [geometry.legend, geometry.legendSecondary]
            .filter(Boolean)
            .join(" ") || t("Espaço"),
      })}
      style={
        color
          ? ((color === "painted" ? PAINTED : tones(color)) as CSSProperties)
          : undefined
      }
    >
      <path className="vata-key-halo" d={path} />
      <path className="vata-key-cap" d={path} />
      {geometry.legend &&
        (geometry.legendSecondary ? (
          <text className="vata-legend" fontSize={size} textAnchor="middle">
            <tspan x={centerX} y={centerY - 1}>
              {geometry.legend}
            </tspan>
            <tspan
              x={centerX}
              y={centerY + size - 1}
              className="vata-legend-secondary"
            >
              {geometry.legendSecondary}
            </tspan>
          </text>
        ) : (
          <text
            className="vata-legend"
            fontSize={size}
            textAnchor="middle"
            x={centerX}
            y={centerY}
            dominantBaseline="central"
          >
            {geometry.legend}
          </text>
        ))}
    </g>
  );
}

/** Teclas pressionadas, por cima do efeito. Só existe com o destaque ligado. */
function PressedKeys({ geometry }: { geometry: KeyboardGeometry }) {
  const pressed = usePressedKeys(geometry);
  return geometry.keys.map((key) => {
    const phase = pressed.get(key.id);
    return (
      phase && (
        <path
          key={key.id}
          className="vata-key-pressed"
          data-key={key.id}
          data-phase={phase}
          d={keyPath(key.rects)}
        />
      )
    );
  });
}

const statusLabel = {
  off: "Apagada",
  unknown: "Sem leitura",
  unavailable: "Sem prévia",
  uniform: "Ligada",
  spectrum: "Ligada",
  motion: "Ligada",
  palette: "Ligada",
  keys: "Ligada",
} as const satisfies Record<Emission["kind"], Text>;

/**
 * Emissão desenhada e a duração da transição até ela. Durante uma leitura, a
 * última emissão continua: a releitura a cada foco da janela não é uma mudança
 * da iluminação e não pode fazer a prévia piscar.
 */
function useShownEmission(emission: Emission, reading: boolean) {
  const [shown, setShown] = useState({ emission, duration: 0 });
  if (reading || sameEmission(shown.emission, emission)) return shown;
  const next = {
    emission,
    duration: transitionMs(shown.emission, emission),
  };
  setShown(next);
  return next;
}

/** Um ciclo desenhado por fora do React, passo a passo. */
interface Cycle {
  /** `null`: quadro parado, no passo `still`. */
  stepMs: number | null;
  still: number;
  reverse: boolean;
  /** Prepara o grupo das teclas e devolve quem desenha um passo nele. */
  open: (group: SVGGElement) => (step: number) => void;
  /** Tira do grupo o que o ciclo escreveu e o React não conhece. */
  close?: (group: SVGGElement) => void;
  /** Nos efeitos que respondem às teclas: tecla apertada no passo atual. */
  press?: (id: string, step: number) => void;
  /** Nada muda até a próxima tecla: o ciclo para e `press` o acorda. */
  idle?: (step: number) => boolean;
}

/** O Spectrum em movimento: uma cor só, no grupo das teclas. */
function spectrumCycle(stepMs: number, reverse: boolean): Cycle {
  return {
    stepMs,
    still: 0,
    reverse,
    open: (group) => (step) =>
      setTones(group, tones(spectrumCycleColor(Math.floor(step)))),
  };
}

/** Surmount: uma cor só, que a digitação reforça. */
function paletteCycle(position: number, stepMs: number | null): Cycle {
  const heat = typingHeat(position);
  return {
    stepMs,
    still: 0,
    reverse: false,
    open: (group) => {
      let drawn: string | undefined;
      return (step) => {
        const values = tones(paletteColor(position, heat.at(step)));
        const next = Object.values(values).join();
        if (next === drawn) return;
        drawn = next;
        setTones(group, values);
      };
    },
    press: stepMs === null ? undefined : (_, step) => heat.press(step),
    idle: (step) => heat.at(step) === 0,
  };
}

/** Matizes desenhados; mais do que isso não se distingue. */
const HUES = 96;
const hueTones = new Map<number, ReturnType<typeof tones>>();
function tonesOfHue(index: number) {
  const known = hueTones.get(index);
  if (known) return known;
  const made = tones(hsvToRgb({ h: (index * 360) / HUES, s: 1, v: 1 }));
  hueTones.set(index, made);
  return made;
}

/** Graus de claridade desenhados. Uma tecla só é tocada quando muda de grau. */
const LEVELS = 16;
/** Tecla que mostra os efeitos que respondem às teclas, e de quanto em quanto. */
const EXAMPLE_KEY = "key.letra_h";
const EXAMPLE_MS = 2000;

/** Movimento tecla a tecla. */
function motionCycle(
  motion: Motion,
  geometry: KeyboardGeometry,
  stepMs: number | null,
  reverse: boolean,
): Cycle {
  const cells = cellsOf(geometry);
  const cellOf = (id: string) =>
    cells[geometry.keys.findIndex((key) => key.id === id)];
  const example = cellOf(EXAMPLE_KEY);
  /** Teclas apertadas há pouco, só enquanto ainda aparecem no desenho. */
  const pulses: Pulse[] = [];
  const keysOf = (group: SVGGElement) =>
    [...group.children].filter((child): child is SVGGElement =>
      child.classList.contains("vata-key"),
    );
  /** Teclas acesas neste passo; sem digitação, a de exemplo entra sozinha. */
  const lately = (step: number): readonly Pulse[] => {
    if (stepMs === null) return example ? [{ ...example, step: 0 }] : [];
    while (pulses[0] && step - pulses[0].step > PRESS_STEPS) pulses.shift();
    const last = pulses.at(-1);
    if (example && (!last || step - last.step >= EXAMPLE_MS / stepMs))
      pulses.push({ ...example, step });
    return pulses;
  };
  return {
    stepMs,
    still: motion.still,
    reverse,
    open: (group) => {
      const keys = keysOf(group);
      const drawn: number[] = [];
      return (step) => {
        const now = motion.kind === "press" ? lately(step) : [];
        keys.forEach((key, index) => {
          const cell = cells[index];
          if (!cell) return;
          if (motion.kind === "hue") {
            const turns = motion.at(cell, step, index) / 360;
            const hue = Math.floor((turns - Math.floor(turns)) * HUES);
            if (drawn[index] === hue) return;
            drawn[index] = hue;
            setTones(key, tonesOfHue(hue));
            return;
          }
          const level = Math.round(
            LEVELS *
              (motion.kind === "press"
                ? pressLevel(motion.delay, cell, step, now)
                : motion.at(cell, step, index)),
          );
          if (drawn[index] === level) return;
          drawn[index] = level;
          key.style.setProperty("--vata-level", String(level / LEVELS));
        });
      };
    },
    close: (group) =>
      keysOf(group).forEach((key) => key.style.removeProperty("--vata-level")),
    press:
      motion.kind === "press" && stepMs !== null
        ? (id, step) => {
            const cell = cellOf(id);
            if (cell) pulses.push({ ...cell, step });
          }
        : undefined,
  };
}

/**
 * Movimento da prévia: pinta cada passo no grupo das teclas, sem passar pelo
 * React. Espera a transição em curso, para e retoma do mesmo ponto e não
 * agenda nada fora da tela nem com `running` falso. Devolve o passo atual e
 * quem acorda um ciclo sem nada a mudar.
 */
function useCycle(
  keys: RefObject<SVGGElement | null>,
  cycle: Cycle | null,
  {
    hold,
    running,
    rate,
  }: { hold: number; running: boolean; rate: PreviewRate },
) {
  const step = useRef(0);
  const wake = useRef<(() => void) | null>(null);
  useLayoutEffect(() => {
    const group = keys.current;
    if (!group || !cycle) return;
    const { stepMs, still, reverse, open, close, idle } = cycle;
    const paint = open(group);
    if (stepMs === null || !running) {
      paint(stepMs === null ? still : step.current);
      return () => close?.(group);
    }
    paint(step.current);
    // O teclado também só muda a cada passo.
    const interval = Math.max(stepMs, 1000 / previewFps[rate]);
    let timer: number | undefined;
    let frame: number | undefined;
    let last: number | null = null;
    let onScreen = true;
    let asleep = false;
    const draw = () => {
      const now = performance.now();
      group.dataset.moving = "true";
      // Depois de uma suspensão, continua de onde parou, sem saltar.
      const elapsed = last === null ? 0 : Math.min(now - last, 2 * interval);
      last = now;
      step.current += (reverse ? -elapsed : elapsed) / stepMs;
      paint(step.current);
      if (idle?.(step.current)) {
        delete group.dataset.moving;
        last = null;
        asleep = true;
        return;
      }
      next(interval);
    };
    const next = (delay: number) => {
      asleep = false;
      timer = window.setTimeout(() => {
        frame = requestAnimationFrame(draw);
      }, delay);
    };
    const stop = () => {
      window.clearTimeout(timer);
      if (frame !== undefined) cancelAnimationFrame(frame);
      last = null;
    };
    const observer = new IntersectionObserver((entries) => {
      const visible = entries.at(-1)?.isIntersecting ?? true;
      if (visible === onScreen) return;
      onScreen = visible;
      stop();
      if (visible) next(0);
    });
    // O WebKitGTK dá um `<g>` sempre como fora da tela; o `<svg>`, não.
    if (group.ownerSVGElement) observer.observe(group.ownerSVGElement);
    next(hold);
    wake.current = () => {
      if (asleep && onScreen) next(0);
    };
    return () => {
      wake.current = null;
      observer.disconnect();
      stop();
      delete group.dataset.moving;
      close?.(group);
    };
  }, [keys, cycle, hold, running, rate]);
  return { step, wake };
}

/** Escolha de teclas na prévia (REF-082). */
export interface KeySelection {
  ids: ReadonlySet<string>;
  /** Ausente: a escolha está parada (gravando ou apagado). */
  onChange?: (ids: ReadonlySet<string>) => void;
  /** A prévia, para receber o foco. */
  target: RefObject<SVGSVGElement | null>;
}

/** Deslocamento, em px da tela, que separa o arraste do clique. */
const DRAG_PX = 4;

interface Drag {
  from: Point;
  screen: Point;
  /** Com Ctrl, o que já estava escolhido continua. */
  kept: ReadonlySet<string>;
  additive: boolean;
}

/**
 * Clique, Ctrl + clique e arraste na prévia, e o mesmo pelo teclado: setas
 * andam, espaço ou Enter soma ou tira. Esc limpa, na tela inteira.
 */
function useKeySelection(
  geometry: KeyboardGeometry,
  selection: KeySelection | null,
) {
  const drag = useRef<Drag | null>(null);
  const [area, setArea] = useState<Area | null>(null);
  const [cursor, setCursor] = useState<string | null>(null);
  const change = selection?.onChange;
  if (!selection) return null;
  const pointOf = (event: ReactPointerEvent<SVGSVGElement>): Point => {
    const box = event.currentTarget.getBoundingClientRect();
    const scale =
      box.width > 0 ? (geometry.width + 2 * geometry.paddingX) / box.width : 1;
    return [
      (event.clientX - box.left) * scale - geometry.paddingX,
      (event.clientY - box.top) * scale - geometry.paddingY,
    ];
  };
  const end = () => {
    drag.current = null;
    setArea(null);
  };
  return {
    area,
    cursor:
      cursor !== null && geometry.keys.some((key) => key.id === cursor)
        ? cursor
        : null,
    handlers: {
      onPointerDown: (event: ReactPointerEvent<SVGSVGElement>) => {
        if (event.button !== 0 || !change) return;
        const additive = event.ctrlKey || event.metaKey;
        // Já no aperto: solto fora da prévia, o botão ainda encerra o gesto.
        if (event.pointerType !== "touch")
          event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = {
          from: pointOf(event),
          screen: [event.clientX, event.clientY],
          kept: additive ? selection.ids : new Set(),
          additive,
        };
      },
      onPointerMove: (event: ReactPointerEvent<SVGSVGElement>) => {
        const current = drag.current;
        // No toque, arrastar rola o teclado.
        if (!current || !change || event.pointerType === "touch") return;
        // A soltura se perdeu: sem o botão apertado, não há arraste.
        if ((event.buttons & 1) === 0) {
          end();
          return;
        }
        const [x, y] = current.screen;
        if (!area && Math.hypot(event.clientX - x, event.clientY - y) < DRAG_PX)
          return;
        const to = pointOf(event);
        const next = {
          x: Math.min(current.from[0], to[0]),
          y: Math.min(current.from[1], to[1]),
          w: Math.abs(to[0] - current.from[0]),
          h: Math.abs(to[1] - current.from[1]),
        };
        setArea(next);
        change(new Set([...current.kept, ...keysInArea(geometry, next)]));
      },
      onPointerUp: () => {
        const current = drag.current;
        const dragged = area !== null;
        end();
        if (!current || !change || dragged) return;
        const id = keyAt(geometry, ...current.from);
        if (id) setCursor(id);
        if (current.additive) {
          if (id) change(toggleKey(selection.ids, id));
        } else change(new Set(id ? [id] : []));
      },
      onPointerCancel: end,
      onKeyDown: (event: ReactKeyboardEvent<SVGSVGElement>) => {
        if (!change || event.ctrlKey || event.altKey || event.metaKey) return;
        if (event.key === " " || event.key === "Enter") {
          event.preventDefault();
          if (cursor && !event.repeat) change(toggleKey(selection.ids, cursor));
          return;
        }
        const next = neighborKey(geometry, cursor, event.key);
        if (next === null) return;
        event.preventDefault();
        setCursor(next);
      },
    },
  };
}

export function KeyboardPreview({
  geometry,
  emission: requested,
  layoutName,
  reading = false,
  fullSize = false,
  animate = true,
  active = true,
  rate = "balanced",
  highlight = false,
  selection = null,
}: {
  geometry: KeyboardGeometry;
  emission: Emission;
  layoutName: string;
  /** Leitura do teclado em curso: a prévia mantém a última emissão. */
  reading?: boolean;
  /** Não encolhe, mesmo antes de as teclas poderem ser escolhidas. */
  fullSize?: boolean;
  /** "Animações da prévia RGB", sem movimento reduzido. */
  animate?: boolean;
  /** A tela está visível; fora dela o movimento para. */
  active?: boolean;
  /** "Fluidez da prévia". */
  rate?: PreviewRate;
  /** Destacar as teclas pressionadas com a janela em foco (REF-043). */
  highlight?: boolean;
  /** Teclas escolhidas para receber cor; `null` fora da cor por tecla. */
  selection?: KeySelection | null;
}) {
  const t = useText();
  const { emission, duration } = useShownEmission(requested, reading);
  const width = geometry.width + 2 * geometry.paddingX;
  const height = geometry.height + 2 * geometry.paddingY;
  const lit = isEmitting(emission);
  const gain = lit ? emission.gain : 1;
  const keys = useRef<SVGGElement>(null);
  const cycle = useMemo((): Cycle | null => {
    if (emission.kind === "palette")
      return paletteCycle(emission.position, animate ? SURMOUNT_STEP_MS : null);
    if (emission.kind === "spectrum")
      return animate && emission.stepMs !== null
        ? spectrumCycle(emission.stepMs, emission.reverse)
        : null;
    const motion = emission.kind === "motion" && MOTIONS[emission.mode];
    return motion
      ? motionCycle(
          motion,
          geometry,
          animate ? emission.stepMs : null,
          emission.reverse,
        )
      : null;
  }, [emission, geometry, animate]);
  const shown = useWindowShown(
    active && cycle !== null && cycle.stepMs !== null,
  );
  const { step, wake } = useCycle(keys, cycle, {
    hold: duration,
    running: active && shown,
    rate,
  });
  const press = active ? cycle?.press : undefined;
  useEffect(
    () =>
      press &&
      onKeyPress(geometry, (id, event) => {
        if (event.repeat) return;
        press(id, step.current);
        wake.current?.();
      }),
    [press, geometry, step, wake],
  );
  const spectrumStill = emission.kind === "spectrum" && !cycle;
  const colors = useMemo(
    () =>
      geometry.keys.map((key): Rgb | "painted" | null => {
        if (emission.kind === "uniform") return emission.color;
        if (emission.kind === "motion")
          return MOTIONS[emission.mode]?.kind === "hue"
            ? "painted"
            : emission.color;
        if (emission.kind === "keys") {
          const color = keyColor(emission.colors, key.id);
          return color === null || color === NO_LIGHT ? null : parseHex(color);
        }
        if (!spectrumStill) return null;
        const xs = key.rects.map((rect) => rect.x + rect.w / 2);
        const center = (Math.min(...xs) + Math.max(...xs)) / 2;
        return spectrumColor(center / geometry.width);
      }),
    [geometry, emission, spectrumStill],
  );
  const descriptionId = useId();
  const keyId = useId();
  const picking = useKeySelection(geometry, selection);
  return (
    <figure
      className="vata-preview"
      data-emission={emission.kind}
      data-picking={picking ? "" : undefined}
      data-full-size={picking || fullSize ? "" : undefined}
      style={
        {
          "--vata-transition": `${animate ? duration : 0}ms`,
          "--vata-gain": gain,
        } as CSSProperties
      }
    >
      <div className="vata-preview-scroll">
        <svg
          ref={selection?.target}
          role={picking ? "group" : "img"}
          aria-label={t(
            picking ? "Teclas do teclado" : "Prévia calculada do teclado",
          )}
          aria-describedby={descriptionId}
          tabIndex={picking ? 0 : undefined}
          aria-disabled={picking ? !selection?.onChange : undefined}
          aria-activedescendant={
            picking?.cursor ? `${keyId}-${picking.cursor}` : undefined
          }
          {...picking?.handlers}
          viewBox={`0 0 ${width} ${height}`}
          width={width}
          height={height}
        >
          <desc id={descriptionId}>
            {layoutName}, {t(statusLabel[emission.kind])}
          </desc>
          <rect
            className="vata-frame"
            x={0.5}
            y={0.5}
            width={width - 1}
            height={height - 1}
            rx={12}
          />
          <g
            ref={keys}
            transform={`translate(${geometry.paddingX} ${geometry.paddingY})`}
          >
            {geometry.keys.map((key, index) => (
              <Key
                key={key.id}
                geometry={key}
                lit={
                  lit && (emission.kind !== "keys" || colors[index] !== null)
                }
                color={colors[index] ?? null}
                option={
                  picking && hasColor(key.id)
                    ? {
                        id: `${keyId}-${key.id}`,
                        chosen: selection?.ids.has(key.id) ?? false,
                      }
                    : undefined
                }
              />
            ))}
            {highlight && <PressedKeys key={geometry.id} geometry={geometry} />}
            {selection &&
              geometry.keys.map(
                (key) =>
                  selection.ids.has(key.id) && (
                    <path
                      key={key.id}
                      className="vata-key-chosen"
                      data-key={key.id}
                      d={outsidePath(key.rects, 1.25)}
                    />
                  ),
              )}
            {picking &&
              geometry.keys.map(
                (key) =>
                  key.id === picking.cursor && (
                    <path
                      key={key.id}
                      className="vata-key-cursor"
                      d={outsidePath(key.rects, 3)}
                    />
                  ),
              )}
            {picking?.area && (
              <rect
                className="vata-key-area"
                x={picking.area.x}
                y={picking.area.y}
                width={picking.area.w}
                height={picking.area.h}
                rx={4}
              />
            )}
          </g>
        </svg>
      </div>
      <figcaption className="vata-preview-caption">
        {layoutName}
        {emission.kind === "unavailable" && (
          <span className="ml-2">{t("Sem prévia")}</span>
        )}
      </figcaption>
    </figure>
  );
}
