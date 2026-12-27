// REF-085: a Home não tem mais o botão de buscar dispositivos. Os aparelhos
// chegam, saem e voltam pelo inventário publicado, e a busca manual só aparece
// no aviso de falha da descoberta.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import {
  act,
  clearMocks,
  createAppServer,
  createElement,
  createRoot,
  document,
  inventory,
  inventoryFeed,
  mockIPC,
  settings,
  settle,
  vata,
  window,
} from "./support.mjs";

let server;
let App;

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

const overview = () => document.querySelector(".home-overview");
/** Botões da Home fora dos cartões, pelo nome acessível. */
const controls = () =>
  [...overview().querySelectorAll("button:not([data-device-id])")].map(
    (button) => button.getAttribute("aria-label") ?? button.textContent.trim(),
  );
const cards = () =>
  [...document.querySelectorAll("[data-device-id]")].map(
    (card) => card.dataset.deviceId,
  );
const views = ["Mostrar grade", "Mostrar lista"];

async function mount({ first, detectDevices = true, refresh }, run) {
  const stored = structuredClone(settings);
  stored.settings.detectDevices = detectDevices;
  let current = { ...inventory, ...first };
  const feed = inventoryFeed(() => current);
  const calls = [];
  const responses = {
    get_settings: () => stored,
    list_inventory: () => current,
    watch_inventory: feed.watch,
    refresh_inventory: () => {
      current = { ...inventory, ...refresh };
      return current;
    },
    get_home_view_preference: () => ({ view: "grid", revision: 0 }),
    save_session_route: () => [],
  };
  mockIPC((command, args) => {
    calls.push(command);
    return responses[command]?.(args) ?? null;
  });
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  try {
    await run({
      refreshes: () => calls.filter((name) => name === "refresh_inventory"),
      publish: async (next) => {
        current = { ...inventory, ...next };
        await feed.publish();
        await settle();
      },
    });
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

for (const source of ["system", "simulation"])
  for (const detectDevices of [true, false])
    test(`só grade e lista (${source}, detecção ${detectDevices ? "ligada" : "desligada"})`, () =>
      mount({ first: { source }, detectDevices }, async () => {
        assert.deepEqual(controls(), views);
      }));

test("aparelho ligado, desligado e reconectado aparece sem busca", () =>
  mount({ first: { devices: [] } }, async ({ publish, refreshes }) => {
    assert.deepEqual(cards(), []);
    await publish({ revision: 2 });
    assert.deepEqual(cards(), [vata.id]);
    await publish({
      revision: 3,
      devices: [{ ...vata, connection: "disconnected" }],
    });
    assert.match(overview().textContent, /Desconectado/);
    await publish({
      revision: 4,
      devices: [{ ...vata, id: "vata-2", generation: 2 }],
    });
    assert.deepEqual(cards(), ["vata-2"]);
    assert.doesNotMatch(overview().textContent, /Desconectado/);
    assert.deepEqual(controls(), views);
    assert.deepEqual(refreshes(), [], "nenhuma busca foi pedida");
  }));

for (const discovery of ["failed", "unavailable", "degraded"])
  test(`descoberta ${discovery}: o aviso oferece a busca e some ao recuperar`, () =>
    mount(
      { first: { discovery, devices: [] }, refresh: { revision: 2 } },
      async ({ refreshes }) => {
        assert.deepEqual(controls(), [...views, "Buscar dispositivos"]);
        const button = overview().querySelector(".home-message button");
        await act(async () => button.click());
        await settle();
        assert.equal(refreshes().length, 1);
        assert.deepEqual(cards(), [vata.id]);
        assert.deepEqual(controls(), views);
      },
    ));
