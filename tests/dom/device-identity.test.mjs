// REF-046: o topo das Configurações (título, imagem, nome e motivo) é o mesmo
// elemento para o headset, o teclado e a tela genérica, com os mesmos tamanhos
// e espaçamentos, sem ajuste por tela; as telas de periférico têm a mesma
// margem, então o título "Configurações" fica no mesmo lugar.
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
  onPersonalize: async () => true,
};

/** Estrutura do topo das Configurações, em valores simples. */
async function identity(element, heading) {
  mockIPC(() => null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(element));
  await settle();
  try {
    const page = container.firstElementChild;
    const top = container.querySelector(".device-settings-top");
    const block = top?.querySelector(".device-identity");
    const img = block?.querySelector("img");
    const tags = (node) =>
      [...(node?.children ?? [])].map(
        (child) => `${child.tagName}.${child.className}`,
      );
    return {
      page: page?.classList.contains("device-settings"),
      first: page?.firstElementChild === top,
      headings: container.querySelectorAll("h1").length,
      title: top?.querySelector(":scope > h1")?.textContent,
      focus: heading.current === top?.querySelector("h1"),
      top: tags(top),
      block: tags(block),
      image: img && [img.getAttribute("width"), img.getAttribute("height")],
      name: block?.querySelector(".device-local-name span")?.textContent,
      legacy: container.querySelectorAll(".astro-device, .vata-device").length,
    };
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

test("headset e teclado usam o mesmo topo, com o título", async () => {
  const headsetRef = { current: null };
  const headset = await identity(
    createElement(AstroPage, {
      ...common,
      heading: headsetRef,
      settings: true,
      visible: false,
      device: astro,
      originalName: astro.displayName,
      onBattery: async () => true,
    }),
    headsetRef,
  );
  const keyboardRef = { current: null };
  const keyboard = await identity(
    createElement(VataSettings, {
      ...common,
      heading: keyboardRef,
      device: vata,
      originalName: vata.displayName,
      onKeyboard: async () => true,
      onHighlightKeys: async () => true,
    }),
    keyboardRef,
  );
  const shared = (value) => ({ ...value, image: null, name: null });
  assert.deepEqual(shared(headset), {
    page: true,
    first: true,
    headings: 1,
    title: "Configurações",
    focus: true,
    top: ["H1.text-view font-semibold", "DIV.device-identity"],
    block: ["IMG.", "DIV.device-local-name"],
    image: null,
    name: null,
    legacy: 0,
  });
  assert.deepEqual(shared(keyboard), shared(headset));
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
  const top = rule(settings, ".device-settings-top");
  assert.match(top, /\n {2}gap: 24px;/, "título → imagem");
  const block = rule(settings, ".device-identity");
  assert.ok(block.includes("gap: 4px;"), "imagem → nome");
  assert.doesNotMatch(top + block, /padding|margin/, "sem vão abaixo do nome");
  assert.ok(rule(settings, ".device-identity .device-local-name"));
  // O mesmo intervalo (nome → cartões) em toda página de Configurações, por
  // um seletor que prevalece sobre o intervalo próprio de cada página.
  assert.match(
    rule(settings, ".device-scroll > .device-settings"),
    /\n {2}gap: 24px;/,
  );
  // Nenhuma regra própria do topo em cada periférico.
  for (const text of [astroCss, vataCss])
    assert.doesNotMatch(text, /\.(astro|vata)-device\b|\.vata-settings h1/);
  assert.doesNotMatch(rule(vataCss, ".vata-settings"), /gap|justify/);
  // A tela genérica usa o mesmo topo; a margem é a mesma em todas.
  assert.match(app, /<DeviceSettingsTop\s+heading=\{heading\}/);
  assert.match(app, /"device-content device-settings"/);
  assert.match(rule(alloy, ".device-scroll"), /padding: 24px clamp\(20px/);
  assert.doesNotMatch(astroCss + app, /astro-scroll/);
});
