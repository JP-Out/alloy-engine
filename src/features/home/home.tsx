import { LayoutGrid, List, RefreshCw } from "lucide-react";
import {
  useContext,
  useLayoutEffect,
  useRef,
  useState,
  type RefObject,
} from "react";
import { Button } from "../../components/ui/button";
import type {
  DeviceId,
  DeviceSnapshot,
  GlobalSettings,
  HomeView,
  InventorySnapshot,
  LocalDevicePreference,
} from "../../lib/contracts";
import { LocaleContext, useText, type Text } from "../../lib/i18n";
import { PageMotion, signalReload, WaitNotice } from "../../lib/wait";
import { CardMotion } from "./card-motion";
import { DeviceCard } from "./device-card";
import { moveDevice, visibleDevices } from "./model";

const viewOptions = [
  { view: "grid", label: "Mostrar grade", icon: LayoutGrid },
  { view: "list", label: "Mostrar lista", icon: List },
] as const;

interface HomeProps {
  snapshot: InventorySnapshot | null;
  loading: boolean;
  inventoryError: Text | null;
  settings: GlobalSettings | undefined;
  preferences: LocalDevicePreference[];
  customOrder: DeviceId[];
  reducedMotion: boolean;
  view: HomeView;
  viewBusy: boolean;
  viewError: Text | null;
  headingRef: RefObject<HTMLHeadingElement | null>;
  onView: (view: HomeView) => void;
  onRefresh: () => void;
  onOpen: (device: DeviceSnapshot) => void;
  onReorder: (order: DeviceId[]) => Promise<boolean>;
}

