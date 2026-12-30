import { Copy, Minus, Moon, Settings, Square, Sun, X } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { channelBadge, type ChannelState } from "../lib/channel";
import type { Theme, WindowFrame } from "../lib/contracts";
import { useText } from "../lib/i18n";
import { controlWindow } from "../lib/ipc";
import { useWindowHandle } from "../lib/window-frame";
import mark from "../assets/alloy-03b.svg";
import { Button } from "./ui/button";

interface HeaderProps {
  channel: ChannelState;
  /** Janela sem a barra do sistema: os botões dela ficam aqui (REF-074). */
  frame: WindowFrame;
  effectiveTheme: "light" | "dark";
  pending: boolean;
  settingsOpen: boolean;
  /** Aviso de versão nova, antes dos botões (REF-089). */
  notice?: ReactNode;
  settingsButton: Ref<HTMLButtonElement>;
  onSettings: () => void;
  onTheme: (theme: Theme) => void;
}

export function Header({
  channel,
  frame,
  effectiveTheme,
  pending,
  settingsOpen,
  notice,
  settingsButton,
  onSettings,
  onTheme,
}: HeaderProps) {
  const t = useText();
  const dark = effectiveTheme === "dark";
  const badge = channelBadge(channel);
  const toggleLabel = t(dark ? "Ativar tema claro" : "Ativar tema escuro");
  const handle = useWindowHandle(frame.controls);
  const resizeLabel = t(frame.maximized ? "Restaurar" : "Maximizar");
  return (
    <header
      className="alloy-header flex h-[60px] shrink-0 items-center justify-between gap-4 border-b border-outline bg-background px-6"
      data-controls={frame.controls || undefined}
      {...handle}
    >
      <div className="flex shrink-0 items-center gap-2 text-brand font-bold whitespace-nowrap">
        <img
          src={mark}
          className="size-6"
          alt=""
          width={24}
          height={24}
          draggable={false}
        />
        <span className="alloy-wordmark">
          ALLOY <span className="text-brand-blue">ENGINE</span>
        </span>
        {badge && (
          <abbr
            className="alloy-channel-badge"
            data-tone={badge.tone}
            data-tooltip={t(badge.title)}
            aria-label={t(badge.title)}
          >
            {badge.text}
          </abbr>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-1">
        {notice}
        <Button
          variant="ghost"
          size="icon"
          aria-label={toggleLabel}
          data-tooltip={toggleLabel}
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
          data-tooltip={t("Configurações")}
          aria-pressed={settingsOpen || undefined}
          onClick={onSettings}
        >
          <Settings aria-hidden size={18} />
        </Button>
        {frame.controls && (
          <>
            <span className="h-5 w-px bg-outline" aria-hidden />
            <div
              className="flex items-center"
              role="group"
              aria-label={t("Janela")}
            >
              <Button
                variant="ghost"
                size="icon"
                aria-label={t("Minimizar")}
                data-tooltip={t("Minimizar")}
                onClick={() => controlWindow("minimize")}
              >
                <Minus aria-hidden size={18} />
              </Button>
              <Button
                variant="ghost"
                size="icon"
                aria-label={resizeLabel}
                data-tooltip={resizeLabel}
                onClick={() => controlWindow("toggle_maximize")}
              >
                {frame.maximized ? (
                  <Copy aria-hidden size={18} className="-scale-x-100" />
                ) : (
                  <Square aria-hidden size={18} />
                )}
              </Button>
              <Button
                variant="ghost"
                size="icon"
                className="alloy-window-close"
                aria-label={t("Fechar")}
                data-tooltip={t("Fechar")}
                onClick={() => controlWindow("close")}
              >
                <X aria-hidden size={18} />
              </Button>
            </div>
          </>
        )}
      </div>
    </header>
  );
}
