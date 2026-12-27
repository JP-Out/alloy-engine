import { useRef, type RefObject } from "react";
import type {
  BatteryPreference,
  DeviceSnapshot,
  DexSnapshot,
  GlobalSettings,
  LocalDevicePreference,
} from "../../lib/contracts";
import type { Personalization } from "../../lib/ipc";
import { useText, type Text } from "../../lib/i18n";
import { PageMotion, WaitNotice } from "../../lib/wait";
import { AstroCard, BatteryIndicator } from "../astro/controls";
import { BatteryPolicy, DeviceInformation, Field } from "../astro/page";
import { DeviceSettingsTop } from "../settings/device-name";
import { personalizable } from "../settings/preferences";
import type { MouseState } from "./model";

const links = {
  receiver: "Receptor USB",
  cable: "Cabo USB",
} as const satisfies Record<string, Text>;
const power = {
  charging: "Em carga",
  discharging: "Em descarga",
  docked: "Sem leitura",
  unknown: "Sem leitura",
} as const satisfies Record<string, Text>;
const states = {
  connected: "Conectado",
  disconnected: "Desconectado",
  unanswered: "Sem resposta",
} as const satisfies Record<MouseState, Text>;

export type DexPreferences = {
  originalName: string;
  preferences?: LocalDevicePreference;
  global?: GlobalSettings;
  preferencesBusy: boolean;
  preferencesError: Text | null;
  onPersonalize: (next: Personalization) => Promise<boolean>;
  onBattery: (battery: BatteryPreference) => Promise<boolean>;
};

/** Configurações do mouse Logitech DEX (REF-048). Só leitura do mouse. */
export function DexSettingsView({
  device,
  heading,
  snapshot,
  state,
  waiting,
  originalName,
  preferences,
  global,
  preferencesBusy,
  preferencesError,
  onPersonalize,
  onBattery,
}: DexPreferences & {
  device: DeviceSnapshot;
  heading: RefObject<HTMLHeadingElement | null>;
  snapshot: DexSnapshot | null;
  state: MouseState;
  waiting: boolean;
}) {
  const t = useText();
  const identity = snapshot?.identity;
  const battery = snapshot?.battery ?? null;
  const allowed = personalizable(device, preferences);
  const unavailable = waiting ? "—" : t("Indisponível");
  const root = useRef<HTMLDivElement>(null);
  return (
    <div ref={root} className="astro-page device-settings">
      <PageMotion
        root={root}
        waiting={waiting}
        notices={String(state === "disconnected")}
      />
      <WaitNotice waiting={waiting} corner />
      <DeviceSettingsTop
        heading={heading}
        model="logitech_superlight2_dex"
        editable={allowed}
        original={originalName}
        preferences={preferences}
        busy={preferencesBusy}
        error={preferencesError}
        onSave={onPersonalize}
      />
      {state === "disconnected" && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      <div className="astro-grid">
        <AstroCard title="Identificação">
          <DeviceInformation>
            <Field title="Modelo">{originalName}</Field>
            <Field title="Conexão">
              {identity ? t(links[identity.link]) : unavailable}
            </Field>
            <Field title="ID USB">{identity?.usbId ?? unavailable}</Field>
            <Field title="Revisão USB">
              {identity?.usbRevision ?? unavailable}
            </Field>
            <Field title="Firmware da aplicação">
              {identity?.application ?? unavailable}
            </Field>
            <Field title="Bootloader">
              {identity?.bootloader ?? unavailable}
            </Field>
            <Field title="Firmware do receptor">
              {identity?.receiver ?? unavailable}
            </Field>
          </DeviceInformation>
        </AstroCard>
        <AstroCard title="Bateria">
          <DeviceInformation>
            <Field title="Carga">
              <BatteryIndicator sample={battery} waiting={waiting} />
            </Field>
            <Field title="Carregamento">
              {waiting && !battery
                ? "—"
                : t(battery ? power[battery.power] : "Sem leitura")}
            </Field>
          </DeviceInformation>
          <hr />
          <DeviceInformation>
            <Field title="Mouse">{t(states[state])}</Field>
          </DeviceInformation>
          <hr />
          <BatteryPolicy
            preference={preferences?.battery ?? { mode: "global" }}
            allowed={allowed}
            busy={preferencesBusy}
            threshold={global?.batteryThreshold ?? 20}
            suspended={global?.alertBattery === false}
            onBattery={onBattery}
          />
        </AstroCard>
      </div>
      {snapshot?.source === "simulation" && (
        <p className="astro-demo astro-caption">{t("Demonstração")}</p>
      )}
    </div>
  );
}
