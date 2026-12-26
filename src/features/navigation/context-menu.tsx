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
} from "react";
import { createPortal } from "react-dom";
import { editsText } from "../../lib/escape-key.ts";
import { useLeaveRef } from "../../lib/motion";
import { useText, type Text } from "../../lib/i18n";

/**
 * Menu de contexto do Alloy Engine (REF-009) e fim dos menus de navegador
 * sobre imagens (REF-019). O botão direito, a tecla Menu e Shift+F10 nunca
 * abrem o menu do WebKitGTK: sobre um campo editável aparece Recortar,
 * Copiar, Colar e Selecionar tudo; sobre um texto selecionado, só Copiar; no
 * restante da interface, inclusive sobre imagens, Voltar e Recarregar. Menus
 * próprios de um controle (o do preset, por exemplo) têm precedência: tratam
 * o evento e chamam `preventDefault()`.
 *
 * O menu nunca recebe o foco: o campo continua focado e a seleção de texto,
 * visível. As setas movem só o destaque (o mesmo do hover), Enter executa e
 * Esc fecha. Num `<dialog>` modal, o menu fica dentro dele: fora, seria
 * coberto pela camada superior e ficaria inerte.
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
  /** Aberto pela tecla Menu ou Shift+F10: destaca o primeiro item. */
  keyboard: boolean;
  /** Diálogo modal aberto, que passa a conter o menu. */
  layer: HTMLElement | null;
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

