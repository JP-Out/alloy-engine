import { UpdateRows } from "../updates/rows";
import type { UpdateStore } from "../updates/use-updates";
import {
  HardDrive,
  ArrowLeft,
  Bell,
  ChevronRight,
  Info,
  Keyboard,
  Monitor,
  Search,
  Settings,
  X,
} from "lucide-react";
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { flushSync } from "react-dom";
import mark from "../../assets/alloy-03b.svg";
import { UsbIcon } from "../../components/icons/usb";
import { Button } from "../../components/ui/button";
import type {
  DeviceId,
  DeviceSnapshot,
  GlobalSettings,
  InventorySource,
} from "../../lib/contracts";
import { buildVersionText } from "../../lib/build-info";
import type { ChannelState } from "../../lib/channel";
import { rise, slide, soften, stopMotion } from "../../lib/motion";
import { useText, type Text } from "../../lib/i18n";
import { WaitNotice } from "../../lib/wait";
import { Select } from "../../components/ui/select";
import {
  Choice,
  FoundRows,
  SettingsRow,
  Switch,
  useRowHidden,
} from "./controls";
import { DataSettings } from "./data-settings";
import { AutostartRows } from "./autostart";
import { autostartFailure, choices, settingsLabels } from "./options";
import { quietFocus } from "../../lib/focus-ring";
import { plainEscape } from "../../lib/escape-key";
import { escapeReturns } from "../navigation/escape";
import { holdScroll } from "../navigation/reload";
import { activeCategory, endSpace, sectionTarget } from "./scroll";
import { catalog, searchSettings } from "./search";
import type { useSettings } from "./use-settings";

const icons = {
  general: Settings,
  appearance: Monitor,
  devices: UsbIcon,
  keyboards: Keyboard,
  notifications: Bell,
  data: HardDrive,
  about: Info,
};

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
    const card = title?.parentElement;
    const box = card?.hidden ? null : card?.getBoundingClientRect();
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

/**
 * As contas de rolagem só veem os cards à mostra: os escondidos pela pesquisa
 * saem da lista, e `indexes` leva de volta à categoria.
 */
function shown(sections: ReturnType<typeof layout>["sections"]) {
  const indexes = sections.flatMap((box, index) => (box ? [index] : []));
  return { indexes, boxes: indexes.map((index) => sections[index]!) };
}

function AboutRow({ label, children }: { label: Text; children: ReactNode }) {
  const t = useText();
  return (
    <div className="settings-row" hidden={useRowHidden(label)}>
      <dt>{t(label)}</dt>
      <dd className="settings-readonly">{children}</dd>
    </div>
  );
}

