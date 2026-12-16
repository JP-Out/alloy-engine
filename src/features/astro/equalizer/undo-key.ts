import {
  editsText,
  type EscapeKeyEvent,
  type KeyTarget,
} from "../../../lib/escape-key.ts";
import { openLayer } from "../../navigation/escape.ts";

interface UndoTarget extends KeyTarget {
  closest?: (selector: string) => unknown;
}

interface UndoRoot {
  querySelector: (selector: string) => unknown;
}

/** Campos numéricos do editor que entregam o Ctrl+Z ao Desfazer. */
export const undoField = "[data-eq-undo]";

/** Ctrl+Z (ou Meta+Z) sem Shift, Alt nem composição (IME). */
export function undoKey(event: Omit<EscapeKeyEvent, "target">) {
  return (
    event.key.toLowerCase() === "z" &&
    !event.defaultPrevented &&
    !event.isComposing &&
    !event.nativeEvent?.isComposing &&
    !event.altKey &&
    !event.shiftKey &&
    event.ctrlKey !== event.metaKey
  );
}

/**
 * Ctrl+Z (REF-029): aciona o Desfazer do equalizador, com a mesma regra do
 * botão. Como o Esc da REF-004, cede a diálogos e menus abertos e aos campos de
 * texto. A exceção são os campos numéricos do editor (`data-eq-undo`): sem texto
 * pendente, o atalho também desfaz a última edição; com texto pendente, o
 * próprio campo o descarta antes (o desfazer nativo do navegador usa uma pilha
 * da página inteira e alteraria outro campo).
 */
export function undoShortcut(event: EscapeKeyEvent, root?: UndoRoot) {
  if (!undoKey(event)) return false;
  if (root?.querySelector("dialog[open]")) return false;
  const target = event.target as UndoTarget | null;
  if (!target) return true;
  if (target.closest?.(openLayer)) return false;
  return !editsText(target) || Boolean(target.closest?.(undoField));
}
