import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Header } from "./components/header";
import { useReleaseChannel } from "./lib/channel";
import { useWindowFrame } from "./lib/window-frame";
import { EqualizerPage } from "./features/astro/equalizer/page";
import { DeviceHeader } from "./features/navigation/device-header";
import { EqualizerLibrary } from "./features/astro/equalizer/model";
import { listEqPresets, editEqPreset } from "./features/astro/equalizer-ipc";
import { AstroPage } from "./features/astro/page";
import { setAstroActivity } from "./features/astro/client";
import { Home } from "./features/home/home";
import {
  useHomeInventory,
  useHomeViewPreference,
} from "./features/home/use-home";
import { DeviceLayout } from "./features/navigation/device-layout";
import {
  allowsView,
  deviceRoute,
  deviceViewLabels,
  homeRoute,
  restoredRoute,
  type DeviceView,
  type Route,
} from "./features/navigation/routes";
import { TooltipLayer } from "./components/tooltip";
import { ContextMenu } from "./features/navigation/context-menu";
import { useEscapeBack } from "./features/navigation/escape";
import {
  pushScreen,
  returnTo,
  sameRoute,
  startHistory,
  stepHistory,
  type HistoryStep,
  type Screen,
  type ScreenHistory,
} from "./features/navigation/history";
import { useHistoryButtons } from "./features/navigation/history-buttons";
import { useRouteMotion } from "./features/navigation/route-motion";
import {
  documentReloaded,
  holdScroll,
  reloadedAppearance,
  reloadedState,
  useReloadKey,
  useReloadMemory,
  type Appearance,
  type ReloadState,
} from "./features/navigation/reload";
import { quietFocus, trackFocusRing } from "./lib/focus-ring";
import { DeviceSettingsTop } from "./features/settings/device-name";
import {
  effectiveDevices,
  personalizable,
} from "./features/settings/preferences";
import { DexPage } from "./features/dex/page";
import { isDemoInventory } from "./features/vata/model";
import { VataLighting } from "./features/vata/page";
import { VataSettings } from "./features/vata/settings";
import { visibleDevices } from "./features/home/model";
import { SettingsPage } from "./features/settings/settings-page";
import { UpdateNotice } from "./features/updates/notice";
import { useUpdates } from "./features/updates/use-updates";
import { useSettings } from "./features/settings/use-settings";
import type { DeviceId, DeviceSnapshot, SessionRoute } from "./lib/contracts";
import { errorText, LocaleContext, useText, type Text } from "./lib/i18n";
import { WaitNotice } from "./lib/wait";
import {
  personalizeDevice,
  saveDeviceBattery,
  saveDeviceHighlightKeys,
  saveDeviceKeyboard,
  saveDeviceOrder,
  saveRoute,
} from "./lib/ipc";
import { resolveLocale } from "./lib/locale";
import { stopMotion } from "./lib/motion";

function useSystemPreference(query: string) {
  const subscribe = useCallback(
    (onChange: () => void) => {
      const media = window.matchMedia(query);
      media.addEventListener("change", onChange);
      return () => media.removeEventListener("change", onChange);
    },
    [query],
  );
  return useSyncExternalStore(
    subscribe,
    () => window.matchMedia(query).matches,
  );
}

function subscribeLanguage(onChange: () => void) {
  window.addEventListener("languagechange", onChange);
  return () => window.removeEventListener("languagechange", onChange);
}

export function App() {
  const store = useSettings();
  // Recarregar (REF-011): a tela deixada pelo documento anterior.
  const [restored] = useState(reloadedState);
  const [appearance] = useState(reloadedAppearance);
  const language = useSyncExternalStore(
    subscribeLanguage,
    () => navigator.language,
  );
  // Até as configurações responderem, uma recarga mantém o idioma exibido.
  const locale =
    !store.snapshot && appearance
      ? appearance.locale
      : resolveLocale(store.snapshot?.settings.language, language);
  return (
    <LocaleContext.Provider value={locale}>
      <AppContent
        store={store}
        locale={locale}
        restored={restored}
        appearance={appearance}
      />
    </LocaleContext.Provider>
  );
}

