import * as Popover from "@radix-ui/react-popover";
import {
  Battery,
  BatteryCharging,
  Check,
  ChevronDown,
  CircleHelp,
  House,
  Moon,
  Radio,
  Trophy,
} from "lucide-react";
import {
  createContext,
  useContext,
  useEffect,
  useLayoutEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import {
  type AstroBattery,
  type AstroMeterFrame,
  type Availability,
  type NoiseGate,
} from "../../lib/contracts";
import { LocaleContext, useText, type Text } from "../../lib/i18n";
import { escapeReturns } from "../navigation/escape";
import { rangeKeys, useRangeGesture } from "../../lib/range-gesture";

const reason: Partial<Record<Availability, Text>> = {
  disconnected: "Dispositivo indisponível.",
  permission_denied: "Sem permissão para acessar o dispositivo.",
  inconclusive_identity: "A identidade da conexão ainda não foi confirmada.",
  not_implemented: "A operação ainda aguarda validação.",
  temporarily_unavailable: "Indisponível nesta sessão.",
  communication_failure: "A leitura do dispositivo falhou.",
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
          ? "Bloqueado pela segurança física."
          : firmwareUnvalidated
            ? "Firmware não validado para esta operação."
            : pendingGate
              ? "A operação ainda aguarda validação."
              : (reason[availability] ?? "Indisponível nesta sessão."),
      )}
    </p>
  );
}

export function Help({ label, text }: { label: Text; text: Text }) {
  const t = useText();
  const detail = useId();
  const [dismissed, setDismissed] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const visible = (hovered || focused) && !dismissed;
  useEffect(() => {
    if (!visible) return;
    // A dica visível (por foco ou mouse) fecha com Esc antes da navegação
    // global, sem mover o foco atual.
    function dismiss(event: globalThis.KeyboardEvent) {
      if (!escapeReturns(event, document)) return;
      event.preventDefault();
      setDismissed(true);
    }
    document.addEventListener("keydown", dismiss);
    return () => document.removeEventListener("keydown", dismiss);
  }, [visible]);
  return (
    <span
      className="astro-help"
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
    >
      <button
        type="button"
        aria-label={t(label)}
        aria-describedby={detail}
        onFocus={() => {
          setFocused(true);
          setDismissed(false);
        }}
        onBlur={() => setFocused(false)}
        onPointerEnter={() => setDismissed(false)}
      >
        <CircleHelp aria-hidden size={16} />
      </button>
      <span role="tooltip" id={detail} data-dismissed={dismissed}>
        {t(text)}
      </span>
    </span>
  );
}

export function AstroCard({
  title,
  children,
  className = "",
}: {
  title: Text;
  children: ReactNode;
  className?: string;
}) {
  const id = useId();
  const t = useText();
  return (
    <section className={`astro-card ${className}`} aria-labelledby={id}>
      <h2 className="text-section font-semibold" id={id}>
        {t(title)}
      </h2>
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
    if (!continuous && draftValue.current !== null) {
      void queue(draftValue.current);
    } else if (pending.current === null) {
      clearDraft();
    }
  }

  function blur() {
    const unfinished = gesture.current;
    gesture.current = false;
    heldKey.current = null;
    if (pending.current === null || (!continuous && unfinished)) clearDraft();
  }

  function cancel() {
    gesture.current = false;
    heldKey.current = null;
    pending.current = null;
    clearDraft();
    onCancel();
  }

  return (
    <div className="astro-slider">
      <div className="astro-row">
        <span className="astro-label">
          <label htmlFor={id}>{t(label)}</label>
          {help && <Help label={label} text={help} />}
        </span>
        <output className="astro-value" htmlFor={id}>
          {percent}
        </output>
      </div>
      <div
        className="astro-slider-track"
        data-family={balance ? "balance" : "audio"}
        data-value={visual !== null}
        style={
          {
            "--fill-start": `${balance ? Math.min(position, 50) : 0}%`,
            "--fill-width": `${balance ? Math.abs(position - 50) : position}%`,
          } as CSSProperties
        }
      >
        <span aria-hidden className="astro-rail">
          <span />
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
            if (!range.down(event)) gesture.current = true;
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
              if (!continuous) gesture.current = true;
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
        <span>{balance ? "Game" : "0%"}</span>
        {balance && <span>{t("Equilíbrio")}</span>}
        <span>{balance ? "Chat" : "100%"}</span>
      </div>
      {value !== null && !balance && value > 100 && (
        <p className="astro-capability">{t("Ganho externo acima de 100%.")}</p>
      )}
      {!allowed && (
        <CapabilityState
          availability={availability}
          firmwareUnvalidated={firmwareUnvalidated}
          pendingGate={value !== null && availability === "available"}
        />
      )}
    </div>
  );
}

