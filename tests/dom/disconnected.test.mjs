// REF-024: na Home, a foto de um periférico desconectado aparece esmaecida
// (opacidade do Device Card State=Disconnected do Figma), na grade e na lista.
// Sem bateria no desconectado: só o estado de conexão, como no Figma.
// O efeito some ao reconectar, sem remontar a tela, e não alcança conectados,
// conexão desconhecida, o nome, o estado textual nem o nome acessível.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import {
  act,
  clearMocks,
  createAppServer,
  createElement,
  createRoot,
  document,
  inventory,
  mockIPC,
  settings,
  settle,
  vata,
  window,
} from "./support.mjs";

const astro = {
  ...vata,
  id: "astro-1",
  model: "astro_a50_gen4_pc_xbox",
  displayName: "ASTRO A50",
  connection: "disconnected",
  headset: "disconnected",
  transport: "wireless",
  capabilities: [
    {
      id: "battery",
      origin: "hardware",
      evidence: "simulation",
      freshness: "missing",
      availability: "disconnected",
      canRead: false,
      canWrite: false,
      value: null,
    },
  ],
};
const lost = { ...vata, id: "vata-2", connection: "unknown" };
const offline = { ...inventory, devices: [astro, vata, lost] };
const online = {
  ...offline,
  revision: 2,
  devices: [
    {
      ...astro,
      connection: "connected",
      headset: "connected",
      capabilities: [
        {
          ...astro.capabilities[0],
          freshness: "current",
          availability: "available",
          canRead: true,
          value: { kind: "battery_percent", value: 80 },
        },
      ],
    },
    vata,
    lost,
  ],
};

let current = offline;
const responses = {
  get_settings: () => settings,
  list_inventory: () => current,
  refresh_inventory: () => current,
  watch_inventory: () => current,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  set_home_view_preference: ({ request }) => ({
    view: request.view,
    revision: 1,
  }),
  save_session_route: () => [],
};

let server;
let App;
let selector;

before(async () => {
  const css = await readFile(
    new URL("../../src/features/home/home.css", import.meta.url),
    "utf8",
  );
  // A regra precedida do comentário que cita a REF-024.
  const rule = css.match(
    /\/\*(?:(?!\*\/)[\s\S])*?REF-024(?:(?!\*\/)[\s\S])*\*\/\s*([^{]+)\{\s*opacity: 0\.38;\s*\}/,
  );
  assert.ok(rule, "a regra da imagem desconectada existe em home.css");
  selector = rule[1].replace(/\s+/g, " ").trim();
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const card = (id) => document.querySelector(`[data-device-id="${id}"]`);
/** Cartões cuja foto a regra da REF-024 esmaece. */
const faded = () =>
  [...document.querySelectorAll(selector)].map(
    (image) => image.closest("[data-device-id]").dataset.deviceId,
  );
/** Nome acessível e descrição do cartão, lidos pelos atributos ARIA. */
const described = (id) =>
  ["aria-labelledby", "aria-describedby"].map(
    (attribute) =>
      document.getElementById(card(id).getAttribute(attribute))?.textContent,
  );

test("foto esmaecida só no desconectado, na grade e na lista, até reconectar", async () => {
  current = offline;
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  try {
    for (const view of ["Mostrar grade", "Mostrar lista"]) {
      await act(async () => byLabel(view).click());
      await settle();
      assert.equal(byLabel(view).getAttribute("aria-pressed"), "true", view);
      assert.deepEqual(faded(), [astro.id], view);
      // O cartão continua acionável e descreve só a conexão, sem a bateria.
      assert.deepEqual(described(astro.id), ["ASTRO A50", "Desconectado"]);
      assert.equal(described(lost.id)[1], "Desconhecida", view);
      assert.equal(card(astro.id).tagName, "BUTTON");
    }

    const before = card(astro.id);
    current = online;
    await act(async () => byLabel("Buscar dispositivos").click());
    await settle();
    assert.equal(card(astro.id), before, "o cartão não é recriado");
    assert.deepEqual(faded(), [], "a foto volta ao normal ao reconectar");
    assert.equal(described(astro.id)[1], "ConectadoSem fioBateria 80%");
    // REF-064: "Sem fio" só acompanha um headset que responde.
    for (const [headset, power, label, count, text, connecting] of [
      ["connected", "charging", "Carregando", "2 conectados", "Sem fio"],
      ["connected", "docked", "Conectado", "2 conectados", "Sem fio"],
      ["disconnected", null, "Desligado", "1 conectado", ""],
      ["unknown", null, "Sem resposta", "1 conectado", ""],
      ["unknown", null, "Conectando…", "1 conectado", "", true],
    ]) {
      current = {
        ...online,
        revision: current.revision + 1,
        devices: [
          {
            ...online.devices[0],
            headset,
            connecting: connecting ?? false,
            batteryPower: power,
            capabilities: power ? online.devices[0].capabilities : [],
          },
          vata,
          lost,
        ],
      };
      await act(async () => byLabel("Buscar dispositivos").click());
      await settle();
      assert.equal(
        card(astro.id).querySelector(".device-status span span").textContent,
        label,
      );
      const [connection, battery] = card(astro.id).querySelector(
        ".device-status",
      ).children;
      assert.equal(connection.textContent, label + text);
      assert.equal(
        connection.querySelector(".eq-saving") !== null,
        connecting === true,
      );
      if (connecting) assert.equal(battery, undefined, "sem bateria");
      // O aviso da busca (REF-086) fica ao lado, num elemento próprio.
      assert.equal(
        [...document.querySelector(".home-summary").childNodes]
          .filter((node) => node.nodeType === 3)
          .map((node) => node.textContent)
          .join(""),
        count,
      );
    }
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
});
