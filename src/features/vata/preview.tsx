import { useId, useMemo, useState, type CSSProperties } from "react";
import type {
  KeyGeometry,
  KeyRect,
  KeyboardGeometry,
} from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { emissionTones, type Rgb } from "./color";
import {
  isEmitting,
  sameEmission,
  spectrumColor,
  transitionMs,
  type Emission,
} from "./model";
import { usePressedKeys } from "./pressed-keys";

const RADIUS = 6;

type Point = readonly [number, number];

/** Contorno de uma tecla: retângulo, ou o L formado por retângulos empilhados de mesma borda direita. */
export function keyPath(rects: readonly KeyRect[]) {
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
  return roundedPolygon(points, RADIUS);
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
  } as CSSProperties;
}

function Key({
  geometry,
  color,
}: {
  geometry: KeyGeometry;
  color: Rgb | null;
}) {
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
      data-lit={color ? "true" : "false"}
      style={color ? tones(color) : undefined}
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

export function KeyboardPreview({
  geometry,
  emission: requested,
  layoutName,
  reading = false,
  animate = true,
  highlight = false,
}: {
  geometry: KeyboardGeometry;
  emission: Emission;
  layoutName: string;
  /** Leitura do teclado em curso: a prévia mantém a última emissão. */
  reading?: boolean;
  /** Preferência "Animações da prévia RGB". */
  animate?: boolean;
  /** Destacar as teclas pressionadas com a janela em foco (REF-043). */
  highlight?: boolean;
}) {
  const t = useText();
  const { emission, duration } = useShownEmission(requested, reading);
  const width = geometry.width + 2 * geometry.paddingX;
  const height = geometry.height + 2 * geometry.paddingY;
  const colors = useMemo(
    () =>
      geometry.keys.map((key): Rgb | null => {
        if (emission.kind === "uniform") return emission.color;
        if (emission.kind !== "spectrum") return null;
        const xs = key.rects.map((rect) => rect.x + rect.w / 2);
        const center = (Math.min(...xs) + Math.max(...xs)) / 2;
        return spectrumColor(center / geometry.width);
      }),
    [geometry, emission],
  );
  const descriptionId = useId();
  return (
    <figure
      className="vata-preview"
      data-emission={emission.kind}
      style={
        {
          "--vata-transition": `${animate ? duration : 0}ms`,
          "--vata-gain": isEmitting(emission) ? emission.gain : 1,
        } as CSSProperties
      }
    >
      <svg
        role="img"
        aria-label={t("Prévia calculada do teclado")}
        aria-describedby={descriptionId}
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
        <g transform={`translate(${geometry.paddingX} ${geometry.paddingY})`}>
          {geometry.keys.map((key, index) => (
            <Key key={key.id} geometry={key} color={colors[index] ?? null} />
          ))}
          {highlight && <PressedKeys key={geometry.id} geometry={geometry} />}
        </g>
      </svg>
      <figcaption className="vata-preview-caption">
        {layoutName}
        {emission.kind === "unavailable" && (
          <span className="ml-2">{t("Sem prévia")}</span>
        )}
      </figcaption>
    </figure>
  );
}
