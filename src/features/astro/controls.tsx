import {
  Battery,
  BatteryCharging,
  CircleHelp,
  House,
  Moon,
  Radio,
  Trophy,
  type LucideIcon,
} from "lucide-react";
import {
  createContext,
  useContext,
  useLayoutEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import {
  type AstroBattery,
  type AstroMeterFrame,
  type Availability,
  type NoiseGate,
} from "../../lib/contracts";
import { Select } from "../../components/ui/select";
import { Switch } from "../settings/controls";
import { LocaleContext, useText, type Text } from "../../lib/i18n";
import { follow } from "../../lib/motion";
import { rangeKeys, useRangeGesture } from "../../lib/range-gesture";

const reason: Partial<Record<Availability, Text>> = {
  disconnected: "Dispositivo indisponível.",
  permission_denied: "Sem permissão para acessar o dispositivo.",
  inconclusive_identity: "Conexão não identificada.",
  not_implemented: "Operação em validação.",
  temporarily_unavailable: "Indisponível nesta sessão.",
  communication_failure: "Falha ao ler o dispositivo.",
};

/** True while the shared physical safety keeps every physical control closed.
 * The notice above the controls explains why; each control names the cause. */
export const SafetyBlocked = createContext(false);

export function CapabilityState({
  availability,
  pendingGate,
  firmwareUnvalidated,
}: {
  availability: Availability;
  pendingGate?: boolean;
  /** The release grants the operation, but not on this firmware. */
  firmwareUnvalidated?: boolean;
}) {
  const t = useText();
  const blocked = useContext(SafetyBlocked);
  return (
    <p className="astro-capability">
      {t(
        blocked
          ? "Operação bloqueada por segurança."
          : firmwareUnvalidated
            ? "Firmware não validado para esta operação."
            : pendingGate
              ? "Operação em validação."
              : (reason[availability] ?? "Indisponível nesta sessão."),
      )}
    </p>
  );
}

export function Help({
  label,
  text,
  Icon = CircleHelp,
}: {
  label: Text;
  text: Text;
  Icon?: LucideIcon;
}) {
  const t = useText();
  const detail = useId();
  return (
    <span className="astro-help">
      <button
        type="button"
        aria-label={t(label)}
        aria-describedby={detail}
        data-tooltip={t(text)}
        data-tooltip-toggle
      >
        <Icon aria-hidden size={16} />
      </button>
      <span className="sr-only" id={detail}>
        {t(text)}
      </span>
    </span>
  );
}

export function AstroCard({
  title,
  children,
  className = "",
  header = (heading) => heading,
}: {
  title: Text;
  children: ReactNode;
  /** O que acompanha o título, na mesma linha. */
  header?: (heading: ReactNode) => ReactNode;
  className?: string;
}) {
  const id = useId();
  const t = useText();
  return (
    <section className={`astro-card ${className}`} aria-labelledby={id}>
      {header(
        <h2 className="text-section font-semibold" id={id}>
          {t(title)}
        </h2>,
      )}
      {children}
    </section>
  );
}

type SliderProps = {
  label: Text;
  help?: Text;
  value: number | null;
  allowed: boolean;
  availability: Availability;
  firmwareUnvalidated?: boolean;
  continuous?: boolean;
  balance?: boolean;
  interactionRevision: number;
  onCommit: (value: number) => Promise<boolean>;
  onCancel: () => void;
  /** O ajuste está travado e o motivo já está à vista em outro lugar. */
  locked?: boolean;
  /** Travado na posição do aparelho, sem parecer desabilitado (REF-088). */
  held?: boolean;
  /** À espera da primeira leitura (REF-064). */
  connecting?: boolean;
  /** À espera da leitura (REF-086): "—", sem dizer que está indisponível. */
  waiting?: boolean;
  /** Começo e fim de um gesto, mesmo sem mudança de valor. */
  onAdjusting?: (adjusting: boolean) => void;
};

export function SliderControl({
  label,
  help,
  value,
  allowed,
  availability,
  firmwareUnvalidated,
  onCommit,
  onCancel,
  interactionRevision,
  continuous = false,
  balance = false,
  locked = false,
  held = false,
  connecting,
  waiting = false,
  onAdjusting,
}: SliderProps) {
  const t = useText();
  const id = useId();
  const [draft, setDraft] = useState<{
    value: number;
    revision: number;
  } | null>(null);
  const gesture = useRef(false);
  // Esc descarta o gesto em curso; o restante dele é ignorado (REF-004).
  const range = useRangeGesture();
  const heldKey = useRef<string | null>(null);
  const draftValue = useRef<number | null>(null);
  const serial = useRef(0);
  const pending = useRef<number | null>(null);
  const track = useRef<HTMLDivElement>(null);
  const output = useRef<HTMLOutputElement>(null);
  const before = useRef<number | null>(null);
  const locale = useContext(LocaleContext);
  const format = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
  const min = balance ? -100 : 0;
  const visual = draft?.revision === interactionRevision ? draft.value : value;
  const handle = visual === null ? min : Math.min(100, Math.max(min, visual));
  const position = ((handle - min) / (100 - min)) * 100;
  const percent =
    visual === null
      ? "—"
      : balance
        ? `${format.format((100 - visual) / 2)} / ${format.format((100 + visual) / 2)}`
        : `${format.format(visual)}%`;

  useLayoutEffect(() => {
    return () => {
      gesture.current = false;
      heldKey.current = null;
      draftValue.current = null;
      pending.current = null;
    };
  }, [interactionRevision]);

  // O que a pessoa arrasta já está sob o cursor; o que veio de fora desliza.
  const still = visual === null || visual !== value ? null : position;
  useLayoutEffect(() => {
    const old = before.current;
    before.current = still;
    if (!balance || old === null || still === null || old === still) return;
    const rail = track.current?.querySelector(".astro-rail");
    const handle = track.current?.querySelector("input");
    if (!rail || !handle) return;
    follow(
      handle,
      rail.querySelectorAll(".astro-half > span"),
      output.current,
      ((old - still) / 100) * rail.clientWidth,
    );
  }, [balance, still]);

  function clearDraft() {
    draftValue.current = null;
    setDraft(null);
  }

  async function queue(next: number) {
    const request = ++serial.current;
    pending.current = request;
    await onCommit(next);
    if (pending.current !== request) return;
    pending.current = null;
    if (!gesture.current) clearDraft();
  }

  function finish() {
    if (!gesture.current) return;
    gesture.current = false;
    onAdjusting?.(false);
    if (!continuous && draftValue.current !== null) {
      void queue(draftValue.current);
    } else if (pending.current === null) {
      clearDraft();
    }
  }

  function blur() {
    const unfinished = gesture.current;
    gesture.current = false;
    onAdjusting?.(false);
    heldKey.current = null;
    if (pending.current === null || (!continuous && unfinished)) clearDraft();
  }

  function cancel() {
    gesture.current = false;
    onAdjusting?.(false);
    heldKey.current = null;
    pending.current = null;
    clearDraft();
    onCancel();
  }

  return (
    <div className="astro-slider" data-connecting={connecting || undefined}>
      <div className="astro-row">
        <span className="astro-label">
          <label htmlFor={id}>{t(label)}</label>
          {help && <Help label={label} text={help} />}
        </span>
        <output ref={output} className="astro-value" htmlFor={id}>
          {percent}
        </output>
      </div>
      <div
        ref={track}
        className="astro-slider-track"
        data-family={balance ? "balance" : "audio"}
        data-value={visual !== null}
        data-held={held || undefined}
        style={
          {
            "--position": `${position}%`,
            "--fill-start": "0%",
            "--fill-width": `${position}%`,
          } as CSSProperties
        }
      >
        <span aria-hidden className="astro-rail">
          {balance ? (
            <>
              <span className="astro-half">
                <span />
              </span>
              <span className="astro-half">
                <span />
              </span>
            </>
          ) : (
            <span />
          )}
        </span>
        <input
          id={id}
          type="range"
          min={min}
          max={100}
          step={1}
          value={handle}
          aria-valuetext={percent}
          disabled={!allowed}
          onPointerDown={(event) => {
            if (!range.down(event)) {
              gesture.current = true;
              onAdjusting?.(true);
            }
          }}
          onPointerUp={() => {
            if (!range.ignoring) finish();
          }}
          onPointerCancel={cancel}
          onBlur={() => {
            range.blur();
            blur();
          }}
          onKeyDown={(event) => {
            if (
              range.escape(event, () => {
                if (
                  !gesture.current &&
                  draftValue.current === null &&
                  pending.current === null
                )
                  return false;
                cancel();
                return true;
              }) ||
              event.key === "Escape"
            )
              return;
            if (range.down(event)) {
              if (rangeKeys.has(event.key)) event.preventDefault();
            } else if (rangeKeys.has(event.key)) {
              if (event.repeat && heldKey.current !== event.key) {
                event.preventDefault();
                return;
              }
              heldKey.current = event.key;
              if (!continuous) {
                gesture.current = true;
                onAdjusting?.(true);
              }
            }
          }}
          onKeyUp={(event) => {
            if (range.up(event)) return;
            if (event.key !== heldKey.current) return;
            heldKey.current = null;
            finish();
          }}
          onChange={(event) => {
            if (range.ignoring) return;
            const next = event.currentTarget.valueAsNumber;
            draftValue.current = next;
            setDraft({ value: next, revision: interactionRevision });
            if (continuous || !gesture.current) void queue(next);
          }}
        />
      </div>
      <div className="astro-scale" aria-hidden>
        <span>{balance ? "Chat" : "0%"}</span>
        {balance && <span>{t("Equilíbrio")}</span>}
        <span>{balance ? "Game" : "100%"}</span>
      </div>
      {value !== null && !balance && value > 100 && (
        <p className="astro-capability">{t("Ganho externo acima de 100%.")}</p>
      )}
      {!allowed && !locked && !waiting && (
        <CapabilityState
          availability={availability}
          firmwareUnvalidated={firmwareUnvalidated}
          pendingGate={value !== null && availability === "available"}
        />
      )}
    </div>
  );
}

/**
 * Chat à esquerda e Game à direita (REF-071). A posição do backend tem o sentido
 * oposto (−100 é só Game); a troca de sinal acontece só aqui.
 */
export const BalanceControl = ({
  value,
  onCommit,
  ...props
}: Omit<SliderProps, "balance" | "continuous">) => (
  <SliderControl
    {...props}
    value={value === null ? null : 0 - value}
    onCommit={(position) => onCommit(0 - position)}
    balance
    continuous
  />
);

export function LevelMeter({
  frame,
  available,
  waiting = false,
  onToggle,
}: {
  frame: AstroMeterFrame;
  available: boolean;
  waiting?: boolean;
  onToggle: () => void;
}) {
  const t = useText();
  const id = useId();
  const level = frame.state === "level" ? frame : null;
  const active = frame.state === "waiting" || frame.state === "level";
  // Desligar continua possível enquanto o microfone não responde.
  const usable = active || available;
  const status = active
    ? level
      ? "O medidor está usando o microfone."
      : "Aguardando o microfone…"
    : !waiting && (!usable || frame.state === "unavailable")
      ? "Medição indisponível"
      : null;
  const lit = level ? Math.ceil((level.dbfs + 60) / 3) : 0;
  return (
    <div className="astro-meter">
      <div className="astro-row">
        <label id={id} htmlFor={`${id}-switch`}>
          {t("Nível de entrada")}
        </label>
        <Switch
          id={`${id}-switch`}
          label={t("Medir nível de entrada")}
          describedBy={`${id}-status`}
          checked={active}
          disabled={!usable}
          onChange={onToggle}
        />
      </div>
      <div
        className="astro-level"
        role={level ? "meter" : undefined}
        aria-hidden={level ? undefined : true}
        aria-labelledby={level ? id : undefined}
        aria-valuemin={level ? -60 : undefined}
        aria-valuemax={level ? 0 : undefined}
        aria-valuenow={level?.dbfs}
        aria-valuetext={
          level
            ? `${level.dbfs.toFixed(1)} dBFS${level.clipped ? ` · ${t("Pico em saturação")}` : ""}`
            : undefined
        }
      >
        {Array.from({ length: 20 }, (_, index) => (
          <span
            key={index}
            data-lit={index < lit || undefined}
            data-clip={(level?.clipped && index === 19) || undefined}
          />
        ))}
      </div>
      <div className="astro-scale" aria-hidden>
        <span>−60 dBFS</span>
        <span>0 dBFS</span>
      </div>
      <span
        className="astro-caption astro-meter-status"
        id={`${id}-status`}
        role="status"
      >
        {status && t(status)}
      </span>
    </div>
  );
}

export function BatteryIndicator({
  sample,
  waiting = false,
}: {
  sample: AstroBattery | null;
  waiting?: boolean;
}) {
  const t = useText();
  const locale = useContext(LocaleContext);
  const Icon =
    sample?.freshness === "current" && sample.power === "charging"
      ? BatteryCharging
      : Battery;
  if (!sample) return <span>{waiting ? "—" : t("Sem leitura")}</span>;
  const historical = sample.freshness !== "current";
  return (
    <span className="astro-battery">
      <Icon
        size={16}
        aria-hidden
        className={historical ? "text-muted" : undefined}
      />
      <span>{sample.percent}%</span>
      {historical && (
        <span className="astro-caption">
          {t("Leitura:")}{" "}
          {new Date(sample.observedAtMs).toLocaleTimeString(locale, {
            hour: "2-digit",
            minute: "2-digit",
            hourCycle: "h23",
          })}
        </span>
      )}
    </span>
  );
}

const modes = {
  streaming: ["Transmissão", Radio],
  night: ["Noturno", Moon],
  home: ["Casa", House],
  tournament: ["Torneio", Trophy],
} as const;
const gateModes = Object.keys(modes) as NoiseGate[];

export function NoiseGateControl({
  value,
  disabled,
  onChange,
  availability,
  firmwareUnvalidated,
  visible,
  interactionRevision,
  connecting,
  waiting = false,
  locked,
  onAdjusting,
}: {
  value: NoiseGate | null;
  disabled: boolean;
  onChange: (preset: NoiseGate) => void;
  availability: Availability;
  firmwareUnvalidated?: boolean;
  visible: boolean;
  interactionRevision: number;
  /** À espera da primeira leitura: sem valor ainda, e não indisponível. */
  connecting?: boolean;
  waiting?: boolean;
  locked?: boolean;
  onAdjusting?: (adjusting: boolean) => void;
}) {
  const t = useText();
  const [openFor, setOpenFor] = useState<number | null>(null);
  return (
    <>
      <div className="astro-row" data-connecting={connecting || undefined}>
        <span className="astro-label">
          Noise Gate{" "}
          <Help
            label="Noise Gate"
            text="Reduz a captação de ruídos entre as falas."
          />
        </span>
        <Select
          label="Noise Gate"
          value={value}
          options={gateModes.map((mode) => ({
            value: mode,
            label: t(modes[mode][0]),
            icon: modes[mode][1],
          }))}
          emptyText={connecting || waiting ? "—" : t("Indisponível")}
          showIcon
          align="end"
          disabled={disabled}
          open={visible && openFor === interactionRevision}
          onOpenChange={(open) => {
            setOpenFor(open ? interactionRevision : null);
            onAdjusting?.(open);
          }}
          restoreFocus={visible}
          onChange={onChange}
        />
      </div>
      {disabled && !locked && !waiting && (
        <CapabilityState
          availability={availability}
          firmwareUnvalidated={firmwareUnvalidated}
          pendingGate={value !== null && availability === "available"}
        />
      )}
    </>
  );
}
