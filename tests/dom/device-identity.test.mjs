// REF-046: a identidade no topo das Configurações (imagem, nome e motivo) é o
// mesmo elemento para o headset e o teclado, com os mesmos tamanhos e
// espaçamentos, sem ajuste por tela; as telas de periférico têm a mesma margem
// e o mesmo intervalo, então o título "Configurações" fica no mesmo lugar.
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
  mockIPC,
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

let server;
let AstroPage;
let VataSettings;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ VataSettings } = await server.ssrLoadModule(
    "/src/features/vata/settings.tsx",
  ));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

const common = {
  heading: { current: null },
  preferencesBusy: false,
  preferencesError: null,
  onRename: async () => true,
};

/** Estrutura do topo das Configurações, em valores simples. */
async function identity(element) {
  mockIPC(() => null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(element));
  await settle();
  try {
    const header = container.querySelector(".device-identity");
    const img = header?.querySelector("img");
    return {
      title: container.querySelector("h1")?.textContent,
      count: container.querySelectorAll(".device-identity").length,
      children: [...(header?.children ?? [])].map(
        (child) => `${child.tagName}.${child.className}`,
      ),
      image: img && [img.getAttribute("width"), img.getAttribute("height")],
      name: header?.querySelector(".device-local-name span")?.textContent,
      legacy: container.querySelectorAll(".astro-device, .vata-device").length,
    };
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

test("headset e teclado usam o mesmo elemento de identidade", async () => {
  const headset = await identity(
    createElement(AstroPage, {
      ...common,
      settings: true,
      visible: false,
      device: astro,
      originalName: astro.displayName,
      onBattery: async () => true,
    }),
  );
  const keyboard = await identity(
    createElement(VataSettings, {
      ...common,
      device: vata,
      originalName: vata.displayName,
      onKeyboard: async () => true,
    }),
  );
  const structure = ["IMG.", "DIV.device-local-name"];
  assert.deepEqual(
    { ...headset, image: null, name: null },
    {
      title: "Configurações",
      count: 1,
      children: structure,
      image: null,
      name: null,
      legacy: 0,
    },
  );
  assert.deepEqual(
    { ...keyboard, image: null, name: null },
    { ...headset, image: null, name: null },
  );
  // Só a imagem varia, pela categoria visual do modelo (como na Home).
  assert.deepEqual(headset.image, ["125", "125"]);
  assert.deepEqual(keyboard.image, ["418", "166"]);
  assert.equal(headset.name, "ASTRO A50");
  assert.equal(keyboard.name, "Redragon VATA PRO");
});

test("os tamanhos e espaçamentos vêm de uma regra só, iguais nas duas telas", async () => {
  const css = (path) =>
    readFile(new URL(`../../src/${path}`, import.meta.url), "utf8");
  const rule = (text, selector) =>
    `\n${text}`.match(
      new RegExp(
        `\\n${selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} \\{([^}]*)\\}`,
      ),
    )?.[1] ?? "";
  const [settings, astroCss, vataCss, alloy, app] = await Promise.all([
    css("features/settings/settings.css"),
    css("features/astro/astro.css"),
    css("features/vata/vata.css"),
    css("styles/alloy.css"),
    css("app.tsx"),
  ]);
  const block = rule(settings, ".device-identity");
  assert.ok(block.includes("gap: 4px;"));
  assert.doesNotMatch(block, /padding|margin/, "sem vão abaixo do nome");
  assert.ok(rule(settings, ".device-identity .device-local-name"));
  // Nenhuma regra própria do bloco em cada periférico.
  for (const text of [astroCss, vataCss])
    assert.doesNotMatch(text, /\.(astro|vata)-device\b/);
  // O mesmo intervalo de página e a mesma margem nas telas de periférico.
  assert.match(rule(astroCss, ".astro-page"), /\n {2}gap: 24px;/);
  assert.match(rule(vataCss, ".vata-settings"), /\n {2}gap: 24px;/);
  assert.match(rule(alloy, ".device-scroll"), /padding: 24px clamp\(20px/);
  assert.doesNotMatch(astroCss + app, /astro-scroll/);
});
