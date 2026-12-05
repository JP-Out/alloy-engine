import { LayoutGrid, List } from "lucide-react";
import { useContext, useState, type Ref } from "react";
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
  view: HomeView;
  viewBusy: boolean;
  viewError: Text | null;
  headingRef: Ref<HTMLHeadingElement>;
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
    },
  );
  const connected = devices.filter(
    ({ connection }) => connection === "connected",
  ).length;
  let summary = t("Dados de demonstração");
  if (snapshot && !inventoryError) {
    summary = `${connected} ${t(connected === 1 ? "conectado" : "conectados")} · ${summary}`;
  }
  const custom = order === "custom";

  function move(from: DeviceId, to: DeviceId) {
    const result = moveDevice(
      devices.map(({ id }) => id),
      from,
      to,
    );
    if (result) {
      setReorderMessage(false);
      void onReorder(result).then(setReorderMessage);
    }
  }

  return (
    <section className="home-overview" aria-labelledby="home-heading">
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
          </p>
        </div>
        <div
          className="view-switch"
          role="group"
          aria-label={t("Visualização dos dispositivos")}
          aria-busy={viewBusy}
        >
          {viewOptions.map(({ view: choice, label, icon: Icon }) => (
            <Button
              key={choice}
              variant="ghost"
              size="icon"
              title={t(label)}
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
      {inventoryError && (
        <div className="home-message" role="alert">
          <p>
            {t(
              snapshot
                ? "Não foi possível atualizar o inventário."
                : inventoryError,
            )}
          </p>
          <Button onClick={onRefresh}>{t("Buscar dispositivos")}</Button>
        </div>
      )}
      {!inventoryError && settings?.detectDevices === false && (
        <Button onClick={onRefresh} aria-disabled={loading || undefined}>
          {t("Buscar dispositivos")}
        </Button>
      )}
      {loading && (
        <p className="home-message" role="status">
          {t("Carregando dispositivos…")}
        </p>
      )}
      {!loading && snapshot && devices.length === 0 && (
        <p className="home-message" role="status">
          {t(
            snapshot.devices.length
              ? "Dispositivos desconectados estão ocultos."
              : "Nenhum dispositivo neste cenário.",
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
        <ul
          className="home-inventory"
          data-view={view}
          onFocus={() => {
            if (order === "last_access")
              setHeld((current) => current ?? preferences);
          }}
          onBlur={(event) => {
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
          {devices.map((device, index) => (
            <DeviceCard
              key={device.id}
              device={device}
              onOpen={onOpen}
              reorder={
                custom && devices.length > 1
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
                        const target = devices[index + (previous ? -1 : 1)];
                        if (target) move(device.id, target.id);
                      },
                    }
                  : undefined
              }
            />
          ))}
        </ul>
      )}
    </section>
  );
}
