import {
  HardDrive,
  ArrowLeft,
  Bell,
  Info,
  Keyboard,
  Monitor,
  Settings,
} from "lucide-react";
import {
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import mark from "../../assets/alloy-03b.svg";
import { UsbIcon } from "../../components/icons/usb";
import { Button } from "../../components/ui/button";
import type {
  DeviceSnapshot,
  GlobalSettings,
  InventorySource,
} from "../../lib/contracts";
import { buildVersionText } from "../../lib/build-info";
import type { ChannelState } from "../../lib/channel";
import { useText, type Text } from "../../lib/i18n";
import { Select } from "../../components/ui/select";
import { Choice, SettingsRow, Switch } from "./controls";
import { DataSettings } from "./data-settings";
import { choices, settingsLabels } from "./options";
import { holdScroll } from "../navigation/reload";
import { activeCategory, endSpace, sectionTarget } from "./scroll";
import type { useSettings } from "./use-settings";

const categories = [
  ["general", "Geral", Settings],
  ["appearance", "Aparência", Monitor],
  ["devices", "Dispositivos", UsbIcon],
  ["keyboards", "Teclados", Keyboard],
  ["notifications", "Notificações", Bell],
  ["data", "Dados e diagnóstico", HardDrive],
  ["about", "Sobre", Info],
] as const;

type Store = ReturnType<typeof useSettings>;
type ToggleKey = {
  [K in keyof GlobalSettings]: GlobalSettings[K] extends boolean ? K : never;
}[keyof GlobalSettings];
type StringKey = keyof typeof choices;

/** Limiar padrão de bateria: 5% a 50%, de 5 em 5. */
const thresholds = Array.from({ length: 10 }, (_, index) => {
  const number = String(5 * (index + 1));
  return { value: number, label: `${number}%` };
});

/** Cards em coordenadas do conteúdo e área visível abaixo do título fixo. */
function layout(
  scroller: HTMLElement,
  pinned: HTMLElement | null,
  titles: readonly (HTMLHeadingElement | null)[],
) {
  const offset = pinned?.offsetHeight ?? 0;
  const bounds = scroller.getBoundingClientRect();
  const sections = titles.map((title) => {
    const box = title?.parentElement?.getBoundingClientRect();
    return box
      ? { top: box.top - bounds.top + scroller.scrollTop, height: box.height }
      : null;
  });
  return {
    sections,
    view: {
      maxScroll: scroller.scrollHeight - scroller.clientHeight,
      offset,
      height: Math.max(0, scroller.clientHeight - offset),
    },
  };
}

export function SettingsPage({
  store,
  devices,
  reducedMotion,
  inventorySource,
  channel,
  panelRef,
  initialScroll = 0,
  onRestored,
  onBack,
}: {
  store: Store;
  devices: DeviceSnapshot[];
  reducedMotion: boolean;
  inventorySource: InventorySource | undefined;
  channel: ChannelState;
  /** Página rolável, lida ao recarregar (REF-011). */
  panelRef?: RefObject<HTMLElement | null>;
  /** Rolagem do painel restaurada após uma recarga. */
  initialScroll?: number;
  /** A rolagem restaurada foi aplicada, cedida ao usuário ou desistida. */
  onRestored?: () => void;
  onBack: () => void;
}) {
  const t = useText();
  const heading = useRef<HTMLHeadingElement>(null);
  const ownPanel = useRef<HTMLElement>(null);
  const panel = panelRef ?? ownPanel;
  const restoreTop = useRef(initialScroll);
  const restoreSettled = useEffectEvent(() => onRestored?.());
  const cards = useRef<HTMLDivElement>(null);
  /** Título fixo no topo da página; o conteúdo rola por baixo dele. */
  const pinned = useRef<HTMLDivElement>(null);
  const titles = useRef<(HTMLHeadingElement | null)[]>([]);
  const destination = useRef<{ top: number } | null>(null);
  const [selected, setSelected] = useState(0);
  const { snapshot, pending, error, desktop } = store;
  const value = snapshot?.settings;
  const ready = value !== undefined;

  useLayoutEffect(() => {
    heading.current?.focus({ preventScroll: true });
  }, []);

  useLayoutEffect(() => {
    const scroller = panel.current;
    if (!scroller) return;
    const measure = () => {
      if (destination.current) {
        if (Math.abs(scroller.scrollTop - destination.current.top) <= 2) {
          destination.current = null;
        }
        return;
      }
      const { sections, view } = layout(
        scroller,
        pinned.current,
        titles.current,
      );
      // A lateral fica fixa logo abaixo do título e cabe na área visível.
      scroller.style.setProperty("--settings-offset", `${view.offset}px`);
      scroller.style.setProperty("--settings-view", `${view.height}px`);
      // A margem final deixa o card Sobre caber inteiro no fim da rolagem.
      scroller.style.setProperty(
        "--settings-end",
        `${endSpace(sections.at(-1) ?? null, view.height)}px`,
      );
      setSelected(
        activeCategory(sections, { ...view, scrollTop: scroller.scrollTop }),
      );
    };
    const observer = new ResizeObserver(measure);
    observer.observe(scroller);
    if (cards.current) observer.observe(cards.current);
    if (pinned.current) observer.observe(pinned.current);
    scroller.addEventListener("scroll", measure, { passive: true });
    // A seção ativa acompanha a rolagem restaurada pelo evento de rolagem.
    const stopRestore = holdScroll(scroller, restoreTop.current, {
      onSettle: restoreSettled,
    });
    return () => {
      stopRestore();
      scroller.removeEventListener("scroll", measure);
      observer.disconnect();
    };
  }, [ready, panel]);

  function navigate(index: number, keyboard: boolean) {
    const target = titles.current[index];
    const scroller = panel.current;
    if (!target || !scroller) return;
    const { sections, view } = layout(scroller, pinned.current, titles.current);
    const top = sectionTarget(sections, index, view);
    setSelected(index);
    if (keyboard) target.focus({ preventScroll: true });
    if (Math.abs(top - scroller.scrollTop) > 1) destination.current = { top };
    scroller.scrollTo({ top, behavior: reducedMotion ? "instant" : "smooth" });
  }

  function interrupt() {
    const scroller = panel.current;
    if (scroller && destination.current) {
      destination.current = null;
      scroller.scrollTo({ top: scroller.scrollTop, behavior: "instant" });
    }
  }

  function select(name: StringKey, detail?: Text, disabled?: boolean) {
    if (!value) return null;
    const options = choices[name];
    return (
      <SettingsRow label={settingsLabels[name]} detail={detail}>
        {(props) => (
          <Choice
            {...props}
            value={value[name]}
            options={options}
            disabled={disabled}
            busy={pending}
            onChange={(next) => {
              void store.change({ [name]: next });
            }}
          />
        )}
      </SettingsRow>
    );
  }

  function toggle(name: ToggleKey, detail?: Text, disabled?: boolean) {
    if (!value) return null;
    return (
      <SettingsRow label={settingsLabels[name]} detail={detail}>
        {(props) => (
          <Switch
            {...props}
            checked={value[name]}
            disabled={disabled}
            busy={pending}
            onChange={(next) => {
              void store.change({ [name]: next });
            }}
          />
        )}
      </SettingsRow>
    );
  }

  function card(index: 0 | 1 | 2 | 3 | 4 | 5 | 6, children: ReactNode) {
    const [id, label] = categories[index];
    return (
      <section className="settings-card" aria-labelledby={`settings-${id}`}>
        <h2
          id={`settings-${id}`}
          ref={(element) => {
            titles.current[index] = element;
          }}
          tabIndex={-1}
          className="text-section font-semibold"
        >
          {index === categories.length - 1 && (
            <img src={mark} alt="" width={24} height={24} />
          )}
          {t(label)}
        </h2>
        {children}
      </section>
    );
  }

  const decoration = desktop?.decoration;
  const controlsDetail =
    decoration === "compositor"
      ? "O compositor gerencia a janela."
      : decoration === "system"
        ? "A decoração padrão da plataforma está em uso."
        : "A decoração padrão foi mantida para preservar o acesso à janela.";

  return (
    <main
      ref={panel}
      className="settings-page"
      onPointerDown={interrupt}
      onTouchStart={interrupt}
      onWheel={interrupt}
      onKeyDown={(event) => {
        if (
          [
            "ArrowDown",
            "ArrowUp",
            "PageDown",
            "PageUp",
            "Home",
            "End",
            "Tab",
          ].includes(event.key)
        )
          interrupt();
      }}
    >
      <div className="settings-layout">
        <div ref={pinned} className="settings-top">
          <div className="settings-heading">
            <Button
              variant="ghost"
              size="icon"
              className="size-11"
              onClick={onBack}
              aria-label={t("Voltar")}
              data-tooltip={t("Voltar")}
            >
              <ArrowLeft size={22} aria-hidden />
            </Button>
            <h1 className="text-view font-semibold" tabIndex={-1} ref={heading}>
              {t("Configurações")}
            </h1>
          </div>
          {error && (
            <p className="text-error" role="alert">
              {t(error)}
            </p>
          )}
        </div>
        {!value ? (
          pending ? (
            <p role="status">{t("Carregando configurações…")}</p>
          ) : (
            <Button onClick={store.reload}>{t("Tentar novamente")}</Button>
          )
        ) : (
          <div className="settings-body">
            <nav
              className="settings-categories"
              aria-label={t("Categorias de configurações")}
            >
              {categories.map(([id, label, Icon], index) => (
                <Button
                  key={id}
                  variant="ghost"
                  aria-controls={`settings-${id}`}
                  aria-current={index === selected ? "location" : undefined}
                  data-tooltip={t(label)}
                  onClick={(event) => navigate(index, event.detail === 0)}
                >
                  <Icon size={18} aria-hidden />
                  <span>{t(label)}</span>
                </Button>
              ))}
            </nav>
            <div ref={cards} className="settings-cards">
              {card(
                0,
                <>
                  {select("language")}
                  {toggle(
                    "autostart",
                    "Autostart indisponível nesta sessão.",
                    true,
                  )}
                  {toggle(
                    "startMinimized",
                    "Requer início automático e bandeja.",
                    true,
                  )}
                  {select(
                    "closeAction",
                    desktop?.trayAvailable
                      ? value.closeAction === "tray" && !desktop.trayEffective
                        ? "Não foi possível preparar a bandeja."
                        : undefined
                      : "Bandeja indisponível. O fechamento encerra o aplicativo.",
                  )}
                  {toggle("restoreView")}
                </>,
              )}
              {card(
                1,
                <>
                  {select("theme")}
                  {select("defaultHomeView")}
                  {toggle("animations")}
                  {select(
                    "windowControls",
                    desktop ? controlsDetail : undefined,
                  )}
                </>,
              )}
              {card(
                2,
                <>
                  {toggle(
                    "detectDevices",
                    inventorySource === "simulation"
                      ? "A detecção automática é aplicada ao inventário real."
                      : undefined,
                  )}
                  {toggle("showDisconnected")}
                  {toggle("showUnsupported")}
                  {select("deviceOrder")}
                </>,
              )}
              {card(
                3,
                <>
                  {toggle("detectKeyboard")}
                  {select(
                    "keyboardLayout",
                    "Usado com a detecção desligada ou quando o layout não é identificado.",
                  )}
                  {select(
                    "keyboardFormat",
                    "Usado com a detecção desligada ou quando o formato não é identificado.",
                  )}
                  <p className="settings-section-note">
                    {t(
                      "A prévia visual será aplicada quando o renderer estiver disponível.",
                    )}
                  </p>
                  {toggle("animateRgb")}
                  {select(
                    "previewRate",
                    undefined,
                    !value.animateRgb || reducedMotion,
                  )}
                </>,
              )}
              {card(
                4,
                <>
                  <p className="settings-section-note">
                    {t(
                      "A política será aplicada à telemetria real. Os dados simulados não geram notificações.",
                    )}
                  </p>
                  {toggle("alertBattery")}
                  <SettingsRow label="Limiar padrão">
                    {({ id, labelId }) => (
                      <Select
                        id={id}
                        labelledBy={labelId}
                        className="settings-select"
                        align="end"
                        disabled={!value.alertBattery}
                        busy={pending}
                        value={String(value.batteryThreshold)}
                        options={thresholds}
                        onChange={(next) => {
                          if (
                            !pending &&
                            Number(next) !== value.batteryThreshold
                          )
                            void store.change({
                              batteryThreshold: Number(next),
                            });
                        }}
                      />
                    )}
                  </SettingsRow>
                  {toggle("alertConnection")}
                  {toggle("alertCommunication")}
                </>,
              )}
              {card(
                5,
                <DataSettings
                  store={store}
                  devices={devices}
                  inventorySource={inventorySource}
                />,
              )}
              {card(
                6,
                <>
                  {(
                    [
                      [
                        "Versão do Alloy Engine",
                        buildVersionText(desktop, channel, t),
                      ],
                      [
                        "Ambiente de execução",
                        desktop
                          ? [
                              desktop.system === "linux"
                                ? "Linux"
                                : desktop.system,
                              desktop.session,
                              desktop.architecture,
                            ]
                              .filter(Boolean)
                              .join(" · ")
                          : "—",
                      ],
                      ["Licença", t("Licença não definida")],
                      ["Repositório", t("Repositório privado")],
                      ["Créditos", t("Bai Jamjuree e ícones Lucide")],
                    ] as const
                  ).map(([label, content]) => (
                    <div className="settings-row" key={label}>
                      <span>{t(label)}</span>
                      <span className="settings-readonly">{content}</span>
                    </div>
                  ))}
                </>,
              )}
            </div>
          </div>
        )}
      </div>
    </main>
  );
}
