import { Moon, Settings, Sun } from "lucide-react";
import type { Ref } from "react";
import { showsChannelBadge } from "../lib/channel";
import type { ReleaseChannel, Theme } from "../lib/contracts";
import { useText } from "../lib/i18n";
import mark from "../assets/alloy-03b.svg";
import { Button } from "./ui/button";

interface HeaderProps {
  channel: ReleaseChannel | null;
  effectiveTheme: "light" | "dark";
  pending: boolean;
  settingsOpen: boolean;
  settingsButton: Ref<HTMLButtonElement>;
  onSettings: () => void;
  onTheme: (theme: Theme) => void;
}

export function Header({
  channel,
  effectiveTheme,
  pending,
  settingsOpen,
  settingsButton,
  onSettings,
  onTheme,
}: HeaderProps) {
  const t = useText();
  const dark = effectiveTheme === "dark";
  const toggleLabel = t(dark ? "Ativar tema claro" : "Ativar tema escuro");
  return (
    <header className="alloy-header flex h-[60px] shrink-0 items-center justify-between gap-4 border-b border-outline bg-background px-6">
      <div className="flex shrink-0 items-center gap-2 text-brand font-bold whitespace-nowrap">
        <img src={mark} className="size-6" alt="" width={24} height={24} />
        <span>
          ALLOY <span className="text-brand-blue">ENGINE</span>
        </span>
        {showsChannelBadge(channel) && (
          <abbr
            className="alloy-channel-badge"
            title={t("Canal de desenvolvimento")}
          >
            DEV
          </abbr>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <Button
          variant="ghost"
          size="icon"
          aria-label={toggleLabel}
          title={toggleLabel}
          aria-disabled={pending || undefined}
          onClick={() => {
            if (!pending) onTheme(dark ? "light" : "dark");
          }}
        >
          {dark ? (
            <Sun aria-hidden size={18} />
          ) : (
            <Moon aria-hidden size={18} />
          )}
        </Button>
        <Button
          ref={settingsButton}
          variant="ghost"
          size="icon"
          aria-label={t("Configurações")}
          title={t("Configurações")}
          aria-pressed={settingsOpen || undefined}
          onClick={onSettings}
        >
          <Settings aria-hidden size={18} />
        </Button>
      </div>
    </header>
  );
}
