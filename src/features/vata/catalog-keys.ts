/** Ação resultante de uma tecla na lista de efeitos (padrão listbox). */
export type CatalogAction =
  | { type: "move"; index: number }
  | { type: "choose" }
  /** Fecha devolvendo o foco ao botão. */
  | { type: "close" }
  /** Tab e Shift+Tab: fecha com o foco no botão e deixa o navegador seguir. */
  | { type: "leave" };

/** Efeitos por coluna na lista (REF-041). */
export const catalogColumn = 7;

/**
 * Colunas e linhas da lista para `count` efeitos quando cabem até `fit`
 * colunas. Com menos colunas que o necessário, as linhas crescem e a lista rola.
 */
export function catalogGrid(count: number, fit: number) {
  const wanted = Math.max(1, Math.ceil(count / catalogColumn));
  const columns = Math.max(1, Math.min(wanted, fit));
  if (columns === 1) return { columns, rows: Math.max(1, count) };
  return {
    columns,
    rows: Math.max(catalogColumn, Math.ceil(count / columns)),
  };
}

/**
 * `null` quando a tecla não pertence à lista. `rows` é o número de linhas por
 * coluna: ← e → trocam de coluna e, numa coluna mais curta, param no último.
 */
export function catalogKey(
  key: string,
  active: number,
  last: number,
  rows = last + 1,
): CatalogAction | null {
  const move = (index: number): CatalogAction => ({
    type: "move",
    index: Math.min(last, Math.max(0, index)),
  });
  switch (key) {
    case "ArrowDown":
      return move(active + 1);
    case "ArrowUp":
      return move(active - 1);
    case "ArrowRight":
    case "ArrowLeft": {
      if (rows > last) return null;
      const right = key === "ArrowRight";
      const column = Math.floor(active / rows);
      if (right ? column === Math.floor(last / rows) : column === 0)
        return move(active);
      return move(active + (right ? rows : -rows));
    }
    case "Home":
      return move(0);
    case "End":
      return move(last);
    case "Enter":
    case " ":
      return { type: "choose" };
    case "Escape":
      return { type: "close" };
    case "Tab":
      return { type: "leave" };
    default:
      return null;
  }
}
