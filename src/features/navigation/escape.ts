import { useEffect, useEffectEvent } from "react";
import { plainEscape, type EscapeKeyEvent } from "../../lib/escape-key.ts";

export type { EscapeKeyEvent };

/**
 * Regra central do Escape (REF-004): nos menus de primeiro nível, Esc executa
 * a mesma ação da seta de retorno. Menus, diálogos e controles que consomem
 * Esc têm prioridade e sinalizam isso com `preventDefault()`.
 */

interface EscapeTarget {
  closest?: (selector: string) => unknown;
  tagName?: string;
  type?: string;
  isContentEditable?: boolean;
}

interface EscapeRoot {
  querySelector: (selector: string) => unknown;
}

const openLayer =
  "dialog, [role='dialog'], [role='alertdialog'], [role='menu'], [role='listbox']";

const nonTextInputs = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "hidden",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

function editsText(target: EscapeTarget) {
  if (target.isContentEditable) return true;
  const tag = target.tagName?.toLowerCase();
  if (tag === "textarea") return true;
  return tag === "input" && !nonTextInputs.has(target.type ?? "text");
}

export function escapeReturns(event: EscapeKeyEvent, root?: EscapeRoot) {
  if (!plainEscape(event)) return false;
  if (root?.querySelector("dialog[open]")) return false;
  const target = event.target as EscapeTarget | null;
  if (!target) return true;
  if (target.closest?.(openLayer)) return false;
  return !editsText(target);
}

/** `back` nulo indica que a tela atual não tem nível anterior (Home). */
export function useEscapeBack(back: (() => void) | null) {
  const handle = useEffectEvent((event: KeyboardEvent) => {
    if (!back || !escapeReturns(event, document)) return;
    event.preventDefault();
    back();
  });
  useEffect(() => {
    function listener(event: KeyboardEvent) {
      handle(event);
    }
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
}
