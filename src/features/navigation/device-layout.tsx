import { ArrowLeft, Headphones, Lightbulb, Wrench } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "../../components/ui/button";
import { deviceViewLabels, primaryDeviceView, type DeviceView } from "./routes";
import type { DeviceModel } from "../../lib/contracts";

const viewIcon = {
  controls: Headphones,
  lighting: Lightbulb,
  settings: Wrench,
};

interface DeviceLayoutProps {
  model: DeviceModel;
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
  const primary = primaryDeviceView[model];
  const PrimaryIcon = viewIcon[primary];
  return (
    <div className="device-layout">
      <nav className="device-sidebar" aria-label="Navegação do dispositivo">
        <Button
          variant="ghost"
          size="icon"
          className="size-11"
          aria-label="Voltar à Home"
          title="Voltar à Home"
          onClick={onHome}
        >
          <ArrowLeft size={24} aria-hidden />
        </Button>
        <hr className="my-1 w-8 border-outline" />
        <Button
          variant="ghost"
          size="icon"
          className="size-11"
          aria-label={deviceViewLabels[primary]}
          title={deviceViewLabels[primary]}
          aria-current={view === primary ? "page" : undefined}
          onClick={() => onView(primary)}
        >
          <PrimaryIcon size={18} aria-hidden />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="mt-auto size-11"
          aria-label={deviceViewLabels.settings}
          title={deviceViewLabels.settings}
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
