/** Cor das teclas: rascunho HSV, conversão para RGB de 8 bits por canal e HEX. */

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

/** h em graus [0, 360), s e v em [0, 1]. */
export interface Hsv {
  h: number;
  s: number;
  v: number;
}

const clampByte = (value: number) => Math.min(255, Math.max(0, value));

export function rgbToHsv({ r, g, b }: Rgb, previousHue = 0): Hsv {
  const red = r / 255;
  const green = g / 255;
  const blue = b / 255;
  const max = Math.max(red, green, blue);
  const delta = max - Math.min(red, green, blue);
  let h = previousHue;
  if (delta > 0) {
    if (max === red) h = 60 * (((green - blue) / delta + 6) % 6);
    else if (max === green) h = 60 * ((blue - red) / delta + 2);
    else h = 60 * ((red - green) / delta + 4);
  }
  return { h, s: max === 0 ? 0 : delta / max, v: max };
}

/** Arredonda cada canal ao inteiro mais próximo. */
export function hsvToRgb({ h, s, v }: Hsv): Rgb {
  const hue = ((h % 360) + 360) % 360;
  const chroma = v * s;
  const x = chroma * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = v - chroma;
  const [r, g, b] =
    hue < 60
      ? [chroma, x, 0]
      : hue < 120
        ? [x, chroma, 0]
        : hue < 180
          ? [0, chroma, x]
          : hue < 240
            ? [0, x, chroma]
            : hue < 300
              ? [x, 0, chroma]
              : [chroma, 0, x];
  return {
    r: clampByte(Math.round((r + m) * 255)),
    g: clampByte(Math.round((g + m) * 255)),
    b: clampByte(Math.round((b + m) * 255)),
  };
}

export function rgbToHex({ r, g, b }: Rgb) {
  return `#${[r, g, b]
    .map((channel) => clampByte(channel).toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase()}`;
}

/** Aceita `#RRGGBB` ou `RRGGBB`, sem diferenciar caixa. Qualquer outra forma é inválida. */
export function parseHex(text: string): Rgb | null {
  const digits = /^#?([0-9a-f]{6})$/i.exec(text.trim())?.[1];
  if (!digits) return null;
  const value = Number.parseInt(digits, 16);
  return { r: (value >> 16) & 255, g: (value >> 8) & 255, b: value & 255 };
}

export function sameColor(a: Rgb, b: Rgb) {
  return a.r === b.r && a.g === b.g && a.b === b.b;
}

export function rgbToHsl({ r, g, b }: Rgb) {
  const red = r / 255;
  const green = g / 255;
  const blue = b / 255;
  const max = Math.max(red, green, blue);
  const min = Math.min(red, green, blue);
  const l = (max + min) / 2;
  const delta = max - min;
  const s = delta === 0 ? 0 : delta / (1 - Math.abs(2 * l - 1));
  return { h: rgbToHsv({ r, g, b }).h, s, l };
}

export function hslToRgb(h: number, s: number, l: number): Rgb {
  const chroma = (1 - Math.abs(2 * l - 1)) * s;
  const v = l + chroma / 2;
  return hsvToRgb({ h, s: v === 0 ? 0 : (2 * (v - l)) / v, v });
}

/** Abaixo disso a cor é tratada como neutra (branco, cinza). */
const NEUTRAL_SATURATION = 0.1;

/**
 * Tons da legenda e do halo para uma cor emitida. Escurecer no tema claro e
 * clarear no escuro mantém o contraste da legenda sobre a tecla neutra, sem
 * alterar a matiz da emissão.
 */
export function emissionTones(color: Rgb, theme: "dark" | "light") {
  const { h, s, l } = rgbToHsl(color);
  // Branco e cinza não têm matiz (h = 0 é vermelho): reforçar a saturação
  // deles inventaria uma cor. Só as cores cromáticas ganham o mínimo.
  const chroma = s < NEUTRAL_SATURATION ? s : Math.max(s, 0.35);
  const legend =
    theme === "dark"
      ? hslToRgb(h, chroma, Math.max(l, 0.78))
      : hslToRgb(h, chroma, Math.min(l, 0.26));
  const glow = theme === "dark" ? hslToRgb(h, chroma, 0.62) : color;
  return { legend: rgbToHex(legend), glow: rgbToHex(glow) };
}
