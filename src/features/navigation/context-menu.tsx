import {
  ArrowLeft,
  ClipboardPaste,
  Copy,
  RefreshCw,
  Scissors,
  TextSelect,
  type LucideIcon,
} from "lucide-react";
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { editsText } from "../../lib/escape-key.ts";
import { useText, type Text } from "../../lib/i18n";

/**
 * Menu de contexto do Alloy Engine (REF-009) e fim dos menus de navegador
 * sobre imagens (REF-019). O botão direito, a tecla Menu e Shift+F10 nunca
 * abrem o menu do WebKitGTK: sobre um campo editável aparece Recortar,
 * Copiar, Colar e Selecionar tudo; sobre um texto selecionado, só Copiar; no
 * restante da interface, inclusive sobre imagens, Voltar e Recarregar. Menus
 * próprios de um controle (o do preset, por exemplo) têm precedência: tratam
 * o evento e chamam `preventDefault()`.
 */

export type ContextKind = "general" | "text" | "edit";

/** Margem mínima até as bordas da janela e distância do ponteiro. */
export const MENU_MARGIN = 8;
export const MENU_OFFSET = 4;

interface Box {
  width: number;
  height: number;
}

/**
 * Canto superior esquerdo a 4 px do ponteiro; perto da borda direita abre à
 * esquerda, perto da inferior abre acima, nunca a menos de 8 px das bordas.
 */
export function menuPosition(
  point: { x: number; y: number },
  menu: Box,
  view: Box,
) {
  const place = (at: number, size: number, limit: number) => {
    let start = at + MENU_OFFSET;
    if (start + size > limit - MENU_MARGIN) start = at - MENU_OFFSET - size;
    return Math.max(MENU_MARGIN, Math.min(start, limit - MENU_MARGIN - size));
  };
  return {
    left: place(point.x, menu.width, view.width),
    top: place(point.y, menu.height, view.height),
  };
}

type Field = HTMLInputElement | HTMLTextAreaElement | HTMLElement;

/** Campo de edição de texto sob o ponteiro (ou focado, pelo teclado). */
export function editableField(target: EventTarget | null): Field | null {
  if (!(target instanceof Element)) return null;
  const field = target.closest<HTMLElement>(
    "input, textarea, [contenteditable]",
  );
  if (!field || !editsText(field)) return null;
  return "disabled" in field && field.disabled ? null : field;
}

function textControl(
  field: Field,
): field is HTMLInputElement | HTMLTextAreaElement {
  return (
    field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement
  );
}

/** Seleção de um campo; `null` quando o tipo do campo não a expõe. */
function fieldRange(field: Field) {
  if (!textControl(field)) return null;
  try {
    const { selectionStart: start, selectionEnd: end } = field;
    return start === null || end === null ? null : { start, end };
  } catch {
    return null;
  }
}

/** A seleção de texto do documento contém o ponto clicado. */
function selectionUnder(point: { x: number; y: number } | null) {
  const selection = document.getSelection();
  if (!selection || selection.isCollapsed || !selection.toString().trim())
    return null;
  const range = selection.getRangeAt(0);
  if (!point) return range.cloneRange();
  const inside = Array.from(range.getClientRects()).some(
    (rect) =>
      point.x >= rect.left &&
      point.x <= rect.right &&
      point.y >= rect.top &&
      point.y <= rect.bottom,
  );
  return inside ? range.cloneRange() : null;
}

interface Opened {
  kind: ContextKind;
  point: { x: number; y: number };
  /** Elemento focado antes do menu, que recebe o foco de volta. */
  focus: HTMLElement | null;
  field: Field | null;
  fieldRange: { start: number; end: number } | null;
  range: Range | null;
  back: boolean;
  selected: boolean;
  writable: boolean;
}

interface Item {
  id: string;
  label: Text;
  Icon: LucideIcon;
  disabled: boolean;
  run: () => void;
}

function edit(command: "cut" | "copy" | "paste") {
  // Preserva o histórico de Desfazer do campo, que continua no teclado.
  return document.execCommand(command);
}

