// REF-027: o ícone USB é o tridente vertical do Figma ("USB · Tridente"), não o
// `Usb` diagonal da Lucide, nos dois pontos em que aparece: a conexão por cabo
// dos cartões da Home e a categoria Dispositivos das Configurações. Tamanho,
// traço e ocultação para leitores de tela continuam os mesmos.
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
  capabilities: [
    {
      id: "battery",
      availability: "available",
      canRead: true,
      freshness: "current",
      value: { kind: "battery_percent", value: 99 },
    },
  ],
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

/** Traço do tridente (haste, seta e ramos), como no vetor do Figma. */
const TRIDENT =
  "M12 18.75V3M9 6l3-3 3 3M12 15H9a3.5 3.5 0 0 1-3.5-3.5v-.75M12 12h3.5a3 3 0 0 0 3-3v-.5";
/** Diagonal do `Usb` da Lucide, que não deve mais aparecer. */
const LUCIDE_USB = "M4.7 19.3 19 5";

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

const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const paths = (svg) =>
  [...svg.querySelectorAll("path")].map((path) => path.getAttribute("d"));
/** Resumo do ícone: traços, tamanho, espessura e ocultação. */
const describe = (svg) => ({
  trident: paths(svg).includes(TRIDENT),
  circles: svg.querySelectorAll("circle").length,
  rects: svg.querySelectorAll("rect").length,
  size: [svg.getAttribute("width"), svg.getAttribute("height")],
  stroke: svg.getAttribute("stroke"),
  strokeWidth: svg.getAttribute("stroke-width"),
  hidden: svg.getAttribute("aria-hidden"),
});
const noLucideUsb = () =>
  assert.equal(
    document.querySelector(`path[d="${LUCIDE_USB}"]`),
    null,
    "o Usb diagonal da Lucide não aparece",
  );

test("tridente na conexão por cabo dos cartões e na categoria Dispositivos", async () => {
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  const icon = { trident: true, circles: 2, rects: 1, hidden: "true" };
  try {
    for (const view of ["Mostrar grade", "Mostrar lista"]) {
      await act(async () => byLabel(view).click());
      await settle();
      const status = (id) =>
        document.querySelector(`[data-device-id="${id}"] .device-status svg`);
      assert.deepEqual(
        describe(status(vata.id)),
        {
          ...icon,
          size: ["16", "16"],
          stroke: "currentColor",
          strokeWidth: "2",
        },
        view,
      );
      for (const [id, labels] of [
        [astro.id, ["Conectado", "Sem fio", "Bateria 99%"]],
        [vata.id, ["Conectado", "USB"]],
      ]) {
        const row = document.querySelector(
          `[data-device-id="${id}"] .device-status`,
        );
        const [connection, ...details] = row.children;
        const [icon, ...texts] = connection.children;
        assert.equal(icon, status(id), view);
        assert.equal(texts.length, 2, view);
        assert.deepEqual(
          [...texts, ...details].map((item) => item.textContent),
          labels,
          view,
        );
      }
      // A conexão sem fio continua com o ícone de rádio.
      assert.equal(describe(status(astro.id)).trident, false, view);
      noLucideUsb();
    }

    await act(async () => byLabel("Configurações").click());
    await settle();
    const category = [
      ...document.querySelectorAll(".settings-categories button"),
    ].find((button) => button.textContent.trim() === "Dispositivos");
    assert.ok(category, "categoria Dispositivos");
    assert.deepEqual(describe(category.querySelector("svg")), {
      ...icon,
      size: ["18", "18"],
      stroke: "currentColor",
      strokeWidth: "2",
    });
    noLucideUsb();
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
});
