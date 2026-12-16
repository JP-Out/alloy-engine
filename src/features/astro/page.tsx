import { Pencil, Radio } from "lucide-react";
import { useId, type ReactNode, type RefObject } from "react";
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
import { useText, type Text } from "../../lib/i18n";
import { deviceVisuals } from "../home/device-card";
import { Select } from "../../components/ui/select";
import { Choice, Switch } from "../settings/controls";
import { DeviceName } from "../settings/device-name";
import { useAstro, useAstroMeter } from "./client";
import { PhysicalSafetyNotice } from "./safety";
import { physicalAllowed } from "./safety-state";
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
  onRename: (name: string | null) => Promise<boolean>;
  onBattery: (battery: BatteryPreference) => Promise<boolean>;
};

const statuses = {
  on: "Ligado · Fora da base",
  docked: "Na base",
  off: "Desligado",
  unknown: "Desconhecido",
} as const satisfies Record<string, Text>;
const power = {
  charging: "Carregando",
  discharging: "Descarregando",
  docked: "Na base",
  unknown: "Sem indicação",
} as const satisfies Record<string, Text>;
const batteryPolicies = {
  global: "Usar padrão global",
  custom: "Personalizar",
  disabled: "Desativar",
} as const satisfies Record<string, Text>;
const limits = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50] as const;