function AppContent({
  store,
  locale,
  restored,
  appearance,
}: {
  store: ReturnType<typeof useSettings>;
  locale: "pt-BR" | "en";
  restored: ReloadState | null;
  appearance: Appearance | null;
}) {
  const t = useText();
  const channel = useReleaseChannel();
  const frame = useWindowFrame();
  const updates = useUpdates();
  const [equalizer] = useState(
    () =>
      new EqualizerLibrary(
        { list: listEqPresets, edit: editEqPreset },
        restored?.equalizer,
      ),
  );
  const [routeOverride, setRoute] = useState<Route | null>(
    restored?.screen.route ?? null,
  );
  const [settingsOpen, setSettingsOpen] = useState(
    restored?.screen.settings ?? false,
  );
  // Rolagem do painel das Configurações, só para a primeira abertura restaurada.
  const [panelScroll, setPanelScroll] = useState(
    restored?.screen.settings ? restored.scroll.settings : 0,
  );
  const [routeError, setRouteError] = useState<Text | null>(null);
  const [recentConnections, setRecentConnections] = useState<DeviceId[]>([]);
  const history = useRef(Promise.resolve());
  const routeContent = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const settingsButton = useRef<HTMLButtonElement>(null);
  const settingsPanel = useRef<HTMLElement>(null);
  const settingsContext = useRef<{
    focus: HTMLElement | null;
    scrollTop: number;
  } | null>(
    restored?.screen.settings
      ? { focus: null, scrollTop: restored.scroll.route }
      : null,
  );
  const homeContext = useRef<{ id: DeviceId; scrollTop: number } | null>(
    restored?.home ?? null,
  );
  // Rota restaurada e sua rolagem; vale até a primeira exibição dela ou uma
  // navegação para outra rota, porque o periférico pode chegar depois da Home
  // de espera. `settled`: a rolagem guardada já foi aplicada ou cedida.
  const reloadTarget = useRef<{
    route: Route;
    scrollTop: number;
    shown: boolean;
    settled: boolean;
  } | null>(
    restored
      ? {
          route: restored.screen.route,
          scrollTop: restored.scroll.route,
          shown: false,
          settled: false,
        }
      : null,
  );
  const stopScroll = useRef<() => void>(() => {});
  // O último retorno veio de Esc ou do mouse: o foco volta sem o contorno.
  const quietReturn = useRef(false);
  // Histórico de telas (REF-010); começa na primeira navegação.
  const screens = useRef<ScreenHistory | null>(restored?.history ?? null);
  const inventory = useHomeInventory();
  const homeView = useHomeViewPreference();
  const prefs = store.snapshot?.settings;
  const preferences = store.snapshot?.devices;
  const inventoryDevices = inventory.snapshot?.devices;
  const original = useMemo(() => inventoryDevices ?? [], [inventoryDevices]);
  const devices = useMemo(
    () => effectiveDevices(original, preferences),
    [original, preferences],
  );
  // Os mesmos aparelhos que a Home mostra (REF-075).
  const searchDevices = useMemo(
    () => visibleDevices(devices, prefs?.showDisconnected),
    [devices, prefs?.showDisconnected],
  );
  // REF-020: a reconexão, a troca de porta ou uma descoberta tardia geram
  // outro ID de sessão. Quando mudam as unidades reconhecidas sem identidade
  // persistente (ID ou modelo), as configurações são relidas para projetar as
  // preferências por modelo. Uma falha libera nova tentativa na próxima
  // atualização do inventário, sem repetição automática contínua.
  const units =
    inventory.snapshot?.source === "system"
      ? original
          .filter(
            ({ recognition, persistentIdentity }) =>
              recognition === "recognized" && !persistentIdentity,
          )
          .map(({ id, model }) => `${id}:${model}`)
          .join("|")
      : null;
  const settingsLoaded = store.snapshot !== null;
  const projectedUnits = useRef<string | null>(null);
  const { refresh: refreshSettings } = store;
  useEffect(() => {
    if (units === null || !settingsLoaded) return;
    if (projectedUnits.current === units) return;
    projectedUnits.current = units;
    if (!units) return;
    void refreshSettings().then((ok) => {
      if (!ok && projectedUnits.current === units)
        projectedUnits.current = null;
    });
  }, [units, settingsLoaded, inventory.snapshot, refreshSettings]);
  const initialRoute = useMemo(
    () =>
      prefs?.restoreView
        ? restoredRoute(store.snapshot?.sessionRoute, original)
        : homeRoute,
    [prefs?.restoreView, store.snapshot?.sessionRoute, original],
  );
  const selectedRoute = routeOverride ?? initialRoute;
  const route =
    selectedRoute.kind === "device" &&
    !devices.some(({ id }) => id === selectedRoute.id)
      ? homeRoute
      : selectedRoute;
  const device =
    route.kind === "device"
      ? devices.find(({ id }) => id === route.id)
      : undefined;
  const astroId = device?.model === "astro_a50_gen4_pc_xbox" ? device.id : null;
  const astroGeneration = astroId ? device?.generation : undefined;
  const systemInventory = inventory.snapshot?.source === "system";
  const onHome = route.kind === "home";
  const onAstroControls = route.kind === "device" && route.view === "controls";
  const onEqualizer = route.kind === "device" && route.view === "equalizer";
  useEffect(() => {
    if (!systemInventory) return;
    function sync() {
      setAstroActivity(
        document.hidden || settingsOpen
          ? { kind: "hidden" }
          : onHome
            ? { kind: "home" }
            : astroId && astroGeneration !== undefined
              ? onEqualizer
                ? {
                    kind: "equalizer",
                    id: astroId,
                    generation: astroGeneration,
                  }
                : {
                    kind: "device",
                    id: astroId,
                    generation: astroGeneration,
                    controls: onAstroControls,
                  }
              : { kind: "hidden" },
      );
    }
    sync();
    document.addEventListener("visibilitychange", sync);
    window.addEventListener("focus", sync);
    return () => {
      document.removeEventListener("visibilitychange", sync);
      window.removeEventListener("focus", sync);
    };
  }, [
    astroId,
    astroGeneration,
    onHome,
    onAstroControls,
    onEqualizer,
    settingsOpen,
    systemInventory,
  ]);
  const snapshot = inventory.snapshot
    ? { ...inventory.snapshot, devices }
    : null;
  const light = useSystemPreference("(prefers-color-scheme: light)");
  const reduce = useSystemPreference("(prefers-reduced-motion: reduce)");
  const theme = prefs?.theme ?? "system";
  // Até as configurações responderem, uma recarga mantém a aparência exibida.
  const kept = prefs ? null : appearance;
  const effectiveTheme =
    kept?.theme ?? (theme === "system" ? (light ? "light" : "dark") : theme);
  const reducedMotion = kept
    ? kept.motion === "off"
    : reduce || prefs?.animations === false;
  const homeDisplay =
    (homeView.touched || (prefs?.restoreView && homeView.preference?.revision)
      ? homeView.preference?.view
      : prefs?.defaultHomeView) ?? "grid";

  useLayoutEffect(() => {
    const documentRoot = document.documentElement;
    documentRoot.dataset.theme = effectiveTheme;
    documentRoot.dataset.motion = reducedMotion ? "off" : "on";
    documentRoot.lang = locale;
    if (reducedMotion) stopMotion();
  }, [effectiveTheme, locale, reducedMotion]);

  useLayoutEffect(() => {
    const content = routeContent.current;
    if (!content || settingsOpen) return;
    const target = reloadTarget.current;
    if (target && !target.shown) {
      // Enquanto o periférico restaurado não chega, a Home exibida é só
      // espera: nada de foco nem de rolagem guardada.
      if (!sameRoute(route, target.route)) return;
      target.shown = true;
      stopScroll.current();
      // Fechar as Configurações restauradas devolve o foco ao botão delas.
      const closing = settingsContext.current;
      settingsContext.current = null;
      const focus = closing
        ? settingsButton.current
        : route.kind === "device"
          ? heading.current
          : null;
      if (focus && quietReturn.current) quietFocus(focus);
      else focus?.focus({ preventScroll: true });
      quietReturn.current = false;
      stopScroll.current = holdScroll(content, target.scrollTop, {
        onSettle: () => {
          target.settled = true;
        },
      });
      return;
    }
    const quiet = quietReturn.current;
    quietReturn.current = false;
    const restore = (target: HTMLElement | null | undefined) => {
      if (!target) return;
      if (quiet) quietFocus(target);
      else target.focus({ preventScroll: true });
    };
    const settings = settingsContext.current;
    if (settings) {
      content.scrollTop = settings.scrollTop;
      const target = settings.focus?.isConnected
        ? settings.focus
        : settingsButton.current;
      restore(target);
      settingsContext.current = null;
      return;
    }
    if (route.kind === "device") {
      content.scrollTop = 0;
      heading.current?.focus({ preventScroll: true });
      return;
    }
    const context = homeContext.current;
    if (!context) return;
    content.scrollTop = context.scrollTop;
    const card = Array.from(
      content.querySelectorAll<HTMLElement>("[data-device-id]"),
    ).find((item) => item.dataset.deviceId === context.id);
    restore(card ?? heading.current);
    homeContext.current = null;
  }, [route, settingsOpen]);
  useRouteMotion(routeContent, route, settingsOpen);

  function navigate(next: Route, accessed = false) {
    setRoute(next);
    setRouteError(null);
    if (
      next.kind === "device" &&
      !devices.find(({ id }) => id === next.id)?.persistentIdentity
    ) {
      if (accessed) {
        setRecentConnections((previous) =>
          [next.id, ...previous.filter((id) => id !== next.id)].slice(0, 32),
        );
      }
      return;
    }
    const session: SessionRoute =
      next.kind === "home"
        ? { kind: "home" }
        : { kind: "device", id: next.id, view: next.view };
    history.current = history.current.then(async () => {
      try {
        store.updateAccess(await saveRoute(session, accessed));
      } catch (reason) {
        setRouteError(errorText(reason));
      }
    });
  }

  // Antes da primeira resposta do inventário (só após uma recarga a rota
  // selecionada é de um periférico nesse momento), a Home exibida é espera:
  // a tela atual continua sendo a selecionada.
  const inventoryPending = !inventory.snapshot && !inventory.error;
  const currentRoute = inventoryPending ? selectedRoute : route;
  // Periférico restaurado à espera do inventário: o layout dele já aparece,
  // vazio, em vez de a Home piscar antes da tela certa.
  const waitingRoute =
    currentRoute.kind === "device" && inventoryPending ? currentRoute : null;
  const screen: Screen = { route: currentRoute, settings: settingsOpen };

  function available({ route: target }: Screen) {
    // Voltar e Avançar só aceitam periféricos confirmados pelo inventário.
    if (target.kind === "home") return true;
    const known = devices.find(({ id }) => id === target.id);
    return known !== undefined && allowsView(known.model, target.view);
  }

  /** Exibe uma tela; o histórico já foi atualizado por quem chamou. */
  function show(next: Screen) {
    // Ir para outra rota encerra a restauração de uma recarga.
    const target = reloadTarget.current;
    if (target && (target.shown || !sameRoute(target.route, next.route))) {
      reloadTarget.current = null;
      stopScroll.current();
    }
    if (panelScroll) setPanelScroll(0);
    if (next.settings && !settingsOpen) {
      settingsContext.current = {
        focus:
          document.activeElement instanceof HTMLElement &&
          document.activeElement !== document.body
            ? document.activeElement
            : null,
        scrollTop: routeContent.current?.scrollTop ?? 0,
      };
    }
    if (
      !settingsOpen &&
      currentRoute.kind === "home" &&
      next.route.kind === "device"
    ) {
      homeContext.current = {
        id: next.route.id,
        scrollTop: routeContent.current?.scrollTop ?? 0,
      };
    }
    // A rota selecionada pode divergir da exibida quando o periférico saiu do
    // inventário e a Home ficou como recuperação; o destino vale para as duas.
    if (!sameRoute(selectedRoute, next.route)) {
      navigate(
        next.route,
        next.route.kind === "device" &&
          (currentRoute.kind !== "device" || currentRoute.id !== next.route.id),
      );
    } else if (next.settings) {
      setRoute(next.route);
    }
    if (next.settings !== settingsOpen) setSettingsOpen(next.settings);
  }

  function record(change: (history: ScreenHistory) => ScreenHistory) {
    screens.current = change(screens.current ?? startHistory(screen));
  }

  function go(next: Screen) {
    record((history) => pushScreen(history, next));
    show(next);
  }

  function goUp(next: Screen) {
    record((history) => returnTo(history, next));
    show(next);
  }

  function openDevice(device: DeviceSnapshot) {
    const next = deviceRoute(device);
    if (next) go({ route: next, settings: false });
  }

  /** Resultado da pesquisa nas Configurações (REF-075). */
  function openDeviceSettings(id: DeviceId) {
    const target = devices.find((item) => item.id === id);
    const next = target && deviceRoute(target);
    if (next) go({ route: { ...next, view: "settings" }, settings: false });
  }

  function chooseDeviceView(view: DeviceView) {
    // À espera do inventário, a tela restaurada fica indicada, mas só muda
    // depois de o periférico ser confirmado; voltar à Home continua valendo.
    if (waitingRoute) return;
    if (
      currentRoute.kind === "device" &&
      currentRoute.view !== view &&
      allowsView(currentRoute.model, view)
    ) {
      go({ route: { ...currentRoute, view }, settings: false });
    }
  }

  function toggleSettings() {
    if (settingsOpen) goUp({ route: currentRoute, settings: false });
    else go({ route: currentRoute, settings: true });
  }

  function returnHome() {
    goUp({ route: homeRoute, settings: false });
  }

  // Esc equivale à seta; o foco restaurado vem sem contorno.
  function escapeSettings() {
    quietReturn.current = true;
    toggleSettings();
  }

  function escapeHome() {
    quietReturn.current = true;
    returnHome();
  }

  // Botões Voltar e Avançar do mouse percorrem o mesmo histórico.
  function walk(step: HistoryStep) {
    const target = stepHistory(
      screens.current ?? startHistory(screen),
      step,
      screen,
      available,
    );
    if (!target) return;
    screens.current = target.history;
    // O foco restaurado na rota vem sem contorno; abrir as Configurações não
    // restaura foco e não deixa a marca pendente para o próximo retorno.
    quietReturn.current = !target.screen.settings;
    show(target.screen);
  }

  // A seta de retorno, Esc e o Voltar do menu de contexto (REF-009) fazem a
  // mesma ação; nula quando não há nível anterior (Home).
  const back = settingsOpen
    ? escapeSettings
    : currentRoute.kind === "device"
      ? escapeHome
      : null;
  useEscapeBack(back);
  useHistoryButtons(walk);
  useReloadKey();
  useReloadMemory(() => ({
    screen: { route: selectedRoute, settings: settingsOpen },
    history: screens.current,
    scroll: {
      // Uma rolagem restaurada ainda não aplicada continua sendo a guardada.
      route:
        reloadTarget.current && !reloadTarget.current.settled
          ? reloadTarget.current.scrollTop
          : settingsOpen
            ? (settingsContext.current?.scrollTop ?? 0)
            : (routeContent.current?.scrollTop ?? 0),
      settings: settingsOpen
        ? panelScroll || (settingsPanel.current?.scrollTop ?? 0)
        : 0,
    },
    home: homeContext.current,
    equalizer: {
      mode: equalizer.snapshot().mode,
      band: equalizer.snapshot().band,
    },
    appearance: {
      theme: effectiveTheme,
      locale,
      motion: reducedMotion ? "off" : "on",
    },
  }));
  // A recarga é um pedido explícito: o inventário é enumerado de novo, sem
  // escrita física, uma vez por documento. Com a detecção automática desligada,
  // é assim que a Home inclui um aparelho ligado depois (REF-085).
  const [reloaded] = useState(documentReloaded);
  const reloadRefreshed = useRef(false);
  const refreshAfterReload = useEffectEvent(() => inventory.refresh());
  useEffect(() => {
    if (!reloaded || reloadRefreshed.current) return;
    reloadRefreshed.current = true;
    refreshAfterReload();
  }, [reloaded]);
  useEffect(() => trackFocusRing(window), []);

  return (
    <div
      className="alloy-window bg-background text-foreground"
      data-outlined={(frame.controls && !frame.maximized) || undefined}
    >
      <TooltipLayer />
      <ContextMenu back={back} />
      <Header
        channel={channel}
        frame={frame}
        effectiveTheme={effectiveTheme}
        pending={store.pending || !store.snapshot}
        onTheme={(next) => void store.change({ theme: next })}
        settingsOpen={settingsOpen}
        notice={<UpdateNotice store={updates} />}
        settingsButton={settingsButton}
        onSettings={toggleSettings}
      />
      {!settingsOpen && (store.error || routeError) && (
        <p className="px-6 py-2 text-sm text-error" role="alert">
          {t((store.error ?? routeError)!)}
        </p>
      )}
      {settingsOpen && (
        <SettingsPage
          store={store}
          updates={updates}
          devices={devices.filter(
            ({ persistentIdentity }) => persistentIdentity,
          )}
          searchDevices={searchDevices}
          reducedMotion={reducedMotion}
          inventorySource={inventory.snapshot?.source}
          channel={channel}
          panelRef={settingsPanel}
          initialScroll={panelScroll}
          onRestored={() => setPanelScroll(0)}
          onOpenDevice={openDeviceSettings}
          onBack={toggleSettings}
        />
      )}
      <div className="route-surface" hidden={settingsOpen}>
        {waitingRoute ? (
          <DeviceLayout
            model={waitingRoute.model}
            view={waitingRoute.view}
            onHome={returnHome}
            onView={chooseDeviceView}
            waiting
          >
            <main ref={routeContent} className="device-scroll" aria-busy="true">
              <div className="astro-page">
                <WaitNotice waiting corner />
              </div>
            </main>
          </DeviceLayout>
        ) : route.kind === "home" ? (
          <main ref={routeContent} className="home-scroll">
            <Home
              snapshot={
                homeView.initializing || (!store.snapshot && store.pending)
                  ? null
                  : snapshot
              }
              loading={
                homeView.initializing ||
                inventory.loading ||
                (!store.snapshot && store.pending)
              }
              inventoryError={inventory.error}
              settings={prefs}
              preferences={[
                ...(preferences ?? []),
                ...recentConnections.map((id, index) => ({
                  id,
                  scope: "unit" as const,
                  customName: null,
                  battery: { mode: "global" as const },
                  keyboard: { mode: "global" as const },
                  highlightKeys: false,
                  appearance: null,
                  picture: null,
                  lastAccess: recentConnections.length - index,
                })),
              ]}
              customOrder={store.snapshot?.customOrder ?? []}
              reducedMotion={reducedMotion}
              view={homeDisplay}
              viewBusy={homeView.busy}
              viewError={homeView.error}
              headingRef={heading}
              onView={(choice) => {
                if (choice !== homeDisplay) void homeView.change(choice);
              }}
              onRefresh={inventory.refresh}
              onOpen={openDevice}
              onReorder={(ids) =>
                store.write((revision) => saveDeviceOrder(ids, revision))
              }
            />
          </main>
        ) : (
          <DeviceLayout
            model={route.model}
            view={route.view}
            onHome={returnHome}
            onView={chooseDeviceView}
          >
            <main ref={routeContent} className="device-scroll">
              {route.view === "equalizer" ? (
                <EqualizerPage
                  library={equalizer}
                  heading={heading}
                  demo={isDemoInventory(inventory.snapshot)}
                  device={device}
                  active={!settingsOpen}
                />
              ) : device?.model === "astro_a50_gen4_pc_xbox" ? (
                <AstroPage
                  key={`${device.id}:${device.generation}`}
                  device={device}
                  settings={route.view === "settings"}
                  visible={!settingsOpen}
                  heading={heading}
                  originalName={
                    original.find(({ id }) => id === device.id)?.displayName ??
                    device.displayName
                  }
                  preferences={preferences?.find(({ id }) => id === device.id)}
                  global={prefs}
                  preferencesBusy={store.pending || !store.snapshot}
                  preferencesError={store.error}
                  onPersonalize={(next) =>
                    store.write((revision) =>
                      personalizeDevice(device.id, next, revision),
                    )
                  }
                  onBattery={(battery) =>
                    store.write((revision) =>
                      saveDeviceBattery(device.id, battery, revision),
                    )
                  }
                  onOpenEqualizer={() => chooseDeviceView("equalizer")}
                />
              ) : device?.model === "redragon_vata_pro_abnt2" ? (
                route.view === "settings" ? (
                  <VataSettings
                    key={device.id}
                    device={device}
                    heading={heading}
                    originalName={
                      original.find(({ id }) => id === device.id)
                        ?.displayName ?? device.displayName
                    }
                    preferences={preferences?.find(
                      ({ id }) => id === device.id,
                    )}
                    global={prefs}
                    preferencesBusy={store.pending || !store.snapshot}
                    preferencesError={store.error}
                    onPersonalize={(next) =>
                      store.write((revision) =>
                        personalizeDevice(device.id, next, revision),
                      )
                    }
                    onKeyboard={(keyboard) =>
                      store.write((revision) =>
                        saveDeviceKeyboard(device.id, keyboard, revision),
                      )
                    }
                    onHighlightKeys={(enabled) =>
                      store.write((revision) =>
                        saveDeviceHighlightKeys(device.id, enabled, revision),
                      )
                    }
                  />
                ) : (
                  <VataLighting
                    key={device.id}
                    device={device}
                    active={!settingsOpen}
                    reducedMotion={reducedMotion}
                    heading={heading}
                    demo={isDemoInventory(inventory.snapshot)}
                    preferences={preferences?.find(
                      ({ id }) => id === device.id,
                    )}
                    global={prefs}
                  />
                )
              ) : device?.model === "logitech_superlight2_dex" ? (
                <DexPage
                  key={`${device.id}:${device.generation}`}
                  settings={route.view === "settings"}
                  device={device}
                  visible={!settingsOpen}
                  heading={heading}
                  originalName={
                    original.find(({ id }) => id === device.id)?.displayName ??
                    device.displayName
                  }
                  preferences={preferences?.find(({ id }) => id === device.id)}
                  global={prefs}
                  preferencesBusy={store.pending || !store.snapshot}
                  preferencesError={store.error}
                  onPersonalize={(next) =>
                    store.write((revision) =>
                      personalizeDevice(device.id, next, revision),
                    )
                  }
                  onBattery={(battery) =>
                    store.write((revision) =>
                      saveDeviceBattery(device.id, battery, revision),
                    )
                  }
                />
              ) : (
                <div
                  className={
                    route.view === "settings" && device
                      ? "device-content device-settings"
                      : "device-content"
                  }
                >
                  {route.view === "settings" && device ? (
                    <DeviceSettingsTop
                      heading={heading}
                      key={device.id}
                      model={route.model}
                      editable={personalizable(
                        device,
                        preferences?.find(({ id }) => id === device.id),
                      )}
                      original={
                        original.find(({ id }) => id === device.id)
                          ?.displayName ?? device.displayName
                      }
                      preferences={preferences?.find(
                        ({ id }) => id === device.id,
                      )}
                      busy={store.pending || !store.snapshot}
                      error={store.error}
                      onSave={(next) =>
                        store.write((revision) =>
                          personalizeDevice(device.id, next, revision),
                        )
                      }
                    />
                  ) : (
                    <DeviceHeader
                      heading={heading}
                      title={deviceViewLabels[route.view]}
                    />
                  )}
                  {(!device || device.connection !== "connected") && (
                    <p className="mt-2 text-muted" role="status">
                      {t("Dispositivo indisponível.")}
                    </p>
                  )}
                  <p className="mt-6 text-muted">
                    {t("Esta visão ainda não foi implementada.")}
                  </p>
                </div>
              )}
            </main>
          </DeviceLayout>
        )}
      </div>
    </div>
  );
}
