import { invoke } from "@tauri-apps/api/core";
import { CircleAlert } from "lucide-react";
import { useState } from "react";
import type { DeviceSnapshot, PhysicalSafety } from "../../lib/contracts";
import { useText } from "../../lib/i18n";
import { canRetrySafety, physicalSafetyText } from "./safety-state";

/** REF-068: a failed exchange closed this USB connection until it is replaced. */
export const usbBlocked = (device: DeviceSnapshot | undefined) =>
  device?.connection === "connected" && device.usbBlocked === true;

export function UsbBlockedNotice() {
  const t = useText();
  return (
    <p role="alert" className="astro-blocked">
      <CircleAlert size={16} aria-hidden />
      <span>
        {t(
          "Base bloqueada por segurança. Reconecte o cabo USB da base para liberar.",
        )}
      </span>
    </p>
  );
}

/** Shown while the shared safety refuses physical operations. Retrying is
 * always an explicit user action. */
export function PhysicalSafetyNotice({
  state,
  onRetry,
}: {
  state: PhysicalSafety | undefined;
  /** Runs after the retry reached the backend. */
  onRetry?: () => void;
}) {
  const t = useText();
  const [busy, setBusy] = useState(false);
  const texts = physicalSafetyText(state);
  if (texts.length === 0) return null;
  const retry = canRetrySafety(state);
  return (
    <div
      role={state?.state === "failed" ? "alert" : "status"}
      className="astro-feedback astro-safety"
    >
      {texts.map((text) => (
        <p key={text}>{t(text)}</p>
      ))}
      {retry && (
        <button
          type="button"
          className="astro-choice alloy-button"
          disabled={busy}
          onClick={() => {
            setBusy(true);
            void invoke("retry_astro_hardware")
              .catch(() => {})
              .finally(() => {
                setBusy(false);
                onRetry?.();
              });
          }}
        >
          {t("Tentar novamente")}
        </button>
      )}
    </div>
  );
}
