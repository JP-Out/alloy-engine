import * as Popover from "@radix-ui/react-popover";
import { Check, ChevronDown, type LucideIcon } from "lucide-react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { useLeaveRef } from "../../lib/motion";

export interface SelectOption<V extends string = string> {
  value: V;
  /** Rótulo já traduzido. */
  label: string;
  icon?: LucideIcon;
  disabled?: boolean;
}

/**
 * Seletor compartilhado do Alloy Engine (REF-005), extraído do Noise Gate:
 * gatilho com o valor atual e seta, e lista ancorada a ele, com linhas de
 * 40 px, marca na opção escolhida e os estados do Design System. O foco vai à
 * opção escolhida ao abrir e volta ao gatilho ao fechar; aberto pelo ponteiro,
 * o WebKit não exibe o contorno de teclado. Setas, Home e End percorrem as
 * opções; Enter ou Espaço escolhem; Esc, Tab e o clique externo fecham.
 * Novos seletores reutilizam este componente, em vez de `<select>` nativo.
 */
export function Select<V extends string>({
  id,
  value,
  options,
  onChange,
  disabled,
  busy,
  label,
  labelledBy,
  describedBy,
  placeholder = "—",
  emptyText,
  showIcon,
  align = "start",
  className,
  open: controlledOpen,
  onOpenChange,
  restoreFocus = true,
}: {
  id?: string;
  value: V | null;
  options: readonly SelectOption<V>[];
  onChange: (value: V) => void;
  disabled?: boolean;
  /** Operação em andamento: o seletor fica visível, mas não abre. */
  busy?: boolean;
  /** Nome acessível quando não há rótulo visível (`labelledBy`). */
  label?: string;
  /** Rótulo visível; o nome acessível o combina com o valor atual. */
  labelledBy?: string;
  describedBy?: string;
  /** Texto visível sem valor reconhecido. */
  placeholder?: string;
  /** Valor anunciado sem seleção; por padrão, `placeholder`. */
  emptyText?: string;
  /** Repete no gatilho o ícone da opção escolhida. */
  showIcon?: boolean;
  align?: "start" | "end";
  className?: string;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Falso quando a tela foi ocultada: fechar não devolve o foco. */
  restoreFocus?: boolean;
}) {
  const valueId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const listRef = useLeaveRef<HTMLDivElement>();
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const [ownOpen, setOwnOpen] = useState(false);
  const [container, setContainer] = useState<HTMLElement | null>(null);
  // Desabilitado com a lista aberta: fecha, sem reabrir ao ser reabilitado.
  if (disabled && ownOpen) setOwnOpen(false);
  const open = (controlledOpen ?? ownOpen) && !disabled;
  const current = options.find((option) => option.value === value);
  const Icon = showIcon ? current?.icon : undefined;

  function setOpen(next: boolean) {
    if (next && (disabled || busy)) return;
    // Num <dialog> modal, a lista fica dentro dele: fora, seria coberta pela
    // camada superior e ficaria inerte.
    if (next) setContainer(trigger.current?.closest("dialog") ?? null);
    setOwnOpen(next);
    onOpenChange?.(next);
  }

  // Como no seletor nativo, clicar no rótulo (`<label for>`) só foca o gatilho:
  // não abre a lista nem a reabre logo depois de o clique externo fechá-la.
  useEffect(() => {
    const element = trigger.current;
    const labels = [...(element?.labels ?? [])];
    function focusOnly(event: MouseEvent) {
      event.preventDefault();
      element?.focus({ preventScroll: true });
    }
    for (const label of labels) label.addEventListener("click", focusOnly);
    return () => {
      for (const label of labels) label.removeEventListener("click", focusOnly);
    };
  }, [id]);

  const enabled = options.flatMap((option, index) =>
    option.disabled ? [] : [index],
  );

  function navigate(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    if (event.key === "Tab") {
      // A lista não faz parte da ordem do Tab: fecha e o foco volta ao gatilho.
      event.preventDefault();
      setOpen(false);
      return;
    }
    const position = enabled.indexOf(index);
    const last = enabled.length - 1;
    const next = {
      ArrowDown: enabled[position < 0 ? 0 : (position + 1) % enabled.length],
      ArrowUp: enabled[position <= 0 ? last : position - 1],
      Home: enabled[0],
      End: enabled[last],
    }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      // Destaque próprio das setas: o contorno de foco é só do Tab (REF-078).
      event.currentTarget.parentElement?.setAttribute("data-arrows", "");
      itemRefs.current[next]?.focus();
    }
  }

  const text = current?.label;
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button
          ref={trigger}
          id={id}
          type="button"
          className={
            className
              ? `alloy-select alloy-button ${className}`
              : "alloy-select alloy-button"
          }
          disabled={disabled}
          aria-disabled={busy || undefined}
          aria-haspopup="listbox"
          aria-label={
            label ? `${label} · ${text ?? emptyText ?? placeholder}` : undefined
          }
          aria-labelledby={labelledBy ? `${labelledBy} ${valueId}` : undefined}
          aria-describedby={describedBy}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              setOpen(true);
            }
          }}
        >
          {Icon && <Icon size={18} aria-hidden />}
          <span id={valueId} className="alloy-select-value">
            {text ?? placeholder}
          </span>
          <ChevronDown size={18} aria-hidden />
        </button>
      </Popover.Trigger>
      <Popover.Portal container={container}>
        <Popover.Content
          ref={listRef}
          className="alloy-select-list alloy-popover"
          align={align}
          sideOffset={4}
          collisionPadding={8}
          role="listbox"
          aria-label={label}
          aria-labelledby={labelledBy}
          onCloseAutoFocus={(event) => {
            if (!restoreFocus) event.preventDefault();
          }}
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            const selected = options.findIndex(
              (option) => option.value === value && !option.disabled,
            );
            itemRefs.current[
              selected < 0 ? (enabled[0] ?? 0) : selected
            ]?.focus();
          }}
        >
          {options.map((option, index) => {
            const OptionIcon = option.icon;
            const chosen = option.value === value;
            return (
              <button
                key={option.value}
                type="button"
                role="option"
                aria-selected={chosen}
                aria-disabled={option.disabled || undefined}
                ref={(element) => {
                  itemRefs.current[index] = element;
                }}
                className="alloy-button"
                onKeyDown={(event) => navigate(event, index)}
                onClick={() => {
                  if (option.disabled) return;
                  setOpen(false);
                  onChange(option.value);
                }}
              >
                {OptionIcon && <OptionIcon size={18} aria-hidden />}
                <span className="alloy-select-value">{option.label}</span>
                {chosen ? (
                  <Check size={16} aria-hidden />
                ) : (
                  <span className="alloy-select-mark" aria-hidden />
                )}
              </button>
            );
          })}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
