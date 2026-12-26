/**
 * Enquadramento da imagem do usuário (REF-067). Tudo é relativo ao lado maior
 * do recorte: o mesmo ajuste serve à prévia, à Home e às Configurações.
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

/**
 * Largura sobre altura do recorte de cada categoria de imagem: quadrado, e o
 * dobro de largo no teclado, para uma foto larga encher o cartão como as outras.
 */
export const cropAspect = { compact: 1, wide: 2 } as const;

/**
 * Transformação de uma imagem que ocupa o recorte com `object-fit: contain`. No
 * CSS, a porcentagem vertical é da altura.
 */
export const framingTransform = (
  { scale, rotation, x, y }: PictureFraming,
  aspect = 1,
) =>
  `translate(${x / 10}%, ${(y * aspect) / 10}%) rotate(${rotation}deg) scale(${scale / 100})`;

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
 * Menor alcance do deslocamento em cada eixo da imagem, sobre o lado menor do
 * recorte. Em 50%, uma imagem deslocada até aqui nos dois eixos ainda o toca.
 */
const REACH = 0.45;

/**
 * Arredondar a posição a desloca menos que isto, em milésimos (√2/2). Sem a
 * folga, limitar uma posição já limitada a moveria de novo.
 */
const ROUNDING = 0.75;

type Side = { x: number; y: number; length: number };

/**
 * Traz a posição para onde a imagem ainda aparece no recorte. O limite fica nos
 * eixos da própria imagem: qualquer ponto dela alcança o centro do recorte, e
 * uma imagem estreita chega perto da borda. `ratio` é largura sobre altura da
 * imagem, e `aspect`, do recorte. Um recorte largo vale por um quadrado que
 * desliza nele: a área permitida soma o trajeto do quadrado aos dois lados da
 * imagem, e uma posição fora dela vai para o ponto mais próximo (REF-084).
 */
export function clampFraming(
  framing: PictureFraming,
  ratio: number,
  aspect = 1,
): PictureFraming {
  const half = framing.scale / 200;
  const angle = (framing.rotation * Math.PI) / 180;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const height = 1 / aspect;
  const reach = (side: number) => Math.max(side, REACH * height) * 1000;
  // Direção e meio comprimento de cada par de lados da área permitida.
  const sides: readonly Side[] = [
    { x: 1, y: 0, length: (1 - height) * 500 },
    { x: cos, y: sin, length: reach(half * Math.min(1, ratio * height)) },
    { x: -sin, y: cos, length: reach(half * Math.min(height, 1 / ratio)) },
  ];
  const placed = (x: number, y: number): PictureFraming => ({
    ...framing,
    // `+ 0`: sem −0, que o JSON e as comparações tratariam como outro valor.
    x: Math.round(x) + 0,
    y: Math.round(y) + 0,
  });

  let nearest = { x: framing.x, y: framing.y, distance: Infinity };
  let inside = true;
  sides.forEach((side, index) => {
    // Distância do centro até a posição, na perpendicular a este lado.
    const offset = framing.y * side.x - framing.x * side.y;
    const facing = offset < 0 ? -1 : 1;
    // Os outros dois pares somados dão o meio do lado voltado para a posição.
    const middle = { x: 0, y: 0 };
    let limit = 0;
    sides.forEach((other, position) => {
      if (position === index) return;
      const across = side.x * other.y - side.y * other.x;
      limit += Math.abs(across) * other.length;
      // Lados paralelos se emendam: cada um fica com uma metade.
      const sign = facing * (Math.sign(across) || (index < position ? 1 : -1));
      middle.x += sign * other.x * other.length;
      middle.y += sign * other.y * other.length;
    });
    if (Math.abs(offset) > limit + ROUNDING) inside = false;
    const along =
      (framing.x - middle.x) * side.x + (framing.y - middle.y) * side.y;
    const at = Math.min(side.length, Math.max(-side.length, along));
    const x = middle.x + at * side.x;
    const y = middle.y + at * side.y;
    const distance = Math.hypot(framing.x - x, framing.y - y);
    if (distance < nearest.distance) nearest = { x, y, distance };
  });
  return inside ? placed(framing.x, framing.y) : placed(nearest.x, nearest.y);
}