/** Itens de cada tipo de menu, com a ação ligada ao estado da abertura. */
function menuItems(state: Opened, back: (() => void) | null): Item[] {
  /** Devolve o foco e a seleção ao campo antes de editar. */
  function restoreField() {
    const field = state.field;
    if (!field) return;
    field.focus({ preventScroll: true });
    if (state.fieldRange && textControl(field))
      field.setSelectionRange(state.fieldRange.start, state.fieldRange.end);
  }

  if (state.kind === "edit")
    return [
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
    ];
  if (state.kind === "text")
    return [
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
    ];
  return [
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
}

const navigationKeys = ["ArrowDown", "ArrowUp", "Home", "End"];
const modifierKeys = ["Shift", "Control", "Alt", "Meta", "AltGraph"];

/** Próximo item destacado pelas setas, Home e End, em volta. */
function nextActive(key: string, ids: string[], active: string | null) {
  if (!ids.length) return null;
  const index = active ? ids.indexOf(active) : -1;
  const down = key === "ArrowDown";
  const next =
    key === "Home"
      ? 0
      : key === "End"
        ? ids.length - 1
        : index < 0
          ? down
            ? 0
            : ids.length - 1
          : (index + (down ? 1 : -1) + ids.length) % ids.length;
  return ids[next] ?? null;
}

export function ContextMenu({ back }: { back: (() => void) | null }) {
  const t = useText();
  const [opened, setOpened] = useState<Opened | null>(null);
  const [position, setPosition] = useState<{
    left: number;
    top: number;
  } | null>(null);
  /** Item destacado pelo hover ou pelas setas; o foco não sai do lugar. */
  const [active, setActive] = useState<string | null>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuRef = useLeaveRef(menu);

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
    // Sobre uma imagem o menu é sempre o Geral, mesmo dentro de uma seleção
    // de texto que a inclua (REF-019).
    const image = target instanceof Element && !!target.closest("img, picture");
    const range =
      field || image ? null : selectionUnder(keyboard ? null : point);
    const selectedField = field ? fieldRange(field) : null;
    const selected = field
      ? selectedField
        ? selectedField.end > selectedField.start
        : !!document.getSelection()?.toString()
      : !!range;
    const dialogs = document.querySelectorAll<HTMLElement>("dialog[open]");
    const state: Opened = {
      kind: field ? "edit" : range ? "text" : "general",
      point,
      keyboard,
      layer:
        (target instanceof Element ? target.closest("dialog") : null) ??
        dialogs[dialogs.length - 1] ??
        null,
      field,
      fieldRange: selectedField,
      range,
      // Sem tela anterior, ou com um diálogo aberto, não há para onde voltar.
      back: !!back && !dialogs.length,
      selected,
      writable: !!field && !("readOnly" in field && field.readOnly),
    };
    setPosition(null);
    // Pelo teclado, o primeiro item habilitado já vem destacado.
    setActive(
      keyboard
        ? (menuItems(state, back).find((item) => !item.disabled)?.id ?? null)
        : null,
    );
    setOpened(state);
  });

  useEffect(() => {
    function listener(event: MouseEvent) {
      open(event);
    }
    window.addEventListener("contextmenu", listener);
    return () => window.removeEventListener("contextmenu", listener);
  }, []);

  function activate(item: Item) {
    setOpened(null);
    item.run();
  }

  const keys = useEffectEvent((event: KeyboardEvent) => {
    if (!opened || modifierKeys.includes(event.key)) return;
    const enabled = menuItems(opened, back).filter((item) => !item.disabled);
    if (event.key === "Escape" || event.key === "Tab") {
      // O menu consome Esc: não volta de tela nem fecha o diálogo (REF-004).
      event.preventDefault();
      setOpened(null);
      return;
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      const item = enabled.find(({ id }) => id === active);
      if (item) activate(item);
      return;
    }
    if (!navigationKeys.includes(event.key)) {
      // Outra tecla (digitar no campo, um atalho) fecha o menu e segue.
      setOpened(null);
      return;
    }
    event.preventDefault();
    setActive(
      nextActive(
        event.key,
        enabled.map(({ id }) => id),
        active,
      ),
    );
  });

  // Fecha ao clicar fora, ao rolar, ao redimensionar e ao perder o foco da
  // janela; o próximo botão direito abre um menu novo. O teclado é lido na
  // captura do window, porque o foco fica no campo ou no controle de origem.
  useEffect(() => {
    if (!opened) return;
    function outside(event: Event) {
      if (!menu.current?.contains(event.target as Node)) setOpened(null);
    }
    function dismiss() {
      setOpened(null);
    }
    function key(event: KeyboardEvent) {
      keys(event);
    }
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", key, true);
    window.addEventListener("wheel", dismiss, true);
    window.addEventListener("resize", dismiss);
    window.addEventListener("blur", dismiss);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", key, true);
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

  if (!opened) return null;

  const element = (
    <div
      ref={menuRef}
      role="menu"
      aria-label={t("Menu de contexto")}
      className="context-menu"
      data-kind={opened.kind}
      data-placed={position ? "" : undefined}
      style={
        position
          ? { left: position.left, top: position.top }
          : { left: 0, top: 0, visibility: "hidden" }
      }
      onContextMenu={(event) => {
        // Botão direito sobre o próprio menu não abre outro.
        event.preventDefault();
      }}
      // O clique não tira o foco do campo nem a seleção do texto.
      onMouseDown={(event) => event.preventDefault()}
      // Itens desabilitados não recebem o ponteiro: sobre eles, o evento
      // chega ao menu e o destaque some, para o Enter não executar outro.
      onPointerMove={(event) => {
        const target =
          event.target instanceof Element
            ? event.target.closest<HTMLButtonElement>("[role=menuitem]")
            : null;
        const id = target && !target.disabled ? target.dataset.action : null;
        if ((id ?? null) !== active) setActive(id ?? null);
      }}
      onPointerLeave={() => setActive(null)}
    >
      {menuItems(opened, back).map((item) => (
        <button
          type="button"
          role="menuitem"
          tabIndex={-1}
          key={item.id}
          data-action={item.id}
          data-active={item.id === active ? "" : undefined}
          disabled={item.disabled}
          onClick={() => activate(item)}
        >
          <item.Icon size={16} aria-hidden />
          <span>{t(item.label)}</span>
        </button>
      ))}
    </div>
  );
  return opened.layer ? createPortal(element, opened.layer) : element;
}
