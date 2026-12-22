// REF-001: os cartões da Home não repetem o nome visível num tooltip. O nome
// acessível continua vindo do título do cartão, e os tooltips dos controles
// só com ícone (Buscar dispositivos, grade e lista) permanecem.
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
  headset: "connected",
  transport: "wireless",
};
const devices = { ...inventory, devices: [astro, vata] };

const responses = {
  get_settings: () => settings,
  list_inventory: () => devices,
  refresh_inventory: () => devices,
  watch_inventory: () => devices,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  set_home_view_preference: ({ request }) => ({
    view: request.view,
    revision: 1,
  }),
  save_session_route: () => [],
};

let server;
let App;
let root;
let container;

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const cards = () => [...document.querySelectorAll("[data-device-id]")];
/** Nome acessível do cartão, lido do elemento apontado por aria-labelledby. */
const accessibleName = (card) =>
  document.getElementById(card.getAttribute("aria-labelledby"))?.textContent;
/** Dicas (`title` nativo ou `data-tooltip`) do cartão e do que ele contém. */
const titles = (card) =>
  [card, ...card.querySelectorAll("[title], [data-tooltip]")]
    .map(
      (element) =>
        element.getAttribute("title") ?? element.getAttribute("data-tooltip"),
    )
    .filter((title) => title !== null);

test("cartões sem tooltip com o nome, na grade e na lista", async () => {
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  try {
    for (const view of ["Mostrar grade", "Mostrar lista"]) {
      await act(async () => byLabel(view).click());
      await settle();
      assert.equal(byLabel(view).getAttribute("aria-pressed"), "true", view);
      assert.deepEqual(
        cards().map((card) => [
          card.dataset.deviceId,
          accessibleName(card),
          titles(card),
        ]),
        [
          [astro.id, astro.displayName, []],
          [vata.id, vata.displayName, []],
        ],
        view,
      );
    }
    // Os controles só com ícone mantêm o tooltip.
    for (const label of [
      "Buscar dispositivos",
      "Mostrar grade",
      "Mostrar lista",
    ])
      assert.equal(byLabel(label)?.getAttribute("data-tooltip"), label);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
});
