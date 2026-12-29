import assert from "node:assert/strict";
import { test } from "node:test";
import {
  dpiIndex,
  dpiText,
  dpiValues,
  mouseState,
  saveView,
} from "../src/features/dex/model.ts";

const ranges = [
  [100, 200, 1],
  [200, 500, 2],
  [500, 1000, 5],
  [1000, 2000, 10],
  [2000, 5000, 20],
  [5000, 10000, 50],
  [10000, 20000, 100],
  [20000, 32000, 125],
  [32000, 44000, 200],
].map(([from, to, step]) => ({ from, to, step }));
const values = dpiValues(ranges);

const level = (pending = false) => ({ x: 800, y: 800, lod: 2, pending });
const settings = (changes = {}) => ({
  levels: [level(), level()],
  selected: 0,
  rate: 1000,
  ratePending: false,
  rates: [125, 250, 500, 1000],
  savable: false,
  ...changes,
});

test("a escala tem os 957 valores do mouse, sem repetir as pontas das faixas", () => {
  assert.equal(values.length, 957);
  assert.deepEqual([values[0], values.at(-1)], [100, 44000]);
  assert.ok(
    values.every((value, index) => !index || value > values[index - 1]),
  );
  // Posições medidas no protótipo aprovado.
  const position = (value) => dpiIndex(value, values) / (values.length - 1);
  assert.equal(position(800).toFixed(3), "0.324");
  assert.equal(position(1650).toFixed(3), "0.434");
  assert.equal(values[dpiIndex(1210, values)], 1210);
});

test("eixos diferentes aparecem os dois", () => {
  const format = new Intl.NumberFormat("pt-BR");
  assert.equal(dpiText(1650, 1650, format), "1.650 DPI");
  assert.equal(dpiText(1650, 1700, format), "1.650 / 1.700 DPI");
});

test("o receptor presente não indica mouse conectado", () => {
  const device = { connection: "connected", headset: "connected" };
  assert.equal(mouseState(device, null), "connected");
  assert.equal(mouseState(device, { link: "receiver" }), "connected");
  assert.equal(mouseState(device, { link: null }), "unanswered");
  assert.equal(
    mouseState({ ...device, headset: "unknown" }, null),
    "unanswered",
  );
  assert.equal(
    mouseState({ ...device, connection: "disconnected" }, { link: "cable" }),
    "disconnected",
  );
});

test("o estado da gravação segue o que está pendente e o que é comprovado", () => {
  const view = (changes, save = "idle", saved = false) =>
    saveView({ settings: settings(changes), save }, saved);
  const quiet = { state: null, allowed: false, blocked: null };
  assert.deepEqual(saveView(null, false), quiet);
  assert.deepEqual(view({}), quiet);
  assert.equal(view({}, "idle", true).state, "saved");

  const rate = { ratePending: true, savable: true };
  assert.deepEqual(view(rate), {
    state: "unsaved",
    allowed: true,
    blocked: null,
  });
  // "Gravado" não esconde o que continua pendente.
  assert.equal(view(rate, "idle", true).state, "unsaved");
  assert.equal(view(rate, "failed").state, "failed");
  assert.equal(view(rate, "failed").allowed, true);
  // REF-092: o motivo fica no aviso, e o ajuste segue como não gravado.
  assert.deepEqual(view(rate, "low_battery"), view(rate));
  assert.equal(view(rate, "saving").allowed, false);

  const unproven = { levels: [level(), level(true)] };
  assert.deepEqual(view(unproven), {
    state: "unsaved",
    allowed: false,
    blocked: "Operação em validação.",
  });
  assert.deepEqual(view(rate, "unconfirmed"), {
    state: "unconfirmed",
    allowed: false,
    blocked: "Operação bloqueada por segurança.",
  });
});