export function AstroPage(props: AstroProps) {
  const { settings, visible, device, heading } = props;
  const t = useText();
  const controller = useAstro(
    device.id,
    device.generation,
    visible ? (settings ? "settings" : "controls") : null,
  );
  const snapshot = controller.snapshot;
  const title = settings ? "Configurações" : "Controles";
  return (
    <div className="astro-page">
      {settings ? (
        <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
          {t(title)}
        </h1>
      ) : (
        <div className="astro-heading">
          <div>
            <p className="astro-eyebrow">
              {props.preferences?.customName ?? "ASTRO A50 Wireless"}
            </p>
            <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
              {t(title)}
            </h1>
            <p className="astro-caption">Gen 4 · PC/Xbox</p>
          </div>
          <div className="astro-heading-status">
            <span className="astro-battery astro-caption">
              <Radio size={16} aria-hidden />
              {t(statuses[snapshot?.headset ?? "unknown"])}
            </span>
            {snapshot?.battery && (
              <BatteryIndicator sample={snapshot.battery} />
            )}
          </div>
        </div>
      )}
      {device.connection !== "connected" && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      {controller.loading && (
        <p role="status" className="astro-feedback">
          {t("Carregando dados do headset…")}
        </p>
      )}
      {controller.error && (
        <p role="status" className="astro-feedback">
          {t(controller.error)}
        </p>
      )}
      {device.connection === "connected" && (
        <PhysicalSafetyNotice state={snapshot?.physicalSafety} />
      )}
      <SafetyBlocked.Provider
        value={
          device.connection === "connected" &&
          !physicalAllowed(snapshot?.physicalSafety)
        }
      >
        {settings ? (
          <AstroSettings {...props} controller={controller} />
        ) : (
          <AstroControls controller={controller} visible={visible} />
        )}
      </SafetyBlocked.Provider>
      {snapshot?.source === "simulation" && (
        <p className="astro-demo astro-caption">{t("Dados de demonstração")}</p>
      )}
    </div>
  );
}

type Controller = ReturnType<typeof useAstro>;

function AstroControls({
  controller,
  visible,
}: {
  controller: Controller;
  visible: boolean;
}) {
  const t = useText();
  const micId = useId();
  const micHelp = useId();
  const { snapshot, apply, cancel, interactionRevision } = controller;
  const route = (role: AudioRole) =>
    snapshot?.routes.find((item) => item.role === role);
  const game = route("game_playback");
  const chat = route("chat_playback");
  const mic = route("microphone");
  const audio = snapshot?.audioAvailability ?? "unknown";
  const sidetone = snapshot?.sidetoneAccess;
  const noiseGate = snapshot?.noiseGateAccess;
  const name = "Balanço Game/Chat";
  const balanceAllowed = !!(
    game?.access.canWrite &&
    chat?.access.canWrite &&
    snapshot?.balance !== null &&
    snapshot?.balance !== undefined
  );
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
          interactionRevision={interactionRevision}
          onCancel={() => cancel("balance")}
          label={name}
          help="Atenua uma saída do sistema preservando a referência da outra."
          value={snapshot?.balance ?? null}
          allowed={balanceAllowed}
          availability={
            (game?.referencePercent != null &&
              chat?.referencePercent != null &&
              !balanceAllowed) ||
            // Writable routes without a balance: the release keeps it out.
            (snapshot?.source === "system" &&
              game?.access.canWrite &&
              chat?.access.canWrite &&
              snapshot.balance === null)
              ? "not_implemented"
              : audio
          }
          onCommit={setBalance}
        />
        <div className="astro-row astro-caption">
          {balanceAllowed && snapshot?.balance !== 0 ? (
            <button
              type="button"
              className="astro-choice alloy-button"
              onClick={() => void setBalance(0)}
            >
              {t("Centralizar")}
            </button>
          ) : (
            <span>{t("Balanço do sistema")}</span>
          )}
          <span className="astro-badge">{t("Experimental")}</span>
        </div>
        {snapshot?.balanceResetExternal && (
          <p className="astro-capability" role="status">
            {t("Balanço desativado após ajuste externo de volume.")}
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
              aria-label={t("Não disponível")}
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
          key={`${snapshot?.id}:${snapshot?.generation}:${mic?.instance}:${visible}`}
          snapshot={snapshot}
          instance={mic?.instance}
          visible={visible}
        />
        <hr />
        <h3>{t("Ajustes do headset")}</h3>
        <SliderControl
          interactionRevision={interactionRevision}
          onCancel={() => cancel("sidetone")}
          label="Retorno de voz"
          value={snapshot?.sidetone?.active ?? null}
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
        {snapshot?.sidetone &&
          snapshot.sidetone.saved !== snapshot.sidetone.active && (
            <p className="astro-capability">
              {t("Valor salvo")} · {snapshot.sidetone.saved}%
            </p>
          )}
        <NoiseGateControl
          visible={visible}
          interactionRevision={interactionRevision}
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
        {snapshot?.noiseGate &&
          snapshot.noiseGate.saved !== snapshot.noiseGate.active && (
            <p className="astro-capability">
              {t("O modo ativo difere do modo salvo.")}
            </p>
          )}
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
}: {
  snapshot: AstroSnapshot | null;
  instance: number | undefined;
  visible: boolean;
}) {
  const meter = useAstroMeter(snapshot, instance, visible);
  return (
    <LevelMeter
      frame={meter.frame}
      available={meter.available}
      onToggle={() => void meter.toggle()}
    />
  );
}

function Field({ title, children }: { title: Text; children: ReactNode }) {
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
  originalName,
  preferences,
  global,
  preferencesBusy,
  preferencesError,
  onRename,
  onBattery,
}: AstroProps & { controller: Controller }) {
  const t = useText();
  const { snapshot, apply, cancel, interactionRevision } = controller;
  const preference = preferences?.battery ?? { mode: "global" as const };
  const state = snapshot?.headset ?? "unknown";
  const unavailable = t("Não disponível");
  const alerts = snapshot?.alertsAccess;
  const battery = snapshot?.battery;
  const firmware = (value: FirmwareReading | null | undefined) =>
    value
      ? `${value.version}${value.freshness === "stale" ? ` · ${t("Último valor")}` : ""}`
      : unavailable;
  const base =
    device.connection === "connected"
      ? t("Conectada · Modo PC")
      : device.connection === "disconnected"
        ? t("Desconectado")
        : t("Conexão desconhecida");
  return (
    <>
      <header className="astro-device">
        <img
          src={deviceVisuals.astro_a50_gen4_pc_xbox.source}
          width={125}
          height={125}
          alt=""
        />
        {device.persistentIdentity ? (
          <DeviceName
            original={originalName}
            custom={preferences?.customName}
            busy={preferencesBusy}
            error={preferencesError}
            onSave={onRename}
          />
        ) : (
          <div className="device-local-name">
            <span>{device.displayName}</span>
            <button
              type="button"
              className="size-9 alloy-button"
              disabled
              aria-label={t("Editar nome")}
            >
              <Pencil size={18} aria-hidden />
            </button>
          </div>
        )}
        <p>ASTRO Gaming · Gen 4 · PC/Xbox</p>
        <p className="astro-caption">Headset A00085 · Base A00087</p>
        {!device.persistentIdentity && (
          <p className="astro-capability">
            {t("A unidade não possui identidade persistente verificável.")}
          </p>
        )}
      </header>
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
                {t("USB na base · Rádio no headset")}
              </Field>
              <Field title="Porta USB">
                {snapshot?.usbPort ?? unavailable}
              </Field>
              <Field title="ID USB">9886:002c</Field>
              <Field title="Número de série do headset">{unavailable}</Field>
            </DeviceInformation>
          </AstroCard>
          <AstroCard title="Preferências">
            <SliderControl
              interactionRevision={interactionRevision}
              onCancel={() => cancel("alerts")}
              label="Volume dos alertas"
              help="Ajusta os alertas nativos do headset."
              value={snapshot?.alerts?.active ?? null}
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
            {snapshot?.alerts &&
              snapshot.alerts.saved !== snapshot.alerts.active && (
                <p className="astro-capability">
                  {t("Valor salvo")} · {snapshot.alerts.saved}%
                </p>
              )}
          </AstroCard>
        </div>
        <AstroCard title="Bateria">
          <DeviceInformation>
            <Field title="Carga">
              <BatteryIndicator sample={battery ?? null} />
            </Field>
            <Field title="Carregamento">
              {battery?.freshness === "current"
                ? t(power[battery.power])
                : unavailable}
            </Field>
            <Field title="Leitura da bateria">
              {battery?.freshness === "current"
                ? t("Disponível")
                : battery
                  ? t("Último valor")
                  : unavailable}
            </Field>
          </DeviceInformation>
          <hr />
          <DeviceInformation>
            <Field title="Base">{base}</Field>
            <Field title="Headset">{t(statuses[state])}</Field>
          </DeviceInformation>
          <hr />
          <BatteryPolicy
            preference={preference}
            allowed={device.persistentIdentity}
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

function BatteryPolicy({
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
      {!allowed ? (
        <p className="astro-capability">
          {t("As preferências individuais exigem uma identidade verificável.")}
        </p>
      ) : (
        suspended && (
          <p className="astro-capability">
            {t("O envio está suspenso pela preferência global.")}
          </p>
        )
      )}
    </>
  );
}