export function ContextMenu({ back }: { back: (() => void) | null }) {
  const t = useText();
  const [opened, setOpened] = useState<Opened | null>(null);
  const [position, setPosition] = useState<{
    left: number;
    top: number;
  } | null>(null);
  const menu = useRef<HTMLDivElement>(null);

  const open = useEffectEvent((event: MouseEvent) => {
    // Menus próprios de um controle já trataram o evento.
    if (event.defaultPrevented) return;
    event.preventDefault();
    const target = event.target;
    // A tecla Menu e Shift+F10 chegam sem posição do ponteiro.
    const keyboard =
      event.button !== 2 || (event.clientX === 0 && event.clientY === 0);
    const anchor =
      target instanceof Element ? target.getBoundingClientRect() : null;
    const point = keyboard
      ? { x: anchor?.left ?? 0, y: anchor?.bottom ?? 0 }
      : { x: event.clientX, y: event.clientY };
    const field = editableField(target);
    const range = field ? null : selectionUnder(keyboard ? null : point);
    const selectedField = field ? fieldRange(field) : null;
    const selected = field
      ? selectedField
        ? selectedField.end > selectedField.start
        : !!document.getSelection()?.toString()
      : !!range;
    setPosition(null);
    setOpened({
      kind: field ? "edit" : range ? "text" : "general",
      point,
      focus:
        document.activeElement instanceof HTMLElement &&
        document.activeElement !== document.body
          ? document.activeElement
          : null,
      field,
      fieldRange: selectedField,
      range,
      // Sem tela anterior, ou com um diálogo aberto, não há para onde voltar.
      back: !!back && !document.querySelector("dialog[open]"),
      selected,
      writable: !!field && !("readOnly" in field && field.readOnly),
    });
  });

  useEffect(() => {
    function listener(event: MouseEvent) {
      open(event);
    }
    window.addEventListener("contextmenu", listener);
    return () => window.removeEventListener("contextmenu", listener);
  }, []);

  function close(restore = true) {
    setOpened(null);
    if (restore) opened?.focus?.focus({ preventScroll: true });
  }

  // Fecha ao clicar fora, ao rolar, ao redimensionar e ao perder o foco da
  // janela; o próximo botão direito abre um menu novo.
  useEffect(() => {
    if (!opened) return;
    function outside(event: Event) {
      if (!menu.current?.contains(event.target as Node)) setOpened(null);
    }
    function dismiss() {
      setOpened(null);
    }
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("wheel", dismiss, true);
    window.addEventListener("resize", dismiss);
    window.addEventListener("blur", dismiss);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("wheel", dismiss, true);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("blur", dismiss);
    };
  }, [opened]);

  useLayoutEffect(() => {
    if (!opened || !menu.current) return;
    const rect = menu.current.getBoundingClientRect();
    setPosition(
      menuPosition(
        opened.point,
        { width: rect.width, height: rect.height },
        { width: window.innerWidth, height: window.innerHeight },
      ),
    );
  }, [opened]);

  useEffect(() => {
    if (!position) return;
    menu.current
      ?.querySelector<HTMLButtonElement>("[role=menuitem]:not(:disabled)")
      ?.focus({ preventScroll: true });
  }, [position]);

  if (!opened) return null;
  const state = opened;

  /** Devolve o foco e a seleção ao campo antes de editar. */
  function restoreField() {
    const field = state.field;
    if (!field) return;
    field.focus({ preventScroll: true });
    if (state.fieldRange && textControl(field))
      field.setSelectionRange(state.fieldRange.start, state.fieldRange.end);
  }

  const items: Item[] =
    state.kind === "edit"
      ? [
          {
            id: "cut",
            label: "Recortar",
            Icon: Scissors,
            disabled: !state.selected || !state.writable,
            run: () => {
              restoreField();
              edit("cut");
            },
          },
          {
            id: "copy",
            label: "Copiar",
            Icon: Copy,
            disabled: !state.selected,
            run: () => {
              restoreField();
              edit("copy");
            },
          },
          {
            id: "paste",
            label: "Colar",
            Icon: ClipboardPaste,
            disabled: !state.writable,
            run: () => {
              restoreField();
              edit("paste");
            },
          },
          {
            id: "select-all",
            label: "Selecionar tudo",
            Icon: TextSelect,
            disabled: false,
            run: () => {
              const field = state.field;
              field?.focus({ preventScroll: true });
              if (field && textControl(field)) field.select();
              else document.execCommand("selectAll");
            },
          },
        ]
      : state.kind === "text"
        ? [
            {
              id: "copy",
              label: "Copiar",
              Icon: Copy,
              disabled: false,
              run: () => {
                const selection = document.getSelection();
                if (state.range && selection) {
                  selection.removeAllRanges();
                  selection.addRange(state.range);
                }
                edit("copy");
              },
            },
          ]
        : [
            {
              id: "back",
              label: "Voltar",
              Icon: ArrowLeft,
              disabled: !state.back,
              run: () => back?.(),
            },
            {
              id: "reload",
              label: "Recarregar",
              Icon: RefreshCw,
              disabled: false,
              run: () => window.location.reload(),
            },
          ];

  function keys(event: KeyboardEvent) {
    if (event.key === "Escape" || event.key === "Tab") {
      // O menu consome Esc: não volta de tela (REF-004).
      event.preventDefault();
      close();
      return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const enabled = Array.from(
      menu.current?.querySelectorAll<HTMLButtonElement>(
        "[role=menuitem]:not(:disabled)",
      ) ?? [],
    );
    if (!enabled.length) return;
    const index = enabled.findIndex((item) => item === document.activeElement);
    const next =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? enabled.length - 1
          : (index + (event.key === "ArrowDown" ? 1 : -1) + enabled.length) %
            enabled.length;
    enabled[next]?.focus();
  }

  return (
    <div
      ref={menu}
      role="menu"
      aria-label={t("Menu de contexto")}
      className="context-menu"
      data-kind={state.kind}
      style={
        position
          ? { left: position.left, top: position.top }
          : { left: 0, top: 0, visibility: "hidden" }
      }
      onKeyDown={keys}
      onContextMenu={(event) => {
        // Botão direito sobre o próprio menu não abre outro.
        event.preventDefault();
      }}
    >
      {items.map(({ id, label, Icon, disabled, run }) => (
        <button
          type="button"
          role="menuitem"
          key={id}
          data-action={id}
          disabled={disabled}
          onClick={() => {
            // O foco volta antes da ação: edição no campo, Voltar no destino.
            close(state.kind !== "general");
            run();
          }}
        >
          <Icon size={16} aria-hidden />
          <span>{t(label)}</span>
        </button>
      ))}
    </div>
  );
}
