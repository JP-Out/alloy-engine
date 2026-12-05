import type { Language } from "./contracts";

export function resolveLocale(
  preference: Language | undefined,
  system: string,
) {
  return preference === "english" ||
    ((preference === "system" || preference === undefined) &&
      /^en(?:[-_]|$)/i.test(system))
    ? "en"
    : "pt-BR";
}
