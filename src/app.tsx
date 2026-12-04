import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Header } from "./components/header";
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
  type DeviceView,
  type Route,
} from "./features/navigation/routes";
import type {
  DeviceId,
  DeviceSnapshot,
  Theme,
  ThemePreference,
} from "./lib/contracts";
import {
  describeError,
  isStaleRevision,
  loadTheme,
  saveTheme,
} from "./lib/ipc";

const systemLight = "(prefers-color-scheme: light)";
function subscribeSystemTheme(onChange: () => void) {
  const query = window.matchMedia(systemLight);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}
function isSystemLight() {
  return window.matchMedia(systemLight).matches;
}

export function App() {
  const [preference, setPreference] = useState<ThemePreference | null>(null);
  const [pending, setPending] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [route, setRoute] = useState<Route>(homeRoute);
  const routeContent = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const homeContext = useRef<{ id: DeviceId; scrollTop: number } | null>(null);
  const inventory = useHomeInventory();
  const homeView = useHomeViewPreference();
  const device =
    route.kind === "device"
      ? inventory.snapshot?.devices.find(({ id }) => id === route.id)
      : undefined;
  const light = useSyncExternalStore(subscribeSystemTheme, isSystemLight);
  const theme = preference?.theme ?? "system";
  const effectiveTheme =
    theme === "system" ? (light ? "light" : "dark") : theme;

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = effectiveTheme;
  }, [effectiveTheme]);

  useLayoutEffect(() => {
    const content = routeContent.current;
    if (!content) return;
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
    (card ?? heading.current)?.focus({ preventScroll: true });
    homeContext.current = null;
  }, [route]);

  function openDevice(device: DeviceSnapshot) {
    homeContext.current = {
      id: device.id,
      scrollTop: routeContent.current?.scrollTop ?? 0,
    };
    setRoute(deviceRoute(device));
  }

  function chooseDeviceView(view: DeviceView) {
    if (
      route.kind === "device" &&
      route.view !== view &&
      allowsView(route.model, view)
    ) {
      setRoute({ ...route, view });
    }
  }

  useEffect(() => {
    let current = true;
    loadTheme()
      .then(
        (value) => {
          if (current) setPreference(value);
        },
        (reason: unknown) => {
          if (current)
            setError(
              describeError(reason, "Não foi possível carregar o tema."),
            );
        },
      )
      .finally(() => {
        if (current) setPending(false);
      });
    return () => {
      current = false;
    };
  }, []);

  async function changeTheme(next: Theme) {
    if (pending || next === preference?.theme) return;
    setPending(true);
    setError(null);

    try {
      const current = preference ?? (await loadTheme());
      setPreference(
        await saveTheme({ theme: next, expectedRevision: current.revision }),
      );
    } catch (reason) {
      setError(describeError(reason, "Não foi possível salvar o tema."));
      if (isStaleRevision(reason)) {
        try {
          setPreference(await loadTheme());
        } catch (refreshError) {
          setError(
            describeError(refreshError, "Não foi possível recarregar o tema."),
          );
        }
      }
    } finally {
      setPending(false);
    }
  }

  return (
    <div className="alloy-window bg-background text-foreground">
      <Header
        theme={theme}
        effectiveTheme={effectiveTheme}
        pending={pending}
        onTheme={changeTheme}
      />
      {error && (
        <p role="alert" className="px-6 py-2 text-sm text-error">
          {error}
        </p>
      )}
      {route.kind === "home" ? (
        <main ref={routeContent} className="home-scroll">
          <Home
            snapshot={homeView.initializing ? null : inventory.snapshot}
            loading={homeView.initializing || inventory.loading}
            inventoryError={inventory.error}
            view={homeView.view}
            viewBusy={homeView.busy}
            viewError={homeView.error}
            headingRef={heading}
            onView={homeView.change}
            onRefresh={inventory.refresh}
            onOpen={openDevice}
          />
        </main>
      ) : (
        <DeviceLayout
          model={route.model}
          view={route.view}
          onHome={() => setRoute(homeRoute)}
          onView={chooseDeviceView}
        >
          <main ref={routeContent} className="device-scroll">
            <div className="device-content">
              <h1
                ref={heading}
                tabIndex={-1}
                className="text-view font-semibold"
              >
                {deviceViewLabels[route.view]}
              </h1>
              <p className="mt-1 text-muted">
                {device?.displayName ?? route.displayName}
              </p>
              {(!device || device.connection !== "connected") && (
                <p className="mt-2 text-muted" role="status">
                  Dispositivo indisponível.
                </p>
              )}
              <p className="mt-6 text-muted">
                Esta visão ainda não foi implementada.
              </p>
            </div>
          </main>
        </DeviceLayout>
      )}
    </div>
  );
}
