import * as Popover from "@radix-ui/react-popover";
import { Check, Moon, Settings, Sun } from "lucide-react";
import { useRef } from "react";
import type { Theme } from "../lib/contracts";
import mark from "../assets/alloy-03b.svg";
import { Button } from "./ui/button";

const themeOptions: readonly { value: Theme; label: string }[] = [
  { value: "system", label: "Acompanhar o sistema" },
  { value: "light", label: "Claro" },
  { value: "dark", label: "Escuro" },
];

interface HeaderProps {
  theme: Theme;
  effectiveTheme: "light" | "dark";
  pending: boolean;
  onTheme: (theme: Theme) => void;
}

export function Header({
  theme,
  effectiveTheme,
  pending,
  onTheme,
}: HeaderProps) {
  const appearanceTrigger = useRef<HTMLButtonElement>(null);
  const dark = effectiveTheme === "dark";
  const toggleLabel = dark ? "Ativar tema claro" : "Ativar tema escuro";

  return (
    <header className="alloy-header flex h-[60px] shrink-0 items-center justify-between gap-4 border-b border-outline bg-background px-6">
      <div className="flex shrink-0 items-center gap-2 text-brand font-bold whitespace-nowrap">
        <img src={mark} className="size-6" alt="" width={24} height={24} />
        <span>
          ALLOY <span className="text-brand-blue">ENGINE</span>
        </span>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <Button
          variant="ghost"
          size="icon"
          aria-label={toggleLabel}
          title={toggleLabel}
          disabled={pending}
          onClick={() => onTheme(dark ? "light" : "dark")}
        >
          {dark ? (
            <Sun aria-hidden="true" size={18} />
          ) : (
            <Moon aria-hidden="true" size={18} />
          )}
        </Button>
        <Popover.Root>
          <Popover.Trigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Configurações"
              title="Configurações"
              ref={appearanceTrigger}
            >
              <Settings aria-hidden="true" size={18} />
            </Button>
          </Popover.Trigger>
          <Popover.Portal>
            <Popover.Content
              aria-labelledby="appearance-heading"
              className="alloy-popover z-10 w-64 rounded-card border border-outline bg-surface p-4 text-foreground"
              align="end"
              sideOffset={8}
              collisionPadding={12}
              onCloseAutoFocus={(event) => {
                const focused = document.activeElement;
                if (
                  focused &&
                  focused !== document.body &&
                  focused !== appearanceTrigger.current
                ) {
                  event.preventDefault();
                }
              }}
            >
              <h2
                id="appearance-heading"
                className="mb-3 text-section font-semibold"
              >
                Aparência
              </h2>
              <div
                className="grid gap-1"
                role="group"
                aria-label="Tema do aplicativo"
              >
                {themeOptions.map(({ value, label }) => (
                  <Button
                    key={value}
                    variant="ghost"
                    className="justify-between px-3"
                    aria-pressed={theme === value}
                    disabled={pending}
                    onClick={() => onTheme(value)}
                  >
                    {label}
                    {theme === value && <Check size={16} aria-hidden="true" />}
                  </Button>
                ))}
              </div>
            </Popover.Content>
          </Popover.Portal>
        </Popover.Root>
      </div>
    </header>
  );
}
