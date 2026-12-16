/** Posição de um card no conteúdo rolável: topo e altura, em pixels. */
export interface SectionBox {
  top: number;
  height: number;
}

/** Rolagem da página e área visível abaixo do título fixo, em pixels. */
export interface ScrollView {
  /** Rolagem atual e máxima do contêiner. */
  scrollTop: number;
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
 * Seção ativa das Configurações. A linha de leitura fica no meio da área
 * visível, sempre acima do card seguinte ao que o clique põe no topo, para
 * que a seção escolhida continue ativa. As últimas seções, cujo topo não
 * chegaria a essa linha, são alcançadas porque, perto do fim da rolagem, a
 * linha desce até a borda inferior: cada uma tem sua vez e a última vale no
 * fim. A linha só desce com a rolagem, então a escolha depende só da posição
 * (a mesma nos dois sentidos) e nunca oscila.
 */
export function activeCategory(
  sections: readonly (SectionBox | null)[],
  { scrollTop, maxScroll, offset, height }: ScrollView,
) {
  const tops = sections.map((section) => section?.top ?? Infinity);
  if (tops.length < 2 || maxScroll <= 0) return 0;
  let spacing = Infinity;
  for (let index = 1; index < tops.length; index++) {
    const gap = tops[index]! - tops[index - 1]!;
    if (Number.isFinite(gap)) spacing = Math.min(spacing, gap);
  }
  const line = Math.max(0, Math.min(height * READING_LINE, spacing - 1));
  // Última seção que a linha fixa ainda alcança antes do fim da rolagem.
  let reach = 0;
  for (let index = 1; index < tops.length; index++) {
    if (tops[index]! <= maxScroll + offset + line) reach = index;
  }
  let mark = line;
  if (reach < tops.length - 1) {
    const start = Math.min(
      maxScroll,
      Math.max(0, tops[reach]! - offset - line),
    );
    const progress =
      scrollTop >= maxScroll - 2
        ? 1
        : scrollTop <= start
          ? 0
          : (scrollTop - start) / (maxScroll - start);
    mark = line + (height - line) * progress;
  }
  const position = scrollTop + offset + mark;
  for (let index = tops.length - 1; index > 0; index--) {
    if (tops[index]! <= position) return index;
  }
  return 0;
}
