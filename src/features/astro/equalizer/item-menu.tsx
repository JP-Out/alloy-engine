import * as Popover from "@radix-ui/react-popover";
import { Ellipsis, type LucideIcon } from "lucide-react";
import { useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Button } from "../../../components/ui/button";
import { useLeaveRef } from "../../../lib/motion";

export type MenuItem<Action extends string> = {
  action: Action;
  label: string;
  Icon: LucideIcon;
  disabled?: boolean;
  destructive?: boolean;
};

/**
 * Linha com botão de opções e menu ancorado a ela, também pelo botão direito e
 * pelo teclado (Shift+F10 ou tecla de menu no botão principal). Usada pelos
 * presets e pelos slots do headset. Abrir o menu não seleciona o item.
 */
export function ItemMenu<Action extends string>({
  className,
  selected,
  name,
  optionsLabel,
  disabled,
  items,
  onAction,
  children,
}: {
  className: string;
  selected: boolean;
  name: string;
  optionsLabel: string;
  disabled: boolean;
  items: MenuItem<Action>[];
  onAction: (action: Action) => void;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuRef = useLeaveRef(menu);
  const keepFocus = useRef(true);
  function show() {
    if (disabled) return;
    keepFocus.current = true;
    setOpen(true);
  }
  function move(event: KeyboardEvent<HTMLDivElement>) {
    const enabled = Array.from(
      menu.current?.querySelectorAll<HTMLButtonElement>(
        "[role=menuitem]:not(:disabled)",
      ) ?? [],
    );
    const index = enabled.findIndex((item) => item === document.activeElement);
    const offset = event.key === "ArrowDown" ? 1 : -1;
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    // Destaque próprio das setas: o contorno de foco é só do Tab (REF-078).
    event.currentTarget.dataset.arrows = "";
    enabled[
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? enabled.length - 1
          : (index + offset + enabled.length) % enabled.length
    ]?.focus();
  }
  return (
    <Popover.Root
      open={open && !disabled}
      onOpenChange={(next) => {
        if (next && disabled) return;
        keepFocus.current = true;
        setOpen(next);
      }}
    >
      <Popover.Anchor asChild>
        <div
          className={className}
          data-selected={selected}
          onContextMenu={(event) => {
            event.preventDefault();
            show();
          }}
          onKeyDown={(event) => {
            if (
              (event.shiftKey && event.key === "F10") ||
              event.key === "ContextMenu"
            ) {
              event.preventDefault();
              show();
            }
          }}
        >
          {children}
          <Popover.Trigger asChild>
            <Button
              ref={trigger}
              type="button"
              variant="ghost"
              size="icon"
              className="eq-menu-trigger"
              disabled={disabled}
              aria-haspopup="menu"
              aria-label={optionsLabel}
            >
              <Ellipsis size={16} />
            </Button>
          </Popover.Trigger>
        </div>
      </Popover.Anchor>
      <Popover.Portal>
        <Popover.Content
          ref={menuRef}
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
              ?.querySelector<HTMLButtonElement>(
                "[role=menuitem]:not(:disabled)",
              )
              ?.focus();
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            if (keepFocus.current)
              trigger.current?.focus({ preventScroll: true });
          }}
        >
          {items.map(({ action, label, Icon, disabled, destructive }) => (
            <button
              type="button"
              role="menuitem"
              key={action}
              disabled={disabled}
              data-destructive={destructive === true}
              onClick={() => {
                keepFocus.current = false;
                trigger.current?.focus({ preventScroll: true });
                setOpen(false);
                onAction(action);
              }}
            >
              <Icon size={16} aria-hidden />
              {label}
            </button>
          ))}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
