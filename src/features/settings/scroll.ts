/** Posição de um card no conteúdo rolável: topo e altura, em pixels. */
export interface SectionBox {
  top: number;
  height: number;
}

/**
 * Fração do card anterior que precisa passar pelo topo do painel para a
 * seção seguinte (já visível) receber o destaque (REF-007).
 */
export const ACTIVE_SECTION_THRESHOLD = 0.5;

/**
 * Seção ativa para a rolagem `top` de um painel com `viewport` de altura e
 * `height` de conteúdo. Ao final da rolagem vale a última seção; antes, a
 * seção seguinte é escolhida quando metade do card anterior já saiu pelo
 * topo e ela aparece no painel. Os limiares crescem com o índice, então o
 * destaque não oscila numa mesma posição.
 */
export function activeCategory(
  sections: readonly (SectionBox | null)[],
  top: number,
  viewport: number,
  height: number,
) {
  if (height > viewport && top >= height - viewport - 2) {
    return Math.max(0, sections.length - 1);
  }
  for (let index = sections.length - 1; index > 0; index--) {
    const previous = sections[index - 1];
    const current = sections[index];
    if (!previous || !current) continue;
    const passed =
      top >= previous.top + previous.height * ACTIVE_SECTION_THRESHOLD;
    if (passed && current.top < top + viewport) return index;
  }
  return 0;
}
