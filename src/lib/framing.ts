/**
 * Enquadramento da imagem do usuário (REF-067). Tudo é relativo ao lado do
 * recorte quadrado: o mesmo ajuste serve à prévia, à Home e às Configurações.
 */
import type { PictureFraming } from "./contracts";

export const initialFraming: PictureFraming = {
  scale: 100,
  rotation: 0,
  x: 0,
  y: 0,
};

export const framingLimits = {
  scale: { min: 50, max: 200 },
  rotation: { min: -180, max: 180 },
} as const;

/** Transformação de uma imagem que ocupa o recorte com `object-fit: contain`. */
export const framingTransform = ({ scale, rotation, x, y }: PictureFraming) =>
  `translate(${x / 10}%, ${y / 10}%) rotate(${rotation}deg) scale(${scale / 100})`;

/**
 * Valor digitado, com ou sem o símbolo da unidade e com sinal comum ou
 * tipográfico; `null` se não é inteiro ou sai da faixa.
 */
export function parseFraming(field: keyof typeof framingLimits, text: string) {
  const match = /^\s*([+-]?\d{1,4})\s*[%°]?\s*$/.exec(text.replace("−", "-"));
  const value = Number(match?.[1]);
  const { min, max } = framingLimits[field];
  return match && value >= min && value <= max ? value : null;
}

export const showFraming = (
  field: keyof typeof framingLimits,
  value: number,
) => (field === "scale" ? `${value}%` : `${String(value).replace("-", "−")}°`);

/** Um quarto de volta, à direita ou à esquerda, trazido para a faixa. */
export function quarterTurn(rotation: number, direction: 1 | -1 = 1) {
  const next = rotation + 90 * direction;
  const { min, max } = framingLimits.rotation;
  return next > max ? next - 360 : next < min ? next + 360 : next;
}

/**
 * Rolagem, em px, que vale um passo de 5%. No WebKitGTK, um clique da roda
 * varia com a altura da janela (93 px em 900): aqui, sempre passa do passo.
 */
const NOTCH = 60;

/**
 * Escala depois de um evento da roda: para cima amplia. Um evento vale no
 * máximo um passo; os pequenos, de touchpad, somam frações.
 */
export function wheelScale(
  scale: number,
  { deltaY, deltaMode }: Pick<WheelEvent, "deltaY" | "deltaMode">,
) {
  const notches = deltaMode === 0 ? deltaY / NOTCH : deltaY;
  const { min, max } = framingLimits.scale;
  const step = Math.min(1, Math.max(-1, notches)) * 5;
  return Math.min(max, Math.max(min, scale - step));
}

/**
 * Menor alcance do deslocamento em cada eixo da imagem. Com o maior lado em
 * 50% do recorte, uma imagem deslocada até aqui nos dois eixos ainda o toca.
 */
const REACH = 0.45;

/**
 * Traz a posição para onde a imagem ainda aparece no recorte. O limite fica nos
 * eixos da própria imagem: qualquer ponto dela alcança o centro do recorte, e
 * uma imagem estreita chega perto da borda. `ratio` é largura sobre altura.
 */
export function clampFraming(
  framing: PictureFraming,
  ratio: number,
): PictureFraming {
  const half = framing.scale / 200;
  const angle = (framing.rotation * Math.PI) / 180;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const limit = (side: number, value: number) => {
    const reach = Math.max(side, REACH) * 1000;
    return Math.min(reach, Math.max(-reach, value));
  };
  const along = framing.x * cos + framing.y * sin;
  const across = framing.y * cos - framing.x * sin;
  const a = limit(half * Math.min(1, ratio), along);
  const b = limit(half * Math.min(1, 1 / ratio), across);
  // `+ 0`: sem −0, que o JSON e as comparações tratariam como outro valor.
  return {
    ...framing,
    x:
      Math.round(a === along && b === across ? framing.x : a * cos - b * sin) +
      0,
    y:
      Math.round(a === along && b === across ? framing.y : a * sin + b * cos) +
      0,
  };
}
