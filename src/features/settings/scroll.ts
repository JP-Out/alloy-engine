/** Posição de um card no conteúdo rolável: topo e altura, em pixels. */
export interface SectionBox {
  top: number;
  height: number;
}

/** Rolagem da página e área visível abaixo do título fixo, em pixels. */
export interface ScrollView {
  /** Rolagem máxima do contêiner. */
  maxScroll: number;
  /** Altura do título fixo: o conteúdo visível começa abaixo dele. */
  offset: number;
  /** Altura da área visível abaixo do título. */
  height: number;
}

/**
 * Posição da linha de leitura, como fração da área visível (REF-007): uma
 * seção fica ativa quando o topo do seu card passa por ela.
 */
export const READING_LINE = 0.5;

/**
 * Rolagem a partir da qual cada seção fica ativa (a primeira, desde 0).
 * Uma seção fica ativa quando o topo do seu card chega à linha de leitura, no
 * meio da área visível; a linha fica sempre acima do card seguinte ao que o
 * clique põe no topo. A última só vale quando o seu card está inteiro na
 * área visível, o que, por ser o último, acontece no fim da rolagem; até lá
 * continua a penúltima. Só em janelas muito altas, em que o topo de uma seção
 * intermediária não chegaria à linha antes disso, as seções que sobram
 * dividem por igual o trecho até a última, sem ativar um card ainda fora da
 * área visível.
 */
export function sectionStarts(
  sections: readonly (SectionBox | null)[],
  { maxScroll, offset, height }: ScrollView,
) {
  const count = sections.length;
  const tops = sections.map((section) => section?.top ?? Infinity);
  if (count < 2 || maxScroll <= 0)
    return tops.map((_, index) => (index === 0 ? 0 : Infinity));
  let spacing = Infinity;
  for (let index = 1; index < count; index++) {
    const gap = tops[index]! - tops[index - 1]!;
    if (Number.isFinite(gap)) spacing = Math.min(spacing, gap);
  }
  const line = Math.max(0, Math.min(height * READING_LINE, spacing - 1));
  const starts = tops.map((top) => top - offset - line);
  starts[0] = 0;
  const last = count - 1;
  const final = sections[last];
  starts[last] = Math.min(
    maxScroll,
    Math.max(1, final ? final.top + final.height - offset - height : maxScroll),
  );
  let reach = last - 1;
  while (reach > 0 && !(starts[reach]! < starts[last]!)) reach--;
  const from = starts[reach]!;
  for (let index = reach + 1; index < last; index++) {
    const share =
      from + ((starts[last]! - from) * (index - reach)) / (last - reach);
    starts[index] = Math.max(share, tops[index]! - offset - height + 1);
  }
  return starts;
}

/**
 * Seção ativa na rolagem `scrollTop`. Depende só da posição: é a mesma nos
 * dois sentidos e não oscila.
 */
export function activeCategory(
  sections: readonly (SectionBox | null)[],
  view: ScrollView & { scrollTop: number },
) {
  const starts = sectionStarts(sections, view);
  for (let index = starts.length - 1; index > 0; index--) {
    if (view.scrollTop >= starts[index]!) return index;
  }
  return 0;
}

/**
 * Rolagem do clique numa seção: o card no topo da área visível ou, se ali
 * já valesse outra seção, o meio do trecho da seção clicada, para ela
 * continuar ativa.
 */
export function sectionTarget(
  sections: readonly (SectionBox | null)[],
  index: number,
  view: ScrollView,
) {
  const box = sections[index];
  if (!box || view.maxScroll <= 0) return 0;
  const starts = sectionStarts(sections, view);
  const top = Math.max(0, Math.min(box.top - view.offset, view.maxScroll));
  const start = index === 0 ? 0 : starts[index]!;
  const end = Math.min(starts[index + 1] ?? Infinity, view.maxScroll + 1);
  if (top >= start && top < end) return top;
  return Math.round(Math.min(view.maxScroll, (start + end) / 2));
}
