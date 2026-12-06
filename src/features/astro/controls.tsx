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
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import type {
  AstroBattery,
  Availability,
  NoiseGate,
} from "../../lib/contracts";
import { LocaleContext, useText, type Text } from "../../lib/i18n";

const reason: Partial<Record<Availability, Text>> = {
  disconnected: "Dispositivo indisponível.",
  permission_denied: "Sem permissão para acessar o dispositivo.",
  inconclusive_identity: "A identidade da conexão ainda não foi confirmada.",
  not_implemented: "A operação ainda aguarda validação.",
  temporarily_unavailable: "Indisponível nesta sessão.",
  communication_failure: "A leitura do dispositivo falhou.",
};

export function CapabilityState({
  availability,
  pendingGate,
}: {
  availability: Availability;
  pendingGate?: boolean;
}) {
  const t = useText();
  return (
    <p className="astro-capability">
      {t(
        pendingGate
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
  return (
    <span className="astro-help">
      <button
        type="button"
        aria-label={t(label)}
        aria-describedby={detail}
        onFocus={() => setDismissed(false)}
        onPointerEnter={() => setDismissed(false)}
        onKeyDown={(event) => {
          if (event.key === "Escape") setDismissed(true);
        }}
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
  continuous?: boolean;
  balance?: boolean;
  onCommit: (value: number) => Promise<boolean>;
};

export function SliderControl({
  label,
  help,
  value,
  allowed,
  availability,
  onCommit,
  continuous = false,
  balance = false,
}: SliderProps) {
  const t = useText();
  const id = useId();
  const [draft, setDraft] = useState<number | null>(null);
  const gesture = useRef(false);
  const request = useRef<number | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const latest = useRef(onCommit);
  const inFlight = useRef(false);
  const lastSend = useRef(-Infinity);
  const sentValue = useRef<number | null>(null);
  const live = useRef(true);
  const permitted = useRef(allowed);
  const locale = useContext(LocaleContext);
  const format = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
  const min = balance ? -100 : 0;
  const visual = draft ?? value;
  const handle = visual === null ? min : Math.min(100, Math.max(min, visual));
  const position = ((handle - min) / (100 - min)) * 100;
  const percent =
    visual === null
      ? "—"
      : balance
        ? `${format.format((100 - visual) / 2)} / ${format.format((100 + visual) / 2)}`
        : `${format.format(visual)}%`;

  useEffect(() => {
    latest.current = onCommit;
    permitted.current = allowed;
  }, [onCommit, allowed]);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
      request.current = null;
      window.clearTimeout(timer.current);
    };
  }, []);

  function schedule() {
    if (
      !live.current ||
      !permitted.current ||
      inFlight.current ||
      request.current === null
    )
      return;
    const wait = continuous
      ? Math.max(0, 50 - (performance.now() - lastSend.current))
      : 0;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const amount = request.current;
      if (amount === null || !live.current || !permitted.current) return;
      request.current = null;
      inFlight.current = true;
      sentValue.current = amount;
      lastSend.current = performance.now();
      void latest
        .current(amount)
        .then((accepted) => {
          if (!live.current) return;
          if (!accepted) {
            request.current = null;
            gesture.current = false;
          }
          if (!gesture.current && request.current === null) setDraft(null);
        })
        .finally(() => {
          inFlight.current = false;
          if (!gesture.current) sentValue.current = null;
          schedule();
        });
    }, wait);
  }

  function queue(next: number) {
    request.current = next;
    schedule();
  }

  function finish() {
    if (!gesture.current) return;
    gesture.current = false;
    if (draft === null) return;
    if (sentValue.current !== draft || request.current !== null) queue(draft);
    else if (!inFlight.current) {
      sentValue.current = null;
      setDraft(null);
    }
  }

  function cancel() {
    gesture.current = false;
    request.current = null;
    sentValue.current = null;
    window.clearTimeout(timer.current);
    setDraft(null);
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
          onPointerDown={() => {
            gesture.current = true;
          }}
          onPointerUp={finish}
          onPointerCancel={cancel}
          onBlur={cancel}
          onKeyDown={(event) => {
            if (event.key === "Escape") cancel();
            else if (
              !continuous &&
              [
                "ArrowLeft",
                "ArrowRight",
                "ArrowUp",
                "ArrowDown",
                "Home",
                "End",
                "PageUp",
                "PageDown",
              ].includes(event.key)
            )
              gesture.current = true;
          }}
          onKeyUp={finish}
          onChange={(event) => {
            const next = event.currentTarget.valueAsNumber;
            setDraft(next);
            if (continuous || !gesture.current) queue(next);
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
          pendingGate={value !== null && availability === "available"}
        />
      )}
    </div>
  );
}

export const BalanceControl = (
  props: Omit<SliderProps, "balance" | "continuous">,
) => <SliderControl {...props} balance continuous />;

export function LevelMeter() {
  const t = useText();
  return (
    <div className="astro-meter">
      <div className="astro-row">
        <span>{t("Nível de entrada")}</span>
        <span className="astro-caption">{t("Medição desativada")}</span>
      </div>
      <div className="astro-level" aria-hidden>
        {Array.from({ length: 20 }, (_, index) => (
          <span key={index} />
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
}: {
  value: NoiseGate | null;
  disabled: boolean;
  onChange: (preset: NoiseGate) => void;
  availability: Availability;
}) {
  const t = useText();
  const current = value ? modes[value] : undefined;
  const Icon = current?.[1];
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const [open, setOpen] = useState(false);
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
        <Popover.Root open={open && !disabled} onOpenChange={setOpen}>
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
                      setOpen(false);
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
          pendingGate={value !== null && availability === "available"}
        />
      )}
    </>
  );
}
