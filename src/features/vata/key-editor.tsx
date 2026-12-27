import { LoaderCircle, RotateCcw, Trash2, Undo2 } from "lucide-react";
import {
  useEffect,
  useEffectEvent,
  useId,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { Button } from "../../components/ui/button";
import type { KeyboardGeometry } from "../../lib/contracts";
import { useText } from "../../lib/i18n";
import { ItemMenu } from "../astro/equalizer/item-menu";
import { undoShortcut } from "../astro/equalizer/undo-key";
import { escapeReturns } from "../navigation/escape";
import { parseHex } from "./color";
import { ColorEditor, FieldLabel } from "./controls";
import {
  NO_LIGHT,
  changedKeys,
  colorsInUse,
  keyGroups,
  keysDraft,
  paintKeys,
  rebase,
  sameKeys,
  selectedColors,
  undoColors,
  withColors,
} from "./keys";
import { useKeysDraft } from "./keys-store";

const none: ReadonlySet<string> = new Set();

/**
 * Edição da cor por tecla sobre as cores lidas. `read` é `null` sem as cores
 * do teclado; durante uma releitura (`rereading`), as últimas continuam.
 */
export function useKeyEditor({
  id,
  geometry,
  read,
  rereading,
  original,
  unconfirmed,
  listening,
}: {
  id: string;
  geometry: KeyboardGeometry;
  read: string | null;
  rereading: boolean;
  /** Cores de antes da primeira gravação pelo Alloy. */
  original: string | null;
  /** A última gravação das cores ficou sem confirmação. */
  unconfirmed: boolean;
  /** Esc e Ctrl+Z valem para esta tela. */
  listening: boolean;
}) {
  const [stored, set] = useKeysDraft(id);
  const [chosen, choose] = useState(none);
  const preview = useRef<SVGSVGElement>(null);
  // Uma releitura só continua a edição que estava na tela.
  const [had, setHad] = useState(false);
  if (!rereading && had !== (read !== null)) setHad(read !== null);
  useEffect(() => {
    if (read !== null) set((previous) => rebase(previous, read));
  }, [read, set]);
  useEffect(() => {
    if (unconfirmed)
      set((previous) =>
        previous && previous.colors !== previous.base
          ? { ...previous, failed: true }
          : previous,
      );
  }, [unconfirmed, set]);
  const draft = useMemo(
    () =>
      read !== null ? rebase(stored, read) : rereading && had ? stored : null,
    [read, rereading, had, stored],
  );
  const selected = useMemo(() => {
    if (!draft) return none;
    const drawn = geometry.keys.filter((key) => chosen.has(key.id));
    return drawn.length === chosen.size
      ? chosen
      : new Set(drawn.map((key) => key.id));
  }, [draft, geometry, chosen]);
  const changed = draft ? changedKeys(draft.base, draft.colors) : 0;
  const start = original ?? draft?.base ?? null;

  const shortcut = useEffectEvent((event: KeyboardEvent) => {
    if (!listening || !draft) return;
    if (selected.size > 0 && escapeReturns(event, document)) {
      event.preventDefault();
      // Sem teclas escolhidas, as cores se desabilitam com o foco nelas.
      if (document.activeElement?.closest(".vata-key-colors"))
        preview.current?.focus({ preventScroll: true });
      choose(none);
    } else if (changed > 0 && undoShortcut(event, document)) {
      event.preventDefault();
      set((previous) => previous && undoColors(previous));
    }
  });
  // No documento, antes da volta de tela pelo Esc, que ouve na janela.
  useEffect(() => {
    const listener = (event: KeyboardEvent) => shortcut(event);
    document.addEventListener("keydown", listener);
    return () => document.removeEventListener("keydown", listener);
  }, []);

  const recolor = (colors: string) =>
    set((previous) => previous && withColors(previous, colors));
  return {
    draft,
    preview,
    selected,
    choose,
    changed,
    paint: (color: string) =>
      draft && recolor(paintKeys(draft.colors, selected, color)),
    undo: () => set((previous) => previous && undoColors(previous)),
    discard: () => set((previous) => previous && keysDraft(previous.base)),
    /** Na demonstração, gravar só troca o ponto de partida local. */
    settle: () => set((previous) => previous && keysDraft(previous.colors)),
    restore:
      draft && start !== null && start !== draft.colors
        ? () => recolor(start)
        : null,
  };
}

export type KeyEditor = ReturnType<typeof useKeyEditor>;

/**
 * Coluna "Cor das teclas": a cor das escolhidas e as cores em uso. Sem `draft`,
 * à espera da primeira leitura, só a forma, com "—" (REF-086).
 */
export function KeyColorField({
  editor,
  disabled,
}: {
  editor: KeyEditor;
  disabled: boolean;
}) {
  const t = useText();
  const labelId = useId();
  const valueId = useId();
  const [editing, setEditing] = useState(false);
  const { draft, selected } = editor;
  const count = selected.size;
  const colors = draft ? selectedColors(draft.colors, selected) : [];
  const [first, second] = colors;
  const locked = disabled || !draft || count === 0;
  return (
    <div className="vata-field">
      <span className="vata-field-head">
        <FieldLabel id={labelId} text="Cor das teclas" />
        <span className="vata-key-count" role="status">
          {count === 1
            ? t("1 tecla")
            : count > 1 &&
              t("{count} teclas").replace("{count}", String(count))}
        </span>
      </span>
      <div className="vata-key-colors">
        <button
          type="button"
          className="vata-color-field alloy-button"
          aria-labelledby={`${labelId} ${valueId}`}
          aria-haspopup="dialog"
          disabled={locked}
          onClick={() => setEditing(true)}
        >
          {first !== undefined && (
            <span
              aria-hidden
              className="vata-swatch"
              style={{
                background:
                  second === undefined
                    ? `#${first}`
                    : `linear-gradient(90deg, #${first} 50%, #${second} 50%)`,
              }}
            />
          )}
          <span
            id={valueId}
            className="vata-hex"
            data-empty={first === undefined || undefined}
          >
            {!draft
              ? "—"
              : first === undefined
                ? t("Selecione teclas")
                : second === undefined
                  ? first === NO_LIGHT
                    ? t("Sem luz")
                    : `#${first.toUpperCase()}`
                  : t("Várias")}
          </span>
        </button>
        <div
          className="vata-used-colors"
          role="group"
          aria-label={t("Cores em uso")}
        >
          {draft &&
            colorsInUse(draft.base, draft.colors).map((color) => (
              <button
                key={color}
                type="button"
                className="vata-used-color"
                aria-label={`#${color.toUpperCase()}`}
                aria-pressed={colors.length === 1 && first === color}
                disabled={locked}
                style={{ "--color": `#${color}` } as CSSProperties}
                onClick={() => editor.paint(color)}
              />
            ))}
        </div>
      </div>
      {editing && !locked && (
        <ColorEditor
          title={
            count === 1
              ? t("Cor de 1 tecla")
              : t("Cor de {count} teclas").replace("{count}", String(count))
          }
          applied={parseHex(first ?? NO_LIGHT) ?? { r: 0, g: 0, b: 0 }}
          mixed={colors.length > 1}
          onClose={() => setEditing(false)}
          onApply={({ r, g, b }) =>
            editor.paint(
              [r, g, b]
                .map((channel) => channel.toString(16).padStart(2, "0"))
                .join(""),
            )
          }
        />
      )}
    </div>
  );
}

/** Barra de baixo: grupos de teclas e a gravação de tudo de uma vez. */
export function KeyBar({
  editor,
  geometry,
  disabled,
  paused,
  saving,
  saved,
  onSave,
}: {
  editor: KeyEditor;
  geometry: KeyboardGeometry;
  disabled: boolean;
  /** Relendo o teclado: nada pode ser gravado. */
  paused: boolean;
  saving: boolean;
  /** A última alteração confirmada foi a gravação das cores. */
  saved: boolean;
  onSave: (colors: string) => void;
}) {
  const t = useText();
  const labelId = useId();
  const bar = useRef<HTMLDivElement>(null);
  const groups = useMemo(() => keyGroups(geometry), [geometry]);
  const { draft, selected, changed } = editor;
  const pending = changed > 0;
  // Sem cores por gravar, os botões da direita somem com o foco neles.
  const shown = useRef(pending);
  useEffect(() => {
    if (shown.current && !pending && document.activeElement === document.body)
      bar.current
        ?.querySelector<HTMLButtonElement>(".eq-menu-trigger")
        ?.focus({ preventScroll: true });
    shown.current = pending;
  }, [pending]);
  const failed = draft?.failed && pending && !saving;
  return (
    <div ref={bar} className="vata-key-bar">
      <div className="vata-key-groups" role="group" aria-labelledby={labelId}>
        <span id={labelId} className="vata-key-count">
          {t("Selecionar")}
        </span>
        {groups.map(({ label, ids }) => {
          const active = sameKeys(ids, selected);
          return (
            <button
              key={label}
              type="button"
              className="alloy-button"
              aria-pressed={active}
              disabled={disabled}
              onClick={() => editor.choose(active ? none : ids)}
            >
              {t(label)}
            </button>
          );
        })}
      </div>
      <div className="vata-key-actions">
        <ItemMenu
          className="vata-key-options"
          selected={false}
          name={t("Opções das cores")}
          optionsLabel={t("Opções das cores")}
          disabled={disabled}
          items={[
            {
              action: "erase",
              label: t("Apagar teclas selecionadas"),
              Icon: Trash2,
              disabled: selected.size === 0,
            },
            {
              action: "restore",
              label: t("Restaurar cores originais"),
              Icon: RotateCcw,
              disabled: !editor.restore,
            },
          ]}
          onAction={(action) => {
            if (action === "erase") editor.paint(NO_LIGHT);
            else editor.restore?.();
          }}
        >
          <span
            className="vata-key-count"
            role="status"
            data-failed={failed || undefined}
          >
            {saving && (
              <LoaderCircle size={14} aria-hidden className="eq-saving" />
            )}
            {saving
              ? t("Gravando no teclado…")
              : failed
                ? t("O teclado não confirmou.")
                : pending
                  ? t("{count} por gravar").replace("{count}", String(changed))
                  : saved && t("Cores gravadas")}
          </span>
          {pending && (
            <Button
              variant="ghost"
              size="icon"
              className="vata-key-undo"
              aria-label={t("Desfazer")}
              data-tooltip={t("Desfazer")}
              disabled={disabled || !draft?.past.length}
              onClick={editor.undo}
            >
              <Undo2 size={16} aria-hidden />
            </Button>
          )}
        </ItemMenu>
        {draft && pending && (
          <>
            <button
              type="button"
              className="alloy-button vata-key-discard"
              disabled={disabled}
              onClick={editor.discard}
            >
              {t("Descartar")}
            </button>
            <button
              type="button"
              className="alloy-button vata-key-save"
              disabled={disabled}
              aria-disabled={paused || undefined}
              onClick={() => {
                if (!paused) onSave(draft.colors);
              }}
            >
              {t(failed ? "Tentar de novo" : "Gravar no teclado")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
