/** Ação resultante de uma tecla na lista de efeitos (padrão listbox). */
export type CatalogAction =
  | { type: "move"; index: number }
  | { type: "choose" }
  /** Fecha devolvendo o foco ao botão. */
  | { type: "close" }
  /** Tab e Shift+Tab: fecha com o foco no botão e deixa o navegador seguir. */
  | { type: "leave" };

/** `null` quando a tecla não pertence à lista. */
export function catalogKey(
  key: string,
  active: number,
  last: number,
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
