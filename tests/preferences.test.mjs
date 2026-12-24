// REF-020: nome efetivo central e personalização por unidade ou por modelo.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  effectiveDevices,
  personalizable,
} from "../src/features/settings/preferences.ts";

const unit = (id, generation, extra = {}) => ({
  id,
  model: "astro_a50_gen4_pc_xbox",
  displayName: "ASTRO A50 Wireless Gen 4 PC/Xbox",
  persistentIdentity: false,
  recognition: "recognized",
  connection: "connected",
  generation,
  ...extra,
});
const preference = (id, scope, customName = null) => ({
  id,
  scope,
  customName,
  lastAccess: null,
  battery: { mode: "global" },
  keyboard: { mode: "global" },
  highlightKeys: false,
  appearance: null,
});

test("unidade sem identidade usa o nome salvo no modelo", () => {
  const devices = [unit("live-a-1", 1)];
  const [device] = effectiveDevices(devices, [
    preference("live-a-1", "model", "Fone do João"),
  ]);
  assert.equal(device.displayName, "Fone do João");
  assert.equal(
    personalizable(devices[0], preference("live-a-1", "model")),
    true,
  );
});

test("sem preferência resolvida, não há personalização", () => {
  const device = unit("live-a-1", 1);
  assert.equal(personalizable(device, undefined), false);
  assert.equal(personalizable(device, preference("live-a-1", "unit")), false);
  assert.equal(
    personalizable({ ...device, persistentIdentity: true }, undefined),
    true,
  );
  assert.deepEqual(effectiveDevices([device], []), [device]);
});

test("unidades idênticas compartilham o nome e recebem numeração temporária", () => {
  const devices = [unit("live-a-7", 7), unit("live-a-3", 3)];
  const named = effectiveDevices(devices, [
    preference("live-a-7", "model", "Fone"),
    preference("live-a-3", "model", "Fone"),
  ]);
  assert.deepEqual(
    named.map(({ id, displayName }) => [id, displayName]),
    [
      ["live-a-7", "Fone (2)"],
      ["live-a-3", "Fone (1)"],
    ],
  );
  const original = effectiveDevices(devices, [
    preference("live-a-7", "model"),
    preference("live-a-3", "model"),
  ]);
  assert.equal(original[1].displayName, "ASTRO A50 Wireless Gen 4 PC/Xbox (1)");
});

test("unidades com identidade própria não são numeradas", () => {
  const devices = [
    unit("sim-1", 1, { persistentIdentity: true }),
    unit("sim-2", 2, { persistentIdentity: true }),
  ];
  const named = effectiveDevices(devices, [
    preference("sim-1", "unit", "A"),
    preference("sim-2", "unit", "A"),
  ]);
  assert.deepEqual(
    named.map(({ displayName }) => displayName),
    ["A", "A"],
  );
});

test("sem reconhecimento válido, nem a identidade persistente libera", () => {
  const device = unit("sim-1", 1, {
    persistentIdentity: true,
    recognition: "inconclusive",
  });
  assert.equal(personalizable(device, undefined), false);
  assert.equal(personalizable(device, preference("sim-1", "model")), false);
});

test("a conexão anterior desconectada não numera a unidade ativa", () => {
  const devices = [
    unit("live-a-1", 1, { connection: "disconnected" }),
    unit("live-a-2", 2),
  ];
  const named = effectiveDevices(devices, [
    preference("live-a-1", "model", "Fone"),
    preference("live-a-2", "model", "Fone"),
  ]);
  assert.deepEqual(
    named.map(({ displayName }) => displayName),
    ["Fone", "Fone"],
  );
});

test("conexão desconhecida também não conta para a numeração", () => {
  const devices = [
    unit("live-a-1", 1, { connection: "unknown" }),
    unit("live-a-2", 2),
  ];
  const named = effectiveDevices(devices, [
    preference("live-a-1", "model", "Fone"),
    preference("live-a-2", "model", "Fone"),
  ]);
  assert.equal(named[1].displayName, "Fone");
});
