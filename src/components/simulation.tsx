import { useEffect, useState } from "react";
import type {
  Capability,
  InventorySnapshot,
  SimulationScenario,
} from "../lib/contracts";
import { describeError, loadInventory } from "../lib/ipc";
import { Button } from "./ui/button";

const scenarios: readonly { id: SimulationScenario; label: string }[] = [
  { id: "present", label: "Presença" },
  { id: "absent", label: "Ausência" },
  { id: "unavailable", label: "Indisponibilidade" },
  { id: "failure", label: "Falha" },
];

type Result =
  | { state: "loading" }
  | { state: "loaded"; snapshot: InventorySnapshot }
  | { state: "failed"; message: string };

function capabilitySummary(capability: Capability) {
  if (!capability.value) {
    return capability.availability === "disconnected"
      ? "Sem conexão"
      : "Indisponível";
  }
  const { kind, value } = capability.value;
  return kind === "battery_percent" ? `${value}%` : value;
}

export function Simulation() {
  const [scenario, setScenario] = useState<SimulationScenario>("present");
  const [result, setResult] = useState<Result>({ state: "loading" });

  useEffect(() => {
    let current = true;
    loadInventory(scenario).then(
      (snapshot) => {
        if (current) setResult({ state: "loaded", snapshot });
      },
      (error: unknown) => {
        if (current)
          setResult({
            state: "failed",
            message: describeError(
              error,
              "Não foi possível consultar a simulação.",
            ),
          });
      },
    );
    return () => {
      current = false;
    };
  }, [scenario]);

  return (
    <section
      aria-labelledby="simulation-heading"
      className="mx-auto w-full max-w-4xl rounded-card border border-outline bg-surface p-6"
    >
      <h1 id="simulation-heading" className="text-view font-semibold">
        Inventário simulado
      </h1>
      <p className="mt-1 text-sm text-muted">Dados de demonstração</p>
      <div
        className="my-5 flex flex-wrap gap-2"
        role="group"
        aria-label="Cenário de simulação"
      >
        {scenarios.map(({ id, label }) => (
          <Button
            key={id}
            aria-pressed={id === scenario}
            onClick={() => {
              if (id === scenario) return;
              setResult({ state: "loading" });
              setScenario(id);
            }}
          >
            {label}
          </Button>
        ))}
      </div>
      {result.state === "loading" && (
        <p role="status" className="text-muted">
          Consultando a simulação…
        </p>
      )}
      {result.state === "failed" && (
        <p role="alert" className="text-error">
          {result.message}
        </p>
      )}
      {result.state === "loaded" &&
        (result.snapshot.devices.length === 0 ? (
          <p role="status" className="text-muted">
            Nenhum dispositivo neste cenário.
          </p>
        ) : (
          <ul className="divide-y divide-outline rounded-control border border-outline">
            {result.snapshot.devices.map((device) => (
              <li
                key={device.id}
                className="grid gap-2 px-4 py-3 sm:grid-cols-[minmax(0,1fr)_auto]"
              >
                <div className="min-w-0">
                  <h2 className="text-device font-semibold break-words">
                    {device.displayName}
                  </h2>
                  <p className="text-sm text-muted">
                    {device.connection === "connected"
                      ? "Conectado na simulação"
                      : "Desconectado na simulação"}
                  </p>
                </div>
                <dl className="flex flex-wrap items-center gap-2 text-sm">
                  {device.capabilities.map((capability) => (
                    <div key={capability.id} className="flex gap-2">
                      <dt className="text-muted">
                        {capability.id === "battery" ? "Bateria" : "Efeito"}
                      </dt>
                      <dd className="font-medium">
                        {capabilitySummary(capability)}
                      </dd>
                    </div>
                  ))}
                </dl>
              </li>
            ))}
          </ul>
        ))}
    </section>
  );
}
