import {
  useContext,
  useId,
  useRef,
  type ReactNode,
  type RefObject,
} from "react";
import type {
  AstroAudioRoute,
  AstroSnapshot,
  AudioRole,
  BatteryPreference,
  DeviceSnapshot,
  FirmwareReading,
  GlobalSettings,
  LocalDevicePreference,
} from "../../lib/contracts";
import type { Personalization } from "../../lib/ipc";
import { useText, type Text } from "../../lib/i18n";
import { PageMotion, WaitNotice } from "../../lib/wait";
import { modelEntry } from "../../lib/device-catalog";
import { Select } from "../../components/ui/select";
import { Choice, Switch } from "../settings/controls";
import { DeviceSettingsTop } from "../settings/device-name";
import { DeviceHeader } from "../navigation/device-header";
import { personalizable } from "../settings/preferences";
import { useAstro, useAstroMeter } from "./client";
import { SettingsSaveHeader } from "./settings-save";
import { lockedValue, saveLocks } from "./settings-save-state";
import { AstroHeaderStatus, statuses } from "./header-status";
import { PhysicalSafetyNotice, UsbBlockedNotice, usbBlocked } from "./safety";
import { physicalAllowed, physicalSafetyText } from "./safety-state";
import {
  AstroCard,
  BalanceControl,
  BatteryIndicator,
  LevelMeter,
  NoiseGateControl,
  SafetyBlocked,
  SliderControl,
} from "./controls";

type AstroProps = {
  settings: boolean;
  visible: boolean;
  device: DeviceSnapshot;
  originalName: string;
  heading: RefObject<HTMLHeadingElement | null>;
  preferences?: LocalDevicePreference;
  global?: GlobalSettings;
  preferencesBusy: boolean;
  preferencesError: Text | null;
  onPersonalize: (next: Personalization) => Promise<boolean>;
  onBattery: (battery: BatteryPreference) => Promise<boolean>;
  onOpenEqualizer: () => void;
};

const power = {
  charging: "Carregando",
  discharging: "Descarregando",
  docked: "Sem leitura",
  unknown: "Sem leitura",
} as const satisfies Record<string, Text>;
const batteryPolicies = {
  global: "Usar padrão global",
  custom: "Personalizar",
  disabled: "Desativar",
} as const satisfies Record<string, Text>;
/** Os ajustes do headset de cada tela (REF-058). */
const controlSettings = ["sidetone", "noise_gate"] as const;
const preferenceSettings = ["alerts"] as const;
const limits = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50] as const;

