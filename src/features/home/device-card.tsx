import {
  Battery,
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  LoaderCircle,
  Radio,
  Unplug,
} from "lucide-react";
import { DeviceImage } from "../../components/device-image";
import { UsbIcon } from "../../components/icons/usb";
import { useId, type DragEvent, type KeyboardEvent } from "react";
import { deviceVisuals } from "../../lib/device-visuals";
import { useText } from "../../lib/i18n";
import type {
  DeviceAppearance,
  DevicePicture,
  DeviceSnapshot,
} from "../../lib/contracts";
import { inventoryStatus } from "../device-status";
import { batteryFor } from "./model";

function DeviceStatus({ device }: { device: DeviceSnapshot }) {
  const t = useText();
  const battery = batteryFor(device);
  const wired = device.transport === "usb";
  const isConnected = device.connection === "connected";
  const connecting = isConnected && device.connecting;
  const ConnectionIcon = isConnected ? (wired ? UsbIcon : Radio) : Unplug;
  const status = inventoryStatus(device, battery);
  // REF-064: "Sem fio" descreve um headset que responde, não só a base.
  const typed = status === "Conectado" || status === "Carregando";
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
        {connecting ? (
          <LoaderCircle size={16} className="eq-saving" aria-hidden />
        ) : (
          <ConnectionIcon
            size={16}
            className={isConnected ? "device-status-accent" : undefined}
            aria-hidden
          />
        )}
        <span>{t(status)}</span>
        {typed && <span>{wired ? "USB" : t("Sem fio")}</span>}
      </span>
      {device.access === "permission_denied" && (
        <span>{t("Sem permissão")}</span>
      )}
      {device.recognition === "inconclusive" && (
        <span>{t("Não identificado")}</span>
      )}
      {device.recognition === "unsupported" && <span>{t("Sem suporte")}</span>}
      {battery !== null && (
        <span className="inline-flex items-center gap-1">
          <BatteryIcon
            size={18}
            className={
              typeof battery === "number" ? "device-status-accent" : undefined
            }
            aria-hidden
          />
          {typeof battery === "number" ? (
            <span className="text-foreground">
              <span className="sr-only">{t("Bateria")} </span>
              {battery}%
            </span>
          ) : battery === "communication_failure" ? (
            t("Falha na leitura")
          ) : (
            t("Sem leitura")
          )}
        </span>
      )}
    </span>
  );
}

interface DeviceCardProps {
  device: DeviceSnapshot;
  appearance?: DeviceAppearance | null;
  picture?: DevicePicture | null;
  onOpen?: (device: DeviceSnapshot) => void;
  reorder?: {
    start: (event: DragEvent) => void;
    drop: (event: DragEvent) => void;
    keyboard: (event: KeyboardEvent) => void;
  };
}

export function DeviceCard({
  device,
  appearance,
  picture,
  onOpen,
  reorder,
}: DeviceCardProps) {
  const titleId = useId();
  const detailsId = useId();
  const known = device.model !== "unknown";
  const t = useText();
  const content = (
    <>
      <span className="device-card-surface" data-card={device.id} aria-hidden />
      <span className="device-card-copy">
        <span id={titleId} className="device-card-name">
          {known ? device.displayName : t("Dispositivo USB")}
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
        <DeviceImage
          model={device.model}
          appearance={appearance}
          picture={picture}
          draggable={false}
          decoding="async"
        />
      </span>
    </>
  );

  return (
    <li className="device-entry" data-size={deviceVisuals[device.model].width}>
      {onOpen && known ? (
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
