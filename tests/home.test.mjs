import assert from "node:assert/strict";
import { test } from "node:test";
import {
  batteryFor,
  newestInventory,
  visibleDevices,
} from "../src/features/home/model.ts";
import { allowsView, deviceRoute } from "../src/features/navigation/routes.ts";

const astro = {
  id: "sim-astro-a50-01",
  model: "astro_a50_gen4_pc_xbox",
  displayName: "ASTRO A50",
  connection: "connected",
  transport: "wireless",
  capabilities: [
    {
      id: "battery",
      availability: "available",
      canRead: true,
      freshness: "current",
      value: { kind: "battery_percent", value: 0 },
    },
  ],
};
const vata = {
  id: "sim-vata-pro-01",
  model: "redragon_vata_pro_abnt2",
  displayName: "Redragon VATA PRO",
  connection: "connected",
  transport: "usb",
  capabilities: [],
};

test("aplica a ordem pt-BR e usa a identidade opaca para empates", () => {
  const other = { ...astro, id: "another-astro", displayName: "ÀSTRO a50" };
  const snapshots = [vata, astro, other];
  assert.deepEqual(visibleDevices(snapshots), [other, astro, vata]);
  assert.deepEqual(snapshots, [vata, astro, other]);
});

test("filtra desligados por padrão e mantém o estado de conexão desconhecida", () => {
  const disconnected = { ...vata, connection: "disconnected" };
  const unknown = { ...astro, connection: "unknown" };
  assert.deepEqual(visibleDevices([disconnected, unknown]), [unknown]);
  assert.deepEqual(visibleDevices([disconnected, unknown], true), [
    unknown,
    disconnected,
  ]);
});

test("diferencia zero, ausência de capacidade, falha, desconhecido e indisponível", () => {
  assert.equal(batteryFor(astro), 0);
  assert.equal(batteryFor(vata), null);
  assert.equal(batteryFor({ ...astro, connection: "unknown" }), "unknown");
  assert.equal(
    batteryFor({ ...astro, connection: "disconnected" }),
    "unavailable",
  );
  for (const [availability, expected] of [
    ["temporarily_unavailable", "unavailable"],
    ["communication_failure", "communication_failure"],
    ["unknown", "unknown"],
  ]) {
    const snapshot = {
      ...astro,
      capabilities: [{ ...astro.capabilities[0], availability, value: null }],
    };
    assert.equal(batteryFor(snapshot), expected);
  }
});

test("escolhe a visão inicial por modelo, sem usar o nome como chave", () => {
  assert.deepEqual(deviceRoute({ ...astro, displayName: "Meu fone" }), {
    kind: "device",
    model: astro.model,
    id: astro.id,
    displayName: "Meu fone",
    view: "controls",
  });
  assert.equal(deviceRoute(vata).view, "lighting");
  assert.equal(allowsView(astro.model, "lighting"), false);
  assert.equal(allowsView(vata.model, "controls"), false);
  assert.equal(allowsView(vata.model, "settings"), true);
});

test("candidatos sem suporte só aparecem com a preferência e não abrem rotas", () => {
  const candidate = { ...vata, model: "unknown", recognition: "inconclusive" };
  assert.deepEqual(visibleDevices([astro, candidate]), [astro]);
  assert.equal(
    visibleDevices([astro, candidate], false, {
      locale: "pt-BR",
      order: "category",
      customOrder: [],
      preferences: [],
      showUnsupported: true,
    }).length,
    2,
  );
  assert.equal(deviceRoute(candidate), null);
  assert.equal(allowsView("unknown", "settings"), false);
});

test("publicação completa substitui o snapshot inicial antigo e recupera lacunas", () => {
  const event = { revision: 4, devices: [astro] };
  const initial = { revision: 2, devices: [] };
  assert.deepEqual(newestInventory(event, initial), event);
  const next = { revision: 10, devices: [vata] };
  assert.deepEqual(newestInventory(event, next), next);
  assert.equal(newestInventory(next, { ...next, devices: [astro] }), next);
});
