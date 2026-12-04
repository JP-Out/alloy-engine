import { LayoutGrid, List } from "lucide-react";
import type { Ref } from "react";
import { Button } from "../../components/ui/button";
import type {
  DeviceSnapshot,
  HomeView,
  InventorySnapshot,
} from "../../lib/contracts";
import { DeviceCard } from "./device-card";
import { visibleDevices } from "./model";

const viewOptions = [
  { view: "grid", label: "Mostrar grade", icon: LayoutGrid },
  { view: "list", label: "Mostrar lista", icon: List },
] as const;

interface HomeProps {
  snapshot: InventorySnapshot | null;
  loading: boolean;
  inventoryError: string | null;
  view: HomeView;
  viewBusy: boolean;
  viewError: string | null;
  headingRef: Ref<HTMLHeadingElement>;
  onView: (view: HomeView) => void;
  onRefresh: () => void;
  onOpen: (device: DeviceSnapshot) => void;
}

export function Home({
  snapshot,
  loading,
  inventoryError,
  view,
  viewBusy,
  viewError,
  headingRef,
  onView,
  onRefresh,
  onOpen,
}: HomeProps) {
  const devices = visibleDevices(snapshot?.devices ?? []);
  const connected = devices.filter(
    ({ connection }) => connection === "connected",
  ).length;
  let summary = "Dados de demonstração";
  if (snapshot && !inventoryError) {
    summary = `${connected} ${connected === 1 ? "conectado" : "conectados"} · ${summary}`;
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
            Dispositivos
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
          aria-label="Visualização dos dispositivos"
          aria-busy={viewBusy}
        >
          {viewOptions.map(({ view: choice, label, icon: Icon }) => (
            <Button
              key={choice}
              variant="ghost"
              size="icon"
              title={label}
              aria-label={label}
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
          {viewError}
        </p>
      )}
      {inventoryError && (
        <div className="home-message" role="alert">
          <p>
            {snapshot
              ? "Não foi possível atualizar o inventário."
              : inventoryError}
          </p>
          <Button onClick={onRefresh}>Buscar dispositivos</Button>
        </div>
      )}
      {loading && (
        <p className="home-message" role="status">
          Carregando dispositivos…
        </p>
      )}
      {!loading && snapshot && devices.length === 0 && (
        <p className="home-message" role="status">
          {snapshot.devices.length
            ? "Dispositivos desconectados estão ocultos."
            : "Nenhum dispositivo neste cenário."}
        </p>
      )}
      {devices.length > 0 && (
        <ul className="home-inventory" data-view={view}>
          {devices.map((device) => (
            <DeviceCard key={device.id} device={device} onOpen={onOpen} />
          ))}
        </ul>
      )}
    </section>
  );
}