export function Home({
  snapshot,
  loading,
  inventoryError,
  settings,
  preferences,
  customOrder,
  reducedMotion,
  view,
  viewBusy,
  viewError,
  headingRef,
  onView,
  onRefresh,
  onOpen,
  onReorder,
}: HomeProps) {
  const t = useText();
  const locale = useContext(LocaleContext);
  const root = useRef<HTMLElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const focusedCard = useRef<DeviceId | null>(null);
  const [reorderMessage, setReorderMessage] = useState(false);
  const [held, setHeld] = useState<LocalDevicePreference[] | null>(null);
  const order = settings?.deviceOrder ?? "name_asc";
  const devices = visibleDevices(
    snapshot?.devices ?? [],
    settings?.showDisconnected,
    {
      order,
      locale,
      preferences:
        order === "last_access" ? (held ?? preferences) : preferences,
      customOrder,
      showUnsupported: settings?.showUnsupported,
    },
  );
  const connected = devices.filter(
    ({ connection, headset }) =>
      connection === "connected" &&
      (headset == null || headset === "connected"),
  ).length;
  const simulated = snapshot?.source === "simulation";
  const discovery = snapshot?.discovery;
  const failure =
    inventoryError ??
    (discovery === "failed"
      ? "Não foi possível carregar os dispositivos."
      : discovery === "unavailable"
        ? "Serviço de descoberta indisponível."
        : discovery === "degraded"
          ? "Monitoramento limitado. Você pode buscar dispositivos manualmente."
          : null);
  const summary =
    snapshot && (!failure || devices.length > 0)
      ? `${connected} ${t(connected === 1 ? "conectado" : "conectados")}`
      : "";
  const reorderable = devices.filter(
    ({ persistentIdentity }) => persistentIdentity,
  );
  const custom = order === "custom" && reorderable.length > 1;

  useLayoutEffect(() => {
    if (
      focusedCard.current &&
      !devices.some(({ id }) => id === focusedCard.current)
    ) {
      if (document.hasFocus() && document.activeElement === document.body) {
        headingRef.current?.focus({ preventScroll: true });
      }
      focusedCard.current = null;
    }
  }, [devices, headingRef]);

  function move(from: DeviceId, to: DeviceId) {
    const result = moveDevice(
      reorderable.map(({ id }) => id),
      from,
      to,
    );
    if (result) {
      setReorderMessage(false);
      void onReorder(result).then(setReorderMessage);
    }
  }

  const refresh = () => {
    signalReload();
    onRefresh();
  };

  return (
    <section
      ref={root}
      className="home-overview"
      aria-labelledby="home-heading"
    >
      <PageMotion root={root} notices={`${failure}|${viewError}`} />
      <div className="home-overview-heading">
        <div className="min-w-0">
          <h1
            id="home-heading"
            ref={headingRef}
            tabIndex={-1}
            className="text-brand font-semibold"
          >
            {t("Dispositivos")}
          </h1>
          <p className="home-summary">
            {connected > 0 && !inventoryError && (
              <span
                className="size-1.5 shrink-0 rounded-full bg-brand-blue"
                aria-hidden
              />
            )}
            {summary}
            {snapshot && simulated && <span>{t("Demonstração")}</span>}
            <WaitNotice waiting={loading} text="Buscando dispositivos…" />
          </p>
        </div>
        <div
          className="view-switch"
          role="group"
          aria-label={t("Visualização dos dispositivos")}
          aria-busy={viewBusy}
        >
          {snapshot?.source === "system" && !failure && (
            <Button
              variant="ghost"
              size="icon"
              data-tooltip={t("Buscar dispositivos")}
              aria-label={t("Buscar dispositivos")}
              aria-disabled={loading || undefined}
              onClick={() => {
                if (!loading) refresh();
              }}
            >
              <RefreshCw size={18} aria-hidden />
            </Button>
          )}
          {viewOptions.map(({ view: choice, label, icon: Icon }) => (
            <Button
              key={choice}
              variant="ghost"
              size="icon"
              data-tooltip={t(label)}
              aria-label={t(label)}
              aria-pressed={choice === view}
              aria-disabled={viewBusy || undefined}
              onClick={() => onView(choice)}
            >
              <Icon size={18} aria-hidden />
            </Button>
          ))}
        </div>
      </div>
      {viewError && (
        <p role="alert" className="text-sm text-error">
          {t(viewError)}
        </p>
      )}
      {failure && (
        <div
          className="home-message"
          role={discovery === "degraded" ? "status" : "alert"}
        >
          <p>{t(failure)}</p>
          <Button onClick={refresh}>{t("Buscar dispositivos")}</Button>
        </div>
      )}
      {!failure && simulated && settings?.detectDevices === false && (
        <Button onClick={refresh} aria-disabled={loading || undefined}>
          {t("Buscar dispositivos")}
        </Button>
      )}
      {!loading && !failure && snapshot && devices.length === 0 && (
        <p className="home-message" role="status">
          {t(
            snapshot.devices.length
              ? snapshot.devices.every(
                  ({ connection }) => connection === "disconnected",
                )
                ? "Dispositivos desconectados estão ocultos."
                : "Nenhum dispositivo corresponde às preferências de exibição."
              : simulated
                ? "Nenhum dispositivo neste cenário."
                : "Nenhum dispositivo encontrado.",
          )}
        </p>
      )}
      {custom && devices.length > 1 && (
        <p className="text-sm text-muted">
          {t("Arraste os dispositivos ou use Alt + setas para reordenar.")}
        </p>
      )}
      {reorderMessage && custom && (
        <span className="sr-only" role="status">
          {t("Ordem atualizada.")}
        </span>
      )}
      {devices.length > 0 && (
        <CardMotion
          list={list}
          still={reducedMotion}
          layout={`${view}|${devices.map(({ id }) => id).join("|")}`}
        >
          <ul
            ref={list}
            className="home-inventory"
            data-view={view}
            onFocus={(event) => {
              if (event.target instanceof HTMLButtonElement) {
                focusedCard.current = event.target.dataset.deviceId ?? null;
              }
              if (order === "last_access")
                setHeld((current) => current ?? preferences);
            }}
            onBlur={(event) => {
              if (
                event.relatedTarget &&
                !event.currentTarget.contains(event.relatedTarget)
              ) {
                focusedCard.current = null;
              }
              if (
                !event.currentTarget.contains(event.relatedTarget) &&
                !event.currentTarget.matches(":hover")
              )
                setHeld(null);
            }}
            onPointerEnter={() => {
              if (order === "last_access")
                setHeld((current) => current ?? preferences);
            }}
            onPointerLeave={(event) => {
              if (!event.currentTarget.contains(document.activeElement))
                setHeld(null);
            }}
          >
            {devices.map((device) => (
              <DeviceCard
                key={device.id}
                device={device}
                appearance={
                  preferences.find(({ id }) => id === device.id)?.appearance
                }
                picture={
                  preferences.find(({ id }) => id === device.id)?.picture
                }
                onOpen={onOpen}
                reorder={
                  custom && device.persistentIdentity
                    ? {
                        start: (event) => {
                          event.dataTransfer.effectAllowed = "move";
                          event.dataTransfer.setData(
                            "application/x-alloy-device",
                            device.id,
                          );
                        },
                        drop: (event) => {
                          const source = event.dataTransfer.getData(
                            "application/x-alloy-device",
                          );
                          if (source) {
                            event.preventDefault();
                            move(source, device.id);
                          }
                        },
                        keyboard: (event) => {
                          if (!event.altKey) return;
                          const previous = ["ArrowUp", "ArrowLeft"].includes(
                            event.key,
                          );
                          const next = ["ArrowDown", "ArrowRight"].includes(
                            event.key,
                          );
                          if (!previous && !next) return;
                          event.preventDefault();
                          const index = reorderable.findIndex(
                            ({ id }) => id === device.id,
                          );
                          const target =
                            reorderable[index + (previous ? -1 : 1)];
                          if (target) move(device.id, target.id);
                        },
                      }
                    : undefined
                }
              />
            ))}
          </ul>
        </CardMotion>
      )}
    </section>
  );
}
