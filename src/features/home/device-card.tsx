import {
  Battery,
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  Radio,
  Cable,
  Unplug,
} from "lucide-react";
import { UsbIcon } from "../../components/icons/usb";
import { useId, type DragEvent, type KeyboardEvent } from "react";
import { useText } from "../../lib/i18n";
import type { DeviceModel, DeviceSnapshot } from "../../lib/contracts";
import headsetImage from "../../assets/headset-demo.webp";
import keyboardImage from "../../assets/keyboard-demo.webp";
import { batteryFor } from "./model";

export const deviceVisuals = {
  astro_a50_gen4_pc_xbox: { source: headsetImage, width: "compact" },
  redragon_vata_pro_abnt2: { source: keyboardImage, width: "wide" },
} as const satisfies Record<
  Exclude<DeviceModel, "unknown">,
  { source: string; width: string }
>;

function DeviceStatus({ device }: { device: DeviceSnapshot }) {
  const t = useText();
  const battery = batteryFor(device);
  const baseOnly = device.headset === "unknown";
  const wired = device.transport === "usb" || baseOnly;
  const isConnected = device.connection === "connected";
  const ConnectionIcon = isConnected ? (wired ? UsbIcon : Radio) : Unplug;
  const connection = isConnected
    ? wired
      ? baseOnly
        ? t("Base USB conectada")
        : "USB"
      : t("Sem fio")
    : device.connection === "disconnected"
      ? t("Desconectado")
      : t("Conexão desconhecida");
  const BatteryIcon =
    typeof battery !== "number" || battery === 0
      ? Battery
      : battery <= 20
        ? BatteryLow
        : battery <= 65
          ? BatteryMedium
          : BatteryFull;

  return (
    <span className="device-status">
      <span className="inline-flex items-center gap-1">
        <ConnectionIcon size={16} aria-hidden />
        {connection}
      </span>
      {device.access === "permission_denied" && (
        <span>{t("Sem permissão de acesso")}</span>
      )}
      {device.recognition === "inconclusive" && (
        <span>{t("Identificação inconclusiva")}</span>
      )}
      {device.recognition === "unsupported" && (
        <span>{t("Dispositivo não suportado")}</span>
      )}
      {battery !== null && (
        <span className="inline-flex items-center gap-1">
          <BatteryIcon
            size={18}
            className={
              typeof battery === "number" ? "device-battery" : undefined
            }
            aria-hidden
          />
          {typeof battery === "number" ? (
            <span className="text-foreground">
              <span className="sr-only">{t("Bateria")} </span>
              {battery}%
            </span>
          ) : battery === "communication_failure" ? (
            t("Falha ao ler a bateria")
          ) : battery === "unavailable" ? (
            t("Bateria indisponível")
          ) : (
            t("Bateria desconhecida")
          )}
        </span>
      )}
    </span>
  );
}

interface DeviceCardProps {
  device: DeviceSnapshot;
  onOpen?: (device: DeviceSnapshot) => void;
  reorder?: {
    start: (event: DragEvent) => void;
    drop: (event: DragEvent) => void;
    keyboard: (event: KeyboardEvent) => void;
  };
}

export function DeviceCard({ device, onOpen, reorder }: DeviceCardProps) {
  const titleId = useId();
  const detailsId = useId();
  const visual =
    device.model === "unknown" ? null : deviceVisuals[device.model];
  const t = useText();
  const content = (
    <>
      <span className="device-card-copy">
        <span id={titleId} className="device-card-name">
          {visual ? device.displayName : t("Dispositivo USB")}
        </span>
        <span id={detailsId}>
          <DeviceStatus device={device} />
        </span>
      </span>
      <span
        className="device-card-media"
        data-disconnected={
          device.connection === "disconnected" ? "" : undefined
        }
      >
        {visual ? (
          <img src={visual.source} alt="" draggable={false} decoding="async" />
        ) : (
          <Cable className="text-muted" size={48} aria-hidden />
        )}
      </span>
    </>
  );

  return (
    <li className="device-entry" data-size={visual?.width ?? "compact"}>
      {onOpen && visual ? (
        <button
          type="button"
          className="device-card device-card-action"
          data-device-id={device.id}
          aria-labelledby={titleId}
          aria-describedby={detailsId}
          onClick={() => onOpen(device)}
          draggable={Boolean(reorder)}
          onDragStart={reorder?.start}
          onDragOver={
            reorder
              ? (event) => {
                  if (
                    event.dataTransfer.types.includes(
                      "application/x-alloy-device",
                    )
                  )
                    event.preventDefault();
                }
              : undefined
          }
          onDrop={reorder?.drop}
          onKeyDown={reorder?.keyboard}
          aria-keyshortcuts={
            reorder
              ? "Alt+ArrowUp Alt+ArrowDown Alt+ArrowLeft Alt+ArrowRight"
              : undefined
          }
        >
          {content}
        </button>
      ) : (
        <div className="device-card">{content}</div>
      )}
    </li>
  );
}
