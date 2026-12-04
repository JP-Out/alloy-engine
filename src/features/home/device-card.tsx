import {
  Battery,
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  Radio,
  Unplug,
  Usb,
} from "lucide-react";
import { useId } from "react";
import type { DeviceModel, DeviceSnapshot } from "../../lib/contracts";
import headsetImage from "../../assets/headset-demo.webp";
import keyboardImage from "../../assets/keyboard-demo.webp";
import { batteryFor } from "./model";

const visuals = {
  astro_a50_gen4_pc_xbox: { source: headsetImage, width: "compact" },
  redragon_vata_pro_abnt2: { source: keyboardImage, width: "wide" },
} as const satisfies Record<DeviceModel, { source: string; width: string }>;

function DeviceStatus({ device }: { device: DeviceSnapshot }) {
  const battery = batteryFor(device);
  const wired = device.transport === "usb";
  const isConnected = device.connection === "connected";
  const ConnectionIcon = isConnected ? (wired ? Usb : Radio) : Unplug;
  const connection = isConnected
    ? wired
      ? "USB"
      : "Sem fio"
    : device.connection === "disconnected"
      ? "Desconectado"
      : "Conexão desconhecida";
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
              <span className="sr-only">Bateria </span>
              {battery}%
            </span>
          ) : battery === "communication_failure" ? (
            "Falha ao ler a bateria"
          ) : battery === "unavailable" ? (
            "Bateria indisponível"
          ) : (
            "Bateria desconhecida"
          )}
        </span>
      )}
    </span>
  );
}

interface DeviceCardProps {
  device: DeviceSnapshot;
  onOpen?: (device: DeviceSnapshot) => void;
}

export function DeviceCard({ device, onOpen }: DeviceCardProps) {
  const titleId = useId();
  const detailsId = useId();
  const visual = visuals[device.model];
  const content = (
    <>
      <span className="device-card-copy">
        <span id={titleId} className="device-card-name">
          {device.displayName}
        </span>
        <span id={detailsId}>
          <DeviceStatus device={device} />
        </span>
      </span>
      <span className="device-card-media">
        <img src={visual.source} alt="" draggable={false} decoding="async" />
      </span>
    </>
  );

  return (
    <li className="device-entry" data-size={visual.width}>
      {onOpen ? (
        <button
          type="button"
          className="device-card device-card-action"
          data-device-id={device.id}
          aria-labelledby={titleId}
          aria-describedby={detailsId}
          title={device.displayName}
          onClick={() => onOpen(device)}
        >
          {content}
        </button>
      ) : (
        <div className="device-card">{content}</div>
      )}
    </li>
  );
}
