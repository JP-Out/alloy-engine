import { useEffect, useState } from "react";
import { Button } from "../../components/ui/button";
import type { GlobalSettings } from "../../lib/contracts";
import { useText } from "../../lib/i18n";
import { copyAutostartLine } from "../../lib/ipc";
import { SettingsRow, Switch } from "./controls";
import { autostartDetails, autostartFailure, settingsLabels } from "./options";
import type { useSettings } from "./use-settings";

function CopyLine() {
  const t = useText();
  const [copied, setCopied] = useState(0);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(0), 2000);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <Button
      onClick={() => {
        copyAutostartLine().then(
          () => setCopied((value) => value + 1),
          () => setCopied(0),
        );
      }}
    >
      <span aria-live="polite">
        {t(copied ? "Linha copiada" : "Copiar linha")}
      </span>
    </Button>
  );
}

/**
 * Iniciar com o sistema e Iniciar minimizado (REF-069). A chave mostra o
 * registro na sessão, que o ambiente gráfico também pode desligar, e não só a
 * preferência gravada.
 */
export function AutostartRows({
  store: { desktop, pending, error, change },
  settings,
}: {
  store: ReturnType<typeof useSettings>;
  settings: GlobalSettings;
}) {
  const support = desktop?.autostart;
  const available = support !== undefined && support !== "unavailable";
  const enabled = available && desktop?.autostartEnabled === true;
  const failed = error === autostartFailure;
  const minimizable = enabled && desktop?.trayAvailable === true;
  return (
    <>
      <SettingsRow
        label={settingsLabels.autostart}
        alert={failed}
        detail={
          failed
            ? autostartFailure
            : support === "unavailable"
              ? "Disponível só na versão instalada."
              : enabled
                ? autostartDetails[support]
                : undefined
        }
        action={enabled && support === "hyprland" ? <CopyLine /> : undefined}
      >
        {({ id, describedBy }) => (
          <Switch
            id={id}
            describedBy={describedBy}
            checked={enabled}
            disabled={!available}
            busy={pending}
            onChange={(next) => {
              void change({ autostart: next });
            }}
          />
        )}
      </SettingsRow>
      <SettingsRow
        label={settingsLabels.startMinimized}
        detail={minimizable ? undefined : "Requer início automático e bandeja."}
      >
        {({ id, describedBy }) => (
          <Switch
            id={id}
            describedBy={describedBy}
            checked={settings.startMinimized}
            disabled={!minimizable}
            busy={pending}
            onChange={(next) => {
              void change({ startMinimized: next });
            }}
          />
        )}
      </SettingsRow>
    </>
  );
}