export const BalanceControl = (
  props: Omit<SliderProps, "balance" | "continuous">,
) => <SliderControl {...props} balance continuous />;

export function LevelMeter({
  frame,
  available,
  onToggle,
}: {
  frame: AstroMeterFrame;
  available: boolean;
  onToggle: () => void;
}) {
  const t = useText();
  const id = useId();
  const level = frame.state === "level" ? frame : null;
  const active = frame.state === "waiting" || frame.state === "level";
  const lit = level ? Math.ceil((level.dbfs + 60) / 3) : 0;
  return (
    <div className="astro-meter">
      <div className="astro-row">
        <span id={id}>{t("Nível de entrada")}</span>
        {active || available ? (
          <button
            type="button"
            className="astro-meter-button"
            onClick={onToggle}
          >
            {t(active ? "Parar medição" : "Ativar medição")}
          </button>
        ) : (
          <span className="astro-caption" role="status">
            {t(
              frame.state === "unavailable"
                ? "Medição indisponível"
                : "Medição desativada",
            )}
          </span>
        )}
      </div>
      {active && (
        <span className="astro-caption" role="status">
          {t(
            level ? "Microfone em uso pelo medidor" : "Aguardando o microfone…",
          )}
        </span>
      )}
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
    </div>
  );
}

export function BatteryIndicator({ sample }: { sample: AstroBattery | null }) {
  const t = useText();
  const locale = useContext(LocaleContext);
  const Icon = sample?.power === "charging" ? BatteryCharging : Battery;
  if (!sample) return <span>{t("Não disponível")}</span>;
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
          {t("Último valor")} ·{" "}
          {new Date(sample.observedAtMs).toLocaleTimeString(locale, {
            hour: "2-digit",
            minute: "2-digit",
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
}: {
  value: NoiseGate | null;
  disabled: boolean;
  onChange: (preset: NoiseGate) => void;
  availability: Availability;
  firmwareUnvalidated?: boolean;
  visible: boolean;
  interactionRevision: number;
}) {
  const t = useText();
  const current = value ? modes[value] : undefined;
  const Icon = current?.[1];
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const [openFor, setOpenFor] = useState<number | null>(null);
  function navigate(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const next = {
      ArrowDown: (index + 1) % 4,
      ArrowUp: (index + 3) % 4,
      Home: 0,
      End: 3,
    }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      itemRefs.current[next]?.focus();
    }
  }
  return (
    <>
      <div className="astro-row">
        <span className="astro-label">
          Noise Gate{" "}
          <Help
            label="Noise Gate"
            text="Reduz a captação de ruídos entre as falas."
          />
        </span>
        <Popover.Root
          open={visible && openFor === interactionRevision && !disabled}
          onOpenChange={(open) => setOpenFor(open ? interactionRevision : null)}
        >
          <Popover.Trigger asChild>
            <button
              className="astro-choice alloy-button"
              type="button"
              disabled={disabled}
              aria-label={`Noise Gate · ${current ? t(current[0]) : t("Não disponível")}`}
            >
              {Icon && <Icon size={18} aria-hidden />}
              {current ? t(current[0]) : "—"}{" "}
              <ChevronDown size={14} aria-hidden />
            </button>
          </Popover.Trigger>
          <Popover.Portal>
            <Popover.Content
              className="astro-gate alloy-popover"
              align="end"
              sideOffset={4}
              role="listbox"
              aria-label="Noise Gate"
              onCloseAutoFocus={(event) => {
                if (!visible) event.preventDefault();
              }}
              onOpenAutoFocus={(event) => {
                event.preventDefault();
                itemRefs.current[value ? gateModes.indexOf(value) : 0]?.focus();
              }}
            >
              {gateModes.map((mode, index) => {
                const [label, ModeIcon] = modes[mode];
                return (
                  <button
                    key={mode}
                    type="button"
                    role="option"
                    aria-selected={mode === value}
                    ref={(el) => {
                      itemRefs.current[index] = el;
                    }}
                    className="alloy-button"
                    onKeyDown={(event) => navigate(event, index)}
                    onClick={() => {
                      onChange(mode);
                      setOpenFor(null);
                    }}
                  >
                    <ModeIcon size={18} aria-hidden />
                    {t(label)}
                    {mode === value && <Check size={16} aria-hidden />}
                  </button>
                );
              })}
            </Popover.Content>
          </Popover.Portal>
        </Popover.Root>
      </div>
      {disabled && (
        <CapabilityState
          availability={availability}
          firmwareUnvalidated={firmwareUnvalidated}
          pendingGate={value !== null && availability === "available"}
        />
      )}
    </>
  );
}