export function SettingsPage({
  store,
  updates,
  devices,
  searchDevices,
  reducedMotion,
  inventorySource,
  channel,
  panelRef,
  initialScroll = 0,
  onRestored,
  onOpenDevice,
  onBack,
}: {
  store: Store;
  updates: UpdateStore;
  devices: DeviceSnapshot[];
  /** Aparelhos à mostra na Home, cujas Configurações a pesquisa alcança. */
  searchDevices: DeviceSnapshot[];
  reducedMotion: boolean;
  inventorySource: InventorySource | undefined;
  channel: ChannelState;
  /** Página rolável, lida ao recarregar (REF-011). */
  panelRef?: RefObject<HTMLElement | null>;
  /** Rolagem do painel restaurada após uma recarga. */
  initialScroll?: number;
  /** A rolagem restaurada foi aplicada, cedida ao usuário ou desistida. */
  onRestored?: () => void;
  /** Abre as Configurações do aparelho. */
  onOpenDevice: (id: DeviceId) => void;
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
  const field = useRef<HTMLInputElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const [query, setQuery] = useState("");
  /** Na janela estreita, o campo só aparece depois da lupa. */
  const [searchOpen, setSearchOpen] = useState(false);
  /** Rolagem de antes da pesquisa, devolvida ao limpar. */
  const beforeSearch = useRef<number | null>(null);
  /** Blocos à mostra na busca anterior; nulo com a página inteira. */
  const found = useRef<Set<Element> | null>(null);
  const remeasure = useRef<() => void>(() => {});
  const result = useMemo(
    () => searchSettings(query, searchDevices),
    [query, searchDevices],
  );
  const searching = result !== null;
  const { snapshot, pending, error, desktop } = store;
  const value = snapshot?.settings;
  const ready = value !== undefined;

  useLayoutEffect(() => {
    heading.current?.focus({ preventScroll: true });
    soften(panel.current);
  }, [panel]);

  // REF-070: os primeiros cards sobem em sequência; os demais estão abaixo.
  useLayoutEffect(() => {
    if (!ready || !cards.current) return;
    rise([...cards.current.children].slice(0, 3));
    slide(cards.current.previousElementSibling, -16);
  }, [ready]);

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
      const { indexes, boxes } = shown(sections);
      const active = activeCategory(boxes, {
        ...view,
        scrollTop: scroller.scrollTop,
      });
      setSelected(indexes[active] ?? -1);
    };
    remeasure.current = measure;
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

  // Cada busca começa do topo; limpar devolve a página onde estava.
  useLayoutEffect(() => {
    const scroller = panel.current;
    if (!scroller || (!searching && beforeSearch.current === null)) return;
    destination.current = null;
    scroller.scrollTo({
      top: searching ? 0 : (beforeSearch.current ?? 0),
      behavior: "instant",
    });
    if (!searching) beforeSearch.current = null;
    if (cards.current) stopMotion(cards.current);
    remeasure.current();
    if (!searching || !cards.current) {
      found.current = null;
      return;
    }
    // REF-070: só sobe o bloco que a busca trouxe; os que já estavam ficam.
    const before =
      found.current ??
      new Set<Element>(
        titles.current.flatMap((title) => title?.parentElement ?? []),
      );
    const now = [...cards.current.children].filter(
      (block) => !(block as HTMLElement).hidden,
    );
    rise(now.filter((block) => !before.has(block)));
    found.current = new Set(now);
  }, [query, searching, panel]);

  function search(next: string) {
    if (!searching && next.trim())
      beforeSearch.current = panel.current?.scrollTop ?? 0;
    setQuery(next);
  }

  function openSearch() {
    flushSync(() => setSearchOpen(true));
    if (field.current) quietFocus(field.current);
    field.current?.select();
  }

  function showAll() {
    setQuery("");
    setSearchOpen(false);
  }

  function clearSearch() {
    flushSync(showAll);
    // Na janela estreita o campo some, e o foco vai para a lupa. Decide o
    // estilo: no WebKitGTK, o campo recém-escondido ainda é o activeElement.
    const box = field.current?.parentElement;
    const target =
      box && getComputedStyle(box).display === "none" ? opener : field;
    if (target.current) quietFocus(target.current);
  }

  const onSearchKey = useEffectEvent((event: KeyboardEvent) => {
    if (
      event.key.toLowerCase() === "f" &&
      event.ctrlKey &&
      !event.altKey &&
      !event.metaKey &&
      !event.shiftKey &&
      !event.defaultPrevented &&
      !document.querySelector("dialog[open]")
    ) {
      event.preventDefault();
      if (ready) openSearch();
      return;
    }
    // Esc limpa a pesquisa antes de sair das Configurações. No campo já vazio,
    // só o deixa; o Esc seguinte sai.
    const inField = event.target === field.current;
    if (inField ? !plainEscape(event) : !escapeReturns(event, document)) return;
    if (query || searchOpen) clearSearch();
    else if (inField && heading.current) quietFocus(heading.current);
    else return;
    event.preventDefault();
  });
  // No documento, que ouve antes da regra central do Esc, na janela.
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onSearchKey(event);
    document.addEventListener("keydown", listener);
    return () => document.removeEventListener("keydown", listener);
  }, []);

  function navigate(index: number, keyboard: boolean) {
    const target = titles.current[index];
    const scroller = panel.current;
    if (!target || !scroller) return;
    // A entrada desloca os cards; o destino usa a posição final deles.
    stopMotion(scroller);
    const { sections, view } = layout(scroller, pinned.current, titles.current);
    const { indexes, boxes } = shown(sections);
    const top = sectionTarget(boxes, indexes.indexOf(index), view);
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
    const { id, label } = catalog[index]!;
    return (
      <section
        className="settings-card"
        aria-labelledby={`settings-${id}`}
        hidden={result?.counts[index] === 0}
      >
        <h2
          id={`settings-${id}`}
          ref={(element) => {
            titles.current[index] = element;
          }}
          tabIndex={-1}
          className="text-section font-semibold"
        >
          {index === catalog.length - 1 && (
            <img src={mark} alt="" width={24} height={24} />
          )}
          {t(label)}
        </h2>
        {children}
      </section>
    );
  }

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
          <div
            className="settings-heading"
            data-search-open={searchOpen || searching || undefined}
          >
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
            <WaitNotice waiting={!value && pending} text="Carregando…" />
            {ready && (
              <>
                <Button
                  ref={opener}
                  variant="ghost"
                  size="icon"
                  className="settings-search-open size-11"
                  aria-label={t("Pesquisar")}
                  data-tooltip={t("Pesquisar")}
                  onClick={openSearch}
                >
                  <Search size={20} aria-hidden />
                </Button>
                <div
                  className="settings-search"
                  role="search"
                  data-filled={query !== "" || undefined}
                >
                  <Search size={18} aria-hidden />
                  <input
                    ref={field}
                    type="text"
                    role="searchbox"
                    autoComplete="off"
                    spellCheck={false}
                    maxLength={80}
                    aria-label={t("Pesquisar")}
                    aria-keyshortcuts="Control+F"
                    placeholder={t("Pesquisar")}
                    value={query}
                    onChange={(event) => search(event.target.value)}
                  />
                  <kbd aria-hidden>Ctrl F</kbd>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-8"
                    aria-label={t("Limpar pesquisa")}
                    data-tooltip={t("Limpar pesquisa")}
                    onClick={clearSearch}
                  >
                    <X size={16} aria-hidden />
                  </Button>
                </div>
                <span className="sr-only" role="status">
                  {result &&
                    (result.total === 0
                      ? t("Nenhuma configuração encontrada")
                      : result.total === 1
                        ? t("1 configuração encontrada")
                        : t("{count} configurações encontradas").replace(
                            "{count}",
                            String(result.total),
                          ))}
                </span>
              </>
            )}
          </div>
          {error && error !== autostartFailure && (
            <p className="text-error" role="alert">
              {t(error)}
            </p>
          )}
        </div>
        {!value ? (
          !pending && (
            <Button onClick={store.reload}>{t("Tentar novamente")}</Button>
          )
        ) : (
          <div className="settings-body">
            <nav
              className="settings-categories"
              aria-label={t("Categorias de configurações")}
            >
              {catalog.map(({ id, label }, index) => {
                const Icon = icons[id];
                const count = result?.counts[index];
                return (
                  <Button
                    key={id}
                    variant="ghost"
                    aria-controls={`settings-${id}`}
                    aria-current={index === selected ? "location" : undefined}
                    data-tooltip={t(label)}
                    disabled={count === 0}
                    onClick={(event) => navigate(index, event.detail === 0)}
                  >
                    <Icon size={18} aria-hidden />
                    <span>{t(label)}</span>
                    {count ? (
                      <span className="settings-count">{count}</span>
                    ) : null}
                  </Button>
                );
              })}
            </nav>
            <div
              ref={cards}
              className="settings-cards"
              data-searching={searching || undefined}
            >
              <FoundRows value={result?.labels ?? null}>
                {card(
                  0,
                  <>
                    {select("language")}
                    <AutostartRows store={store} settings={value} />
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
                        "Os avisos usam a telemetria real. Os dados simulados não geram notificações.",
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
                    onReveal={showAll}
                  />,
                )}
                {card(
                  6,
                  // No WebKitGTK, uma linha flex só com `span` some da árvore de
                  // acessibilidade; `dl` expõe cada rótulo e o seu valor (REF-076).
                  <dl>
                    {(
                      [
                        [
                          "Versão do Alloy Engine",
                          buildVersionText(desktop, channel, t),
                        ],
                      ] as const
                    ).map(([label, content]) => (
                      <AboutRow key={label} label={label}>
                        {content}
                      </AboutRow>
                    ))}
                    <UpdateRows store={updates} />
                    {(
                      [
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
                      <AboutRow key={label} label={label}>
                        {content}
                      </AboutRow>
                    ))}
                  </dl>,
                )}
              </FoundRows>
              {result && result.devices.length > 0 && (
                <section
                  className="settings-card"
                  aria-labelledby="settings-on-devices"
                >
                  <h2
                    id="settings-on-devices"
                    className="text-section font-semibold"
                  >
                    {t("Nos aparelhos")}
                  </h2>
                  {result.devices.map(({ device, label }) => (
                    <button
                      key={`${device.id}:${label}`}
                      type="button"
                      className="settings-row settings-device-row"
                      onClick={() => onOpenDevice(device.id)}
                    >
                      <span className="settings-label">
                        {t(label)}
                        <small>{device.displayName}</small>
                      </span>
                      <span className="settings-device-link">
                        <span>{t("Configurações do dispositivo")}</span>
                        <ChevronRight size={18} aria-hidden />
                      </span>
                    </button>
                  ))}
                </section>
              )}
              {result?.total === 0 && (
                <div className="settings-no-results">
                  <p>{t("Nenhuma configuração encontrada")}</p>
                  <p>{t("Tente outra palavra.")}</p>
                </div>
              )}
            </div>
          </div>
        )}
      </div>
    </main>
  );
}
