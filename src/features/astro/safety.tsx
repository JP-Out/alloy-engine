import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import type { PhysicalSafety } from "../../lib/contracts";
import { useText } from "../../lib/i18n";
import { physicalSafetyText } from "./safety-state";

/** Shown while the shared safety refuses physical operations. Retrying is
 * always an explicit user action. */
export function PhysicalSafetyNotice({
  state,
}: {
  state: PhysicalSafety | undefined;
}) {
  const t = useText();
  const [busy, setBusy] = useState(false);
  const texts = physicalSafetyText(state);
  if (texts.length === 0) return null;
  const retry = state?.state === "failed" || state?.state === "in_use";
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
              .finally(() => setBusy(false));
          }}
        >
          {t("Tentar novamente")}
        </button>
      )}
    </div>
  );
}
