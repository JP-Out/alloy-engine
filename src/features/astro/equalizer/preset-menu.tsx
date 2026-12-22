import * as Popover from "@radix-ui/react-popover";
import { Check, Copy, Ellipsis, Pencil, Trash2, Upload } from "lucide-react";
import { useRef, useState, type KeyboardEvent } from "react";
import { useText } from "../../../lib/i18n";
import { Button } from "../../../components/ui/button";

const actions = [
  ["rename", "Renomear", Pencil],
  ["duplicate", "Duplicar", Copy],
  ["export", "Exportar", Upload],
  ["delete", "Excluir", Trash2],
] as const;

export type PresetAction = (typeof actions)[number][0];

export function PresetMenu({
  name,
  factory,
  disabled,
  selected,
  onSelect,
  onAction,
}: {
  name: string;
  factory: boolean;
  disabled: boolean;
  selected: boolean;
  onSelect: () => void;
  onAction: (action: PresetAction) => void;
}) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const keepFocus = useRef(true);
  const allowed = factory
    ? actions.filter(
        ([action]) => action === "duplicate" || action === "export",
      )
    : actions;
  function move(event: KeyboardEvent) {
    const items = Array.from(
      menu.current?.querySelectorAll<HTMLButtonElement>("[role=menuitem]") ??
        [],
    );
    const index = items.findIndex((item) => item === document.activeElement);
    const offset = event.key === "ArrowDown" ? 1 : -1;
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    items[
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? items.length - 1
          : (index + offset + items.length) % items.length
    ]?.focus();
  }
  return (
    <Popover.Root
      open={open}
      onOpenChange={(next) => {
        if (next && disabled) return;
        keepFocus.current = true;
        setOpen(next);
      }}
    >
      <Popover.Anchor asChild>
        <div
          className="eq-preset-row"
          data-selected={selected}
          onContextMenu={(event) => {
            event.preventDefault();
            if (!disabled) {
              keepFocus.current = true;
              setOpen(true);
            }
          }}
        >
          <button
            type="button"
            className="eq-preset-name"
            aria-pressed={selected}
            data-tooltip={name}
            onClick={onSelect}
            onKeyDown={(event) => {
              if (
                (event.shiftKey && event.key === "F10") ||
                event.key === "ContextMenu"
              ) {
                event.preventDefault();
                if (!disabled) {
                  keepFocus.current = true;
                  setOpen(true);
                }
              }
            }}
          >
            <span>{name}</span>
            {selected && (
              <Check size={16} aria-hidden="true" className="eq-preset-check" />
            )}
          </button>
          <Popover.Trigger asChild>
            <Button
              ref={trigger}
              type="button"
              variant="ghost"
              size="icon"
              className="eq-menu-trigger"
              disabled={disabled}
              aria-haspopup="menu"
              aria-label={`${t("Opções do preset")} · ${name}`}
            >
              <Ellipsis size={16} />
            </Button>
          </Popover.Trigger>
        </div>
      </Popover.Anchor>
      <Popover.Portal>
        <Popover.Content
          ref={menu}
          role="menu"
          aria-label={name}
          className="eq-menu"
          align="end"
          sideOffset={5}
          collisionPadding={10}
          onKeyDown={move}
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            menu.current
              ?.querySelector<HTMLButtonElement>("[role=menuitem]")
              ?.focus();
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            if (keepFocus.current)
              trigger.current?.focus({ preventScroll: true });
          }}
        >
          {allowed.map(([action, label, Icon]) => (
            <button
              type="button"
              role="menuitem"
              key={action}
              data-destructive={action === "delete"}
              onClick={() => {
                keepFocus.current = false;
                trigger.current?.focus({ preventScroll: true });
                setOpen(false);
                onAction(action);
              }}
            >
              <Icon size={16} aria-hidden />
              {t(label)}
            </button>
          ))}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