export function AstroPage(props: AstroProps) {
  const { settings, visible, device, heading } = props;
  const t = useText();
  const controller = useAstro(
    device.id,
    device.generation,
    visible ? (settings ? "settings" : "controls") : null,
  );
  const { snapshot, loading: waiting } = controller;
  const root = useRef<HTMLDivElement>(null);
  return (
    <div
      ref={root}
      className={settings ? "astro-page device-settings" : "astro-page"}
    >
      <PageMotion
        root={root}
        waiting={waiting}
        notices={`${device.connection}|${controller.error}|${waiting || `${usbBlocked(device)}|${physicalSafetyText(snapshot?.physicalSafety).join()}`}`}
      />
      {settings ? (
        <DeviceSettingsTop
          heading={heading}
          model="astro_a50_gen4_pc_xbox"
          editable={personalizable(device, props.preferences)}
          original={props.originalName}
          preferences={props.preferences}
          busy={props.preferencesBusy}
          error={props.preferencesError}
          onSave={props.onPersonalize}
        />
      ) : (
        <DeviceHeader heading={heading} title="Controles">
          <WaitNotice waiting={waiting} />
          <AstroHeaderStatus device={device} snapshot={snapshot} />
        </DeviceHeader>
      )}
      {device.connection !== "connected" && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      {settings && <WaitNotice waiting={waiting} corner />}
      {controller.error && (
        <p role="status" className="astro-feedback">
          {t(controller.error)}
        </p>
      )}
      {device.connection === "connected" && !waiting && (
        <PhysicalSafetyNotice state={snapshot?.physicalSafety} />
      )}
      {usbBlocked(device) && !waiting && <UsbBlockedNotice />}
      <SafetyBlocked.Provider
        value={
          device.connection === "connected" &&
          !physicalAllowed(snapshot?.physicalSafety)
        }
      >
        {settings ? (
          <AstroSettings {...props} controller={controller} />
        ) : (
          <AstroControls
            controller={controller}
            blocked={usbBlocked(device)}
            visible={visible}
            onOpenEqualizer={props.onOpenEqualizer}
          />
        )}
      </SafetyBlocked.Provider>
      {snapshot?.source === "simulation" && (
        <p className="astro-demo astro-caption">{t("Demonstração")}</p>
      )}
    </div>
  );
}

type Controller = ReturnType<typeof useAstro>;

/** Os ajustes que dependem da base. O áudio do sistema continua livre. */
function HeadsetControls({
  blocked,
  children,
}: {
  blocked: boolean;
  children: ReactNode;
}) {
  const outer = useContext(SafetyBlocked);
  return (
    <SafetyBlocked.Provider value={outer || blocked}>
      {children}
    </SafetyBlocked.Provider>
  );
}

function AstroControls({
  controller,
  blocked,
  visible,
  onOpenEqualizer,
}: {
  controller: Controller;
  blocked: boolean;
  visible: boolean;
  onOpenEqualizer: () => void;
}) {
  const t = useText();
  const micId = useId();
  const micHelp = useId();
  const {
    snapshot,
    loading: waiting,
    apply,
    cancel,
    interactionRevision,
    settingsRevision,
    setAdjusting,
  } = controller;
  const save = snapshot?.settingsSave;
  // O motivo do ajuste travado já está ao lado do título do grupo.
  const locked = snapshot?.connecting || saveLocks(save);
  const route = (role: AudioRole) =>
    snapshot?.routes.find((item) => item.role === role);
  const game = route("game_playback");
  const chat = route("chat_playback");
  const mic = route("microphone");
  const audio = snapshot?.audioAvailability ?? "unknown";
  const sidetone = snapshot?.sidetoneAccess;
  const noiseGate = snapshot?.noiseGateAccess;
  const name = "Balanço Chat/Game";
  const balanceAllowed = !!(
    game?.access.canWrite &&
    chat?.access.canWrite &&
    snapshot?.balance !== null &&
    snapshot?.balance !== undefined
  );
  const headsetBalance = snapshot?.headsetBalance ?? null;
  // O outro lado está mudo no próprio headset: nada no computador o devolve.
  const balanceHeld =
    balanceAllowed &&
    headsetBalance !== null &&
    Math.abs(headsetBalance) >= 100;
  function setBalance(position: number) {
    return apply(
      "balance",
      (confirmed) => {
        const matches = (role: AudioRole, instance: number) =>
          confirmed.routes.some(
            (route) =>
              route.role === role &&
              route.instance === instance &&
              route.access.canWrite,
          );
        return game &&
          chat &&
          confirmed.balance !== null &&
          matches("game_playback", game.instance) &&
          matches("chat_playback", chat.instance)
          ? {
              kind: "balance",
              gameInstance: game.instance,
              chatInstance: chat.instance,
              position,
            }
          : null;
      },
      true,
    );
  }

  function gain(
    role: AudioRole,
    node: AstroAudioRoute | undefined,
    label: Text,
    help: Text,
  ) {
    return (
      <SliderControl
        waiting={waiting}
        key={role}
        interactionRevision={interactionRevision}
        onCancel={() => cancel(role)}
        label={label}
        help={help}
        value={node?.referencePercent ?? null}
        allowed={node?.access.canWrite ?? false}
        availability={
          node?.access.availability ??
          (audio === "available" ? "temporarily_unavailable" : audio)
        }
        continuous
        onCommit={(percent) =>
          apply(
            role,
            (confirmed) => {
              const current = confirmed.routes.find(
                (item) =>
                  item.role === role &&
                  item.instance === node?.instance &&
                  item.access.canWrite,
              );
              return current
                ? {
                    kind: "route_gain",
                    role,
                    instance: current.instance,
                    revision: current.revision,
                    percent,
                  }
                : null;
            },
            true,
          )
        }
      />
    );
  }
  return (
    <div className="astro-grid">
      <AstroCard title="Áudio">
        <p className="astro-caption">{t("Áudio do sistema")}</p>
        {gain(
          "game_playback",
          game,
          "Volume Game",
          "Ajusta a saída Game no sistema. A roda física é independente.",
        )}
        {gain(
          "chat_playback",
          chat,
          "Volume Chat",
          "Ajusta a saída Chat no sistema. A roda física é independente.",
        )}
        {snapshot?.source === "system" &&
          audio === "available" &&
          (!game || !chat || !mic) && (
            <p className="astro-capability">
              {t(
                "Se as rotas não aparecerem, reabra o Alloy após o áudio estar disponível.",
              )}
            </p>
          )}
        <hr />
        <BalanceControl
          waiting={waiting}
          interactionRevision={interactionRevision}
          onCancel={() => cancel("balance")}
          label={name}
          help="Atenua uma saída do sistema preservando a referência da outra."
          value={snapshot?.balance ?? null}
          allowed={balanceAllowed && !balanceHeld}
          locked={balanceHeld}
          held={balanceHeld}
          availability={
            game?.referencePercent != null &&
            chat?.referencePercent != null &&
            !balanceAllowed
              ? "not_implemented"
              : audio
          }
          onCommit={setBalance}
        />
        <div className="astro-row astro-caption">
          {balanceHeld ? (
            <span role="status">
              {t(
                headsetBalance > 0
                  ? "O Game está mudo no headset. Aperte Game no headset para trazê-lo de volta."
                  : "O Chat está mudo no headset. Aperte Chat no headset para trazê-lo de volta.",
              )}
            </span>
          ) : balanceAllowed && snapshot?.balance !== 0 ? (
            <button
              type="button"
              className="astro-choice alloy-button"
              onClick={() => void setBalance(0)}
            >
              {t("Centralizar")}
            </button>
          ) : (
            <span>
              {t(
                balanceAllowed && headsetBalance !== null
                  ? "Acompanha os botões do headset"
                  : "Balanço do sistema",
              )}
            </span>
          )}
        </div>
        {snapshot?.balanceResetExternal && (
          <p className="astro-capability" role="status">
            {t("Ajuste externo de volume desativou o balanço.")}
          </p>
        )}
      </AstroCard>
      <AstroCard title="Microfone">
        <p className="astro-caption">{t("Entrada do sistema")}</p>
        {gain(
          "microphone",
          mic,
          "Sensibilidade",
          "Ajusta o ganho da entrada no sistema operacional.",
        )}
        <div className="astro-row">
          <label htmlFor={micId}>{t("Silenciar microfone")}</label>
          {mic?.muted === undefined || mic.muted === null ? (
            <span
              id={micId}
              className="astro-switch-unavailable"
              role="img"
              aria-label={t("Indisponível")}
              aria-describedby={micHelp}
            >
              —
            </span>
          ) : (
            <Switch
              id={micId}
              describedBy={micHelp}
              checked={mic.muted}
              disabled={!mic.muteAccess.canWrite}
              onChange={(muted) => {
                void apply("mic_mute", (confirmed) => {
                  const source = confirmed.routes.find(
                    (item) =>
                      item.role === "microphone" &&
                      item.instance === mic?.instance &&
                      item.muteAccess.canWrite,
                  );
                  return source
                    ? {
                        kind: "mic_mute",
                        instance: source.instance,
                        revision: source.revision,
                        muted,
                      }
                    : null;
                });
              }}
            />
          )}
        </div>
        <span className="sr-only" id={micHelp}>
          {t("O braço do microfone pode silenciar o fone separadamente.")}
        </span>
        <hr />
        <AstroMeter
          waiting={waiting}
          key={`${snapshot?.id}:${snapshot?.generation}:${mic?.instance}:${visible}`}
          snapshot={snapshot}
          instance={mic?.instance}
          visible={visible}
        />
        <hr />
        <HeadsetControls blocked={blocked}>
          <SettingsSaveHeader
            title={<h3>{t("Ajustes do headset")}</h3>}
            label="Ajustes do headset"
            save={save}
            connecting={snapshot?.connecting}
            own={controlSettings}
            onSave={(settings) => void controller.saveSettings(settings)}
            onOpenEqualizer={onOpenEqualizer}
          />
          <SliderControl
            waiting={waiting}
            interactionRevision={settingsRevision}
            onAdjusting={setAdjusting}
            connecting={snapshot?.connecting}
            locked={locked}
            onCancel={() => cancel("sidetone")}
            label="Retorno de voz"
            value={snapshot?.sidetone?.active ?? lockedValue(save, "sidetone")}
            allowed={sidetone?.canWrite === true}
            availability={sidetone?.availability ?? "unknown"}
            firmwareUnvalidated={snapshot?.firmwareUnvalidated}
            onCommit={(percent) =>
              apply("sidetone", (confirmed) =>
                confirmed.sidetoneAccess.canWrite &&
                confirmed.hidGeneration === snapshot?.hidGeneration
                  ? { kind: "sidetone", percent }
                  : null,
              )
            }
          />
          <NoiseGateControl
            waiting={waiting}
            visible={visible}
            interactionRevision={settingsRevision}
            onAdjusting={setAdjusting}
            locked={locked}
            connecting={snapshot?.connecting}
            value={snapshot?.noiseGate?.active ?? null}
            disabled={!noiseGate?.canWrite}
            availability={noiseGate?.availability ?? "unknown"}
            firmwareUnvalidated={snapshot?.firmwareUnvalidated}
            onChange={(preset) => {
              void apply("noise_gate", (confirmed) =>
                confirmed.noiseGateAccess.canWrite &&
                confirmed.hidGeneration === snapshot?.hidGeneration
                  ? { kind: "noise_gate", preset }
                  : null,
              );
            }}
          />
        </HeadsetControls>
      </AstroCard>
    </div>
  );
}

export function DeviceInformation({ children }: { children: ReactNode }) {
  return <dl className="astro-details">{children}</dl>;
}

function AstroMeter({
  snapshot,
  instance,
  visible,
  waiting,
}: {
  waiting: boolean;
  snapshot: AstroSnapshot | null;
  instance: number | undefined;
  visible: boolean;
}) {
  const meter = useAstroMeter(snapshot, instance, visible);
  return (
    <LevelMeter
      frame={meter.frame}
      available={meter.available}
      waiting={waiting}
      onToggle={() => void meter.toggle()}
    />
  );
}

export function Field({
  title,
  children,
}: {
  title: Text;
  children: ReactNode;
}) {
  const t = useText();
  return (
    <div className="astro-row">
      <dt>{t(title)}</dt>
      <dd>{children}</dd>
    </div>
  );
}

function AstroSettings({
  controller,
  device,
  preferences,
  global,
  preferencesBusy,
  onBattery,
  onOpenEqualizer,
}: AstroProps & { controller: Controller }) {
  const t = useText();
  const {
    snapshot,
    loading: waiting,
    apply,
    cancel,
    settingsRevision,
    setAdjusting,
  } = controller;
  const save = snapshot?.settingsSave;
  // O motivo do ajuste travado já está ao lado do título do grupo.
  const locked = snapshot?.connecting || saveLocks(save);
  const preference = preferences?.battery ?? { mode: "global" as const };
  const allowed = personalizable(device, preferences);
  const state = snapshot?.headset ?? "unknown";
  const unavailable = waiting ? "—" : t("Indisponível");
  const unread = waiting ? "—" : t("Sem leitura");
  // Do modelo, pelo catálogo; o que muda por unidade vem do estado lido.
  const connection = modelEntry(device.model)?.connection;
  const alerts = snapshot?.alertsAccess;
  const battery = snapshot?.battery;
  const firmware = (value: FirmwareReading | null | undefined) =>
    value
      ? `${value.version}${value.freshness === "stale" ? ` (${t("Último valor")})` : ""}`
      : snapshot?.connecting
        ? "—"
        : unavailable;
  const base =
    device.connection === "connected"
      ? t("Conectada")
      : device.connection === "disconnected"
        ? t("Desconectada")
        : t("Desconhecida");
  return (
    <>
      <div className="astro-grid">
        <div className="astro-column">
          <AstroCard title="Identificação">
            <DeviceInformation>
              <Field title="Firmware do headset">
                {firmware(snapshot?.headsetFirmware)}
              </Field>
              <Field title="Firmware da base">
                {firmware(snapshot?.baseFirmware)}
              </Field>
              <Field title="Conexão">
                {device.connection === "connected" &&
                snapshot?.headset === "unknown" &&
                !snapshot.connecting
                  ? t("Apenas base")
                  : connection
                    ? t(connection)
                    : unavailable}
              </Field>
              <Field title="Porta USB">
                {snapshot?.usbPort ?? unavailable}
              </Field>
              <Field title="ID USB">{snapshot?.usbId ?? unavailable}</Field>
            </DeviceInformation>
          </AstroCard>
          <HeadsetControls blocked={usbBlocked(device)}>
            <AstroCard
              title="Preferências"
              header={(heading) => (
                <SettingsSaveHeader
                  title={heading}
                  label="Preferências"
                  save={save}
                  connecting={snapshot?.connecting}
                  own={preferenceSettings}
                  onSave={(settings) => void controller.saveSettings(settings)}
                  onOpenEqualizer={onOpenEqualizer}
                />
              )}
            >
              <SliderControl
                waiting={waiting}
                interactionRevision={settingsRevision}
                onAdjusting={setAdjusting}
                connecting={snapshot?.connecting}
                locked={locked}
                onCancel={() => cancel("alerts")}
                label="Volume dos alertas"
                help="Ajusta os alertas nativos do headset."
                value={snapshot?.alerts?.active ?? lockedValue(save, "alerts")}
                allowed={alerts?.canWrite === true}
                availability={alerts?.availability ?? "unknown"}
                firmwareUnvalidated={snapshot?.firmwareUnvalidated}
                onCommit={(percent) =>
                  apply("alerts", (confirmed) =>
                    confirmed.alertsAccess.canWrite &&
                    confirmed.hidGeneration === snapshot?.hidGeneration
                      ? { kind: "alerts", percent }
                      : null,
                  )
                }
              />
            </AstroCard>
          </HeadsetControls>
        </div>
        <AstroCard title="Bateria">
          <DeviceInformation>
            <Field title="Carga">
              <BatteryIndicator sample={battery ?? null} waiting={waiting} />
            </Field>
            <Field title="Carregamento">
              {battery?.freshness === "current"
                ? t(power[battery.power])
                : unread}
            </Field>
            <Field title="Leitura da bateria">
              {battery?.freshness === "current"
                ? t("Disponível")
                : battery
                  ? t("Último valor")
                  : unread}
            </Field>
          </DeviceInformation>
          <hr />
          <DeviceInformation>
            <Field title="Base">{base}</Field>
            <Field title="Headset">
              {waiting && device.connection !== "disconnected"
                ? "—"
                : t(
                    device.connection === "disconnected"
                      ? "Desconectado"
                      : snapshot?.connecting
                        ? "Conectando…"
                        : statuses[state],
                  )}
            </Field>
          </DeviceInformation>
          <hr />
          <BatteryPolicy
            preference={preference}
            allowed={allowed}
            busy={preferencesBusy}
            threshold={global?.batteryThreshold ?? 20}
            suspended={global?.alertBattery === false}
            onBattery={onBattery}
          />
        </AstroCard>
      </div>
    </>
  );
}

export function BatteryPolicy({
  preference,
  allowed,
  busy,
  threshold,
  suspended,
  onBattery,
}: {
  preference: BatteryPreference;
  allowed: boolean;
  busy: boolean;
  threshold: number;
  suspended: boolean;
  onBattery: (battery: BatteryPreference) => Promise<boolean>;
}) {
  const t = useText();
  const choiceId = useId();
  const limitId = useId();
  return (
    <>
      <div className="astro-row">
        <label htmlFor={choiceId} id={`${choiceId}-label`}>
          {t("Notificações de bateria")}
        </label>
        <Choice
          id={choiceId}
          labelId={`${choiceId}-label`}
          value={preference.mode}
          options={batteryPolicies}
          disabled={!allowed}
          busy={busy}
          onChange={(mode) => {
            if (mode === "custom") void onBattery({ mode, threshold });
            else if (mode === "global" || mode === "disabled")
              void onBattery({ mode });
          }}
        />
      </div>
      {preference.mode === "custom" && (
        <div className="astro-row">
          <label htmlFor={limitId} id={`${limitId}-label`}>
            {t("Limiar individual")}
          </label>
          <Select
            id={limitId}
            labelledBy={`${limitId}-label`}
            align="end"
            disabled={!allowed || busy}
            value={String(preference.threshold)}
            options={limits.map((limit) => ({
              value: String(limit),
              label: `${limit}%`,
            }))}
            onChange={(next) => {
              if (Number(next) !== preference.threshold)
                void onBattery({ mode: "custom", threshold: Number(next) });
            }}
          />
        </div>
      )}
      {suspended && (
        <p className="astro-capability">
          {t("Envio suspenso nas preferências globais.")}
        </p>
      )}
    </>
  );
}
