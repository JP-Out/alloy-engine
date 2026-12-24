import {
  ArrowLeft,
  AudioLines,
  Headphones,
  Lightbulb,
  Mouse,
  Wrench,
} from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "../../components/ui/button";
import { deviceViewLabels, primaryDeviceView, type DeviceView } from "./routes";
import { useText } from "../../lib/i18n";
import type { DeviceModel } from "../../lib/contracts";

const viewIcon = {
  controls: Headphones,
  equalizer: AudioLines,
  lighting: Lightbulb,
  settings: Wrench,
};

interface DeviceLayoutProps {
  model: Exclude<DeviceModel, "unknown">;
  view: DeviceView;
  onHome: () => void;
  onView: (view: DeviceView) => void;
  /**
   * Telas temporariamente indisponíveis (periférico restaurado por uma
   * recarga à espera do inventário): a tela atual segue indicada e Voltar à
   * Home continua ativo, como nos demais controles ocupados (`aria-disabled`).
   */
  waiting?: boolean;
  children: ReactNode;
}

export function DeviceLayout({
  model,
  view,
  onHome,
  onView,
  waiting = false,
  children,
}: DeviceLayoutProps) {
  const t = useText();
  const primary = primaryDeviceView[model];
  const PrimaryIcon =
    model === "logitech_superlight2_dex" ? Mouse : viewIcon[primary];
  return (
    <div className="device-layout">
      <nav
        className="device-sidebar"
        data-tooltip-side="right"
        aria-label={t("Navegação do dispositivo")}
      >
        <Button
          variant="ghost"
          size="icon"
          className="size-11"
          aria-label={t("Voltar à Home")}
          data-tooltip={t("Voltar à Home")}
          onClick={onHome}
        >
          <ArrowLeft size={24} aria-hidden />
        </Button>
        <hr className="my-1 w-8 border-outline" />
        <Button
          variant="ghost"
          size="icon"
          className="size-11"
          aria-label={t(deviceViewLabels[primary])}
          data-tooltip={t(deviceViewLabels[primary])}
          aria-current={view === primary ? "page" : undefined}
          aria-disabled={waiting || undefined}
          onClick={() => onView(primary)}
        >
          <PrimaryIcon size={18} aria-hidden />
        </Button>
        {model === "astro_a50_gen4_pc_xbox" && (
          <Button
            variant="ghost"
            size="icon"
            className="size-11"
            aria-current={view === "equalizer" ? "page" : undefined}
            aria-disabled={waiting || undefined}
            aria-label={t("Equalizador")}
            data-tooltip={t("Equalizador")}
            onClick={() => onView("equalizer")}
          >
            <AudioLines size={20} aria-hidden />
          </Button>
        )}
        <Button
          variant="ghost"
          size="icon"
          className="mt-auto size-11"
          aria-label={t(deviceViewLabels.settings)}
          data-tooltip={t(deviceViewLabels.settings)}
          aria-current={view === "settings" ? "page" : undefined}
          aria-disabled={waiting || undefined}
          onClick={() => onView("settings")}
        >
          <Wrench size={18} aria-hidden />
        </Button>
      </nav>
      {children}
    </div>
  );
}
