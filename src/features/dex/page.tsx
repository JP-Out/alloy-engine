import {
  Check,
  ChevronDown,
  CircleAlert,
  HardDrive,
  LoaderCircle,
  Radio,
  Unlink,
} from "lucide-react";
import {
  useContext,
  useId,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { UsbIcon } from "../../components/icons/usb";
import { Button } from "../../components/ui/button";
import { Select } from "../../components/ui/select";
import type {
  DeviceSnapshot,
  DexIntent,
  DexSettings,
  DexSnapshot,
} from "../../lib/contracts";
import { LocaleContext, useText, type Text } from "../../lib/i18n";
import { PageMotion, WaitNotice } from "../../lib/wait";
import { AstroCard, BatteryIndicator, Help } from "../astro/controls";
import { DeviceHeader, DeviceHeaderItem } from "../navigation/device-header";
import { useDex } from "./client";
import { DpiSlider } from "./controls";
import { DexSettingsView, type DexPreferences } from "./settings";
import {
  dpiText,
  dpiValues,
  mouseState,
  saveView,
  type MouseState,
  type SaveView,
} from "./model";

const stateText = {
  connected: "Conectado",
  disconnected: "Desconectado",
  unanswered: "Sem resposta",
} as const satisfies Record<MouseState, Text>;

/** Controles (REF-050) e Configurações (REF-048) do mouse Logitech DEX. */
export function DexPage({
  settings: settingsView,
  device,
  visible,
  heading,
  ...preferences
}: DexPreferences & {
  settings: boolean;
  device: DeviceSnapshot;
  visible: boolean;
  heading: RefObject<HTMLHeadingElement | null>;
}) {
  const t = useText();
  const connected = device.connection !== "disconnected";
  const { snapshot, waiting, saved, apply, save } = useDex(
    device.id,
    device.generation,
    visible && connected,
  );
  const current = connected ? snapshot : null;
  const state = mouseState(device, current);
  const root = useRef<HTMLDivElement>(null);
  if (settingsView)
    return (
      <DexSettingsView
        {...preferences}
        device={device}
        heading={heading}
        snapshot={current}
        state={state}
        waiting={waiting}
      />
    );
  const wired = current?.link
    ? current.link === "cable"
    : device.transport === "usb";
  const Icon = state !== "connected" ? Unlink : wired ? UsbIcon : Radio;
  const settings = current?.settings ?? null;
  const locked =
    !settings ||
    !current?.adjustable ||
    current.save === "saving" ||
    current.save === "unconfirmed";
  const lowBattery = current?.save === "low_battery";
  return (
    <div ref={root} className="astro-page dex-page">
      <PageMotion
        root={root}
        waiting={waiting}
        notices={`${state === "disconnected"}|${current?.changeFailed}|${lowBattery}`}
      />
      <DeviceHeader heading={heading} title="Controles">
        <WaitNotice waiting={waiting} />
        <DeviceHeaderItem>
          <Icon size={16} aria-hidden />
          {t(stateText[state])}
        </DeviceHeaderItem>
        {current?.battery && <BatteryIndicator sample={current.battery} />}
      </DeviceHeader>
      {state === "disconnected" && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      {current?.changeFailed && (
        <p role="status" className="astro-feedback">
          {t("A alteração não foi aplicada.")}
        </p>
      )}
      <div className="astro-grid">
        <Sensitivity
          snapshot={current}
          settings={settings}
          locked={locked}
          apply={apply}
        />
        <Sensor
          lods={current?.lods ?? []}
          waiting={waiting}
          settings={settings}
          locked={locked}
          apply={apply}
        />
      </div>
      <Memory
        waiting={waiting}
        settings={settings}
        locked={locked}
        view={saveView(current, saved)}
        lowBattery={lowBattery}
        onSelect={(level) => void apply({ kind: "select_level", level })}
        onSave={() => void save()}
      />
      {current?.source === "simulation" && (
        <p className="astro-demo astro-caption">{t("Demonstração")}</p>
      )}
    </div>
  );
}

type CardProps = {
  settings: DexSettings | null;
  locked: boolean;
  apply: (intent: DexIntent) => Promise<void>;
};

function Sensitivity({
  snapshot,
  settings,
  locked,
  apply,
}: CardProps & { snapshot: DexSnapshot | null }) {
  const t = useText();
  const panel = useId();
  const [open, setOpen] = useState(false);
  const ranges = snapshot?.dpi;
  const values = useMemo(() => dpiValues(ranges ?? []), [ranges]);
  const selected = settings?.selected ?? 0;
  const level = settings?.levels[selected];
  const slider = (
    label: Text,
    value: number | undefined,
    axes: (value: number) => { x: number; y: number },
    rest?: { other?: number; disabled?: boolean },
  ) => (
    <DpiSlider
      // Outro nível descarta um gesto em curso no anterior.
      key={`${label}:${selected}`}
      label={label}
      value={value ?? null}
      other={rest?.other}
      values={values}
      disabled={locked || rest?.disabled === true}
      onCommit={(next) =>
        apply({ kind: "dpi", level: selected, ...axes(next) })
      }
    />
  );
  return (
    <AstroCard title="Sensibilidade">
      {slider("DPI", level?.x, (next) => ({ x: next, y: next }), {
        other: level?.y,
        disabled: open,
      })}
      <hr />
      <div className="dex-advanced">
        <button
          type="button"
          className="dex-advanced-toggle alloy-button"
          aria-expanded={open}
          aria-controls={open ? panel : undefined}
          onClick={() => setOpen(!open)}
        >
          {t("Ajuste avançado de DPI")}
          <ChevronDown
            size={18}
            aria-hidden
            className="vata-chevron"
            data-open={open}
          />
        </button>
        {open && (
          <div id={panel} className="dex-advanced-panel">
            {slider("DPI X", level?.x, (x) => ({ x, y: level?.y ?? x }))}
            {slider("DPI Y", level?.y, (y) => ({ x: level?.x ?? y, y }))}
          </div>
        )}
      </div>
    </AstroCard>
  );
}

function Sensor({
  lods,
  waiting,
  settings,
  locked,
  apply,
}: CardProps & { lods: readonly number[]; waiting: boolean }) {
  const format = new Intl.NumberFormat(useContext(LocaleContext));
  const selected = settings?.selected ?? 0;
  const lod = settings?.levels[selected]?.lod;
  return (
    <AstroCard title="Sensor" className="dex-sensor">
      <Choice
        waiting={waiting}
        label="LOD"
        help="Altura em que o sensor desliga. Vale para o nível selecionado."
        value={lod}
        values={lods}
        text={String}
        disabled={locked}
        onChange={(next) =>
          void apply({ kind: "lod", level: selected, lod: next })
        }
      />
      <hr />
      <Choice
        waiting={waiting}
        label="Taxa de relatórios"
        help="Até 8.000 Hz pelo receptor."
        value={settings?.rate}
        values={settings?.rates ?? []}
        text={(rate) => `${format.format(rate)} Hz`}
        disabled={locked}
        onChange={(hz) => void apply({ kind: "rate", hz })}
      />
    </AstroCard>
  );
}

function Choice({
  waiting,
  label,
  help,
  value,
  values,
  text,
  disabled,
  onChange,
}: {
  waiting: boolean;
  label: Text;
  help: Text;
  value: number | undefined;
  values: readonly number[];
  text: (value: number) => string;
  disabled: boolean;
  onChange: (value: number) => void;
}) {
  const t = useText();
  return (
    <div className="astro-row">
      <span className="astro-label">
        {t(label)}
        <Help label={label} text={help} />
      </span>
      <Select
        className="dex-select"
        label={t(label)}
        value={value === undefined ? null : String(value)}
        options={values.map((item) => ({
          value: String(item),
          label: text(item),
        }))}
        emptyText={waiting ? "—" : t("Indisponível")}
        align="end"
        disabled={disabled}
        onChange={(next) => {
          if (Number(next) !== value) onChange(Number(next));
        }}
      />
    </div>
  );
}

const saveStates = {
  unsaved: ["Não gravado", <span key="dot" className="eq-unsaved-dot" />],
  saving: [
    "Gravando…",
    <LoaderCircle key="icon" size={14} className="eq-saving" />,
  ],
  saved: ["Gravado", <Check key="icon" size={14} />],
  failed: ["Falha na gravação", <CircleAlert key="icon" size={14} />],
  unconfirmed: [
    "Gravação não confirmada",
    <CircleAlert key="icon" size={14} />,
  ],
} as const satisfies Record<
  NonNullable<SaveView["state"]>,
  readonly [Text, ReactNode]
>;

function Memory({
  waiting,
  settings,
  locked,
  view,
  lowBattery,
  onSelect,
  onSave,
}: {
  waiting: boolean;
  settings: DexSettings | null;
  locked: boolean;
  view: SaveView;
  /** REF-092: a última gravação foi recusada pela carga do mouse. */
  lowBattery: boolean;
  onSelect: (level: number) => void;
  onSave: () => void;
}) {
  const t = useText();
  const id = useId();
  const root = useRef<HTMLElement>(null);
  const format = new Intl.NumberFormat(useContext(LocaleContext));
  const [stateLabel, stateIcon] = view.state
    ? saveStates[view.state]
    : [null, null];
  const blocked = view.blocked ? t(view.blocked) : undefined;
  return (
    <section
      ref={root}
      className="eq-panel eq-memory"
      aria-labelledby={`${id}-title`}
      aria-busy={view.state === "saving"}
    >
      <PageMotion root={root} notices={String(lowBattery)} />
      <div className="eq-toolbar">
        <h2 id={`${id}-title`} className="text-device font-semibold">
          {t("Memória do mouse")}
        </h2>
        <div className="dex-memory-actions">
          <span
            className="dex-save-state"
            data-state={view.state}
            role="status"
          >
            {stateLabel && (
              <>
                <span aria-hidden className="inline-flex">
                  {stateIcon}
                </span>
                {t(stateLabel)}
              </>
            )}
          </span>
          <Button
            className="eq-save"
            disabled={!view.allowed}
            data-tooltip={blocked}
            aria-describedby={blocked && `${id}-blocked`}
            onClick={onSave}
          >
            <HardDrive size={20} aria-hidden />
            {t("Gravar no mouse")}
          </Button>
          {blocked && (
            <span className="sr-only" id={`${id}-blocked`}>
              {blocked}
            </span>
          )}
        </div>
      </div>
      {lowBattery && (
        <p role="alert" className="eq-save-failure">
          <CircleAlert size={16} aria-hidden />
          <span>
            {t(
              "Bateria baixa para gravar. Nada foi gravado. Carregue o mouse e tente de novo.",
            )}
          </span>
        </p>
      )}
      <div className="eq-slot-list dex-levels">
        {Array.from({ length: settings?.levels.length ?? 5 }, (_, index) => {
          const level = settings?.levels[index];
          const selected = settings?.selected === index;
          return (
            <div key={index} className="eq-slot" data-selected={selected}>
              <button
                type="button"
                className="eq-slot-open"
                disabled={!level}
                // Sem `disabled`, o foco continua no nível durante a gravação.
                aria-disabled={(level && locked) || undefined}
                aria-pressed={level && selected}
                onClick={() => {
                  if (!locked && !selected) onSelect(index);
                }}
              >
                <strong>{`0${index + 1}`}</strong>
                <span className="eq-slot-text">
                  <span className="eq-slot-name">
                    {level
                      ? dpiText(level.x, level.y, format)
                      : waiting
                        ? "—"
                        : t("Indisponível")}
                  </span>
                  {(index === 0 || level?.pending) && (
                    <span className="eq-slot-state">
                      {index === 0 && <span>{t("Ao ligar")}</span>}
                      {level?.pending && (
                        <span data-unsaved>
                          <span className="eq-unsaved-dot" aria-hidden="true" />
                          {t("Não gravado")}
                        </span>
                      )}
                    </span>
                  )}
                </span>
              </button>
            </div>
          );
        })}
      </div>
    </section>
  );
}
