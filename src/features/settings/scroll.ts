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
 * Trecho mínimo de rolagem de cada seção: fração da área visível, com piso
 * de alguns passos da roda (cerca de 83 px cada no WebKitGTK), para que um
 * único passo não pule nenhuma seção.
 */
export const MIN_SPAN = 0.3;
export const MIN_SPAN_PX = 200;

/**
 * Rolagem a partir da qual cada seção fica ativa (a primeira, desde 0). Em
 * geral, quando o topo do card chega à linha de leitura, no meio da área
 * visível; a linha fica sempre acima do card seguinte ao que o clique põe no
 * topo. As seções finais, que não chegariam à linha ou teriam trechos curtos,
 * têm a troca antecipada para que cada uma tenha um trecho mínimo e a última
 * valha no fim, mas nunca antes de o card aparecer na área visível.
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
  const span = Math.min(
    Math.max(height * MIN_SPAN, MIN_SPAN_PX),
    maxScroll / count,
  );
  const starts = tops.map((top) => top - offset - line);
  starts[0] = 0;
  // Do fim para o começo: cada seção, a última inclusive, tem seu trecho.
  let next = maxScroll;
  for (let index = count - 1; index > 0; index--) {
    starts[index] = Math.min(starts[index]!, next - span);
    next = starts[index]!;
  }
  // Nenhuma seção fica ativa antes de o topo do card entrar na área visível.
  for (let index = 1; index < count; index++) {
    starts[index] = Math.max(
      starts[index]!,
      tops[index]! - offset - height + 1,
      starts[index - 1]! + 1,
    );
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
