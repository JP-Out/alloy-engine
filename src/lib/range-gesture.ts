/** Teclas com que um `input[type=range]` ajusta o valor. */
export const rangeKeys = new Set([
  "ArrowLeft",
  "ArrowRight",
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  "PageUp",
  "PageDown",
]);

/**
 * Chama `release` uma única vez quando o ponteiro for solto ou cancelado em
 * qualquer ponto do documento, inclusive fora do controle. Os handlers do
 * React no próprio controle rodam antes (a raiz fica abaixo do documento).
 */
export function onPointerRelease(release: () => void) {
  const end = () => {
    document.removeEventListener("pointerup", end);
    document.removeEventListener("pointercancel", end);
    release();
  };
  document.addEventListener("pointerup", end);
  document.addEventListener("pointercancel", end);
}
