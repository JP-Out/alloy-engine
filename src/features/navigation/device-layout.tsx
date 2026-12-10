import {
  ArrowLeft,
  AudioLines,
  Headphones,
  Lightbulb,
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
  children: ReactNode;
}

export function DeviceLayout({
  model,
  view,
  onHome,
  onView,
  children,
}: DeviceLayoutProps) {
  const t = useText();
  const primary = primaryDeviceView[model];
  const PrimaryIcon = viewIcon[primary];
  return (
    <div className="device-layout">
      <nav
        className="device-sidebar"
        aria-label={t("Navegação do dispositivo")}
      >
        <Button
          variant="ghost"
          size="icon"
          className="size-11"
          aria-label={t("Voltar à Home")}
          title={t("Voltar à Home")}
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
          title={t(deviceViewLabels[primary])}
          aria-current={view === primary ? "page" : undefined}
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
            aria-label={t("Equalizador")}
            title={t("Equalizador")}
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
          title={t(deviceViewLabels.settings)}
          aria-current={view === "settings" ? "page" : undefined}
          onClick={() => onView("settings")}
        >
          <Wrench size={18} aria-hidden />
        </Button>
      </nav>
      {children}
    </div>
  );
}
