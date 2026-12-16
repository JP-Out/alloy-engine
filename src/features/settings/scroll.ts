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
 * Trecho mínimo de rolagem de cada seção, em pixels: mais que um passo da
 * roda (cerca de 83 px no WebKitGTK), para que nenhuma seja pulada.
 */
export const MIN_SPAN_PX = 120;

/**
 * Trecho que basta para a roda não pular a seção: um passo e um pixel. Só é
 * usado quando o trecho de `MIN_SPAN_PX` exigiria trocar com o card anterior
 * ainda no centro da tela.
 */
export const WHEEL_STEP_PX = 84;

/** Margem final do conteúdo quando há espaço para ela, em pixels. */
export const END_SPACE = 32;

/**
 * Margem final que ainda deixa o último card inteiro na área visível no fim
 * da rolagem: a de sempre quando cabe, menor quando falta espaço e nenhuma se
 * o card for maior que a área visível.
 */
export function endSpace(last: SectionBox | null, height: number) {
  if (!last) return END_SPACE;
  return Math.max(0, Math.min(END_SPACE, height - last.height));
}

/**
 * Rolagem a partir da qual cada seção fica ativa (a primeira, desde 0).
 * Uma seção fica ativa quando o topo do seu card chega à linha de leitura, no
 * meio da área visível; a linha fica sempre acima do card seguinte ao que o
 * clique põe no topo. A última só vale quando o seu card está inteiro na
 * área visível, o que, por ser o último, acontece no fim da rolagem; até lá
 * continua a penúltima. Se o card for maior que a área visível, vale quando o
 * seu topo chega logo abaixo do título. Quando, perto do fim, o trecho de uma
 * seção ficaria menor que `MIN_SPAN_PX`, a sua troca é antecipada só o
 * necessário, sem passar do ponto em que o card anterior sai do centro (a
 * não ser que reste menos de um passo da roda) e sem ativar um card ainda
 * fora da área visível.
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
    Math.max(
      1,
      final
        ? final.top - offset + Math.min(0, final.height - height)
        : maxScroll,
    ),
  );
  const span = Math.min(MIN_SPAN_PX, maxScroll / count);
  const step = Math.min(WHEEL_STEP_PX, span);
  for (let index = last - 1; index > 0; index--) {
    const next = starts[index + 1]!;
    let start = Math.min(starts[index]!, next - span);
    // A troca antecipada espera o card anterior sair do centro, desde que
    // ainda sobre um passo da roda até a seção seguinte.
    const previous = sections[index - 1];
    if (previous) {
      const centered = previous.top + previous.height - offset - height / 2;
      if (start < centered) start = Math.min(centered, next - step);
    }
    starts[index] = start;
  }
  // Nenhuma seção fica ativa antes de o topo do card entrar na área visível.
  for (let index = 1; index < last; index++) {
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
 * Rolagem inteira do clique numa seção: o card no topo da área visível ou, se
 * ali já valesse outra seção, o meio do trecho da seção clicada, sempre
 * dentro dele, para ela continuar ativa.
 */
export function sectionTarget(
  sections: readonly (SectionBox | null)[],
  index: number,
  view: ScrollView,
) {
  const box = sections[index];
  if (!box || view.maxScroll <= 0) return 0;
  const starts = sectionStarts(sections, view);
  const max = Math.floor(view.maxScroll);
  const first = index === 0 ? 0 : Math.ceil(starts[index]!);
  const final = Math.min(Math.ceil(starts[index + 1] ?? Infinity) - 1, max);
  const top = Math.min(max, Math.max(0, Math.round(box.top - view.offset)));
  if (top >= first && top <= final) return top;
  if (first > final) return Math.min(first, max);
  return Math.floor((first + final) / 2);
}
