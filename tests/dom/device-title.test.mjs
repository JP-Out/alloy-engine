// REF-034: o cabeçalho das visões dos periféricos mostra o nome de exibição
// global (o mesmo da Home e das Configurações), por um componente único e
// independente de modelo, sem nomes de modelo escritos nas telas. Ao renomear,
// o cabeçalho acompanha sem recarregar. O truncamento é só de CSS (uma linha,
// reticências na largura do bloco): o texto completo fica no DOM.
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
  displayName: "ASTRO A50 Wireless Gen 4 PC/Xbox",
  headset: "connected",
  transport: "wireless",
};
// Nome longo, de 64 caracteres (o limite), para o truncamento.
const long = "Headset sem fio do escritório com um nome bem comprido demais!!";

let server;
let App;
let AstroPage;
let VataLighting;
let EqualizerPage;
let EqualizerLibrary;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ VataLighting } = await server.ssrLoadModule(
    "/src/features/vata/page.tsx",
  ));
  ({ EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  ));
  ({ EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  ));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Monta um elemento; `run` recebe o contêiner e uma função de re-render. */
async function mount(element, run, ipc = () => null) {
  mockIPC(ipc);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  const render = async (next) => {
    await act(async () => root.render(next));
    await settle();
  };
  await render(element);
  try {
    await run(container, render);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

const titles = (container) =>
  [...container.querySelectorAll(".device-title")].map(
    (element) => element.textContent,
  );

const controls = (device) =>
  createElement(AstroPage, {
    settings: false,
    visible: false,
    device,
    originalName: astro.displayName,
    heading: { current: null },
    preferencesBusy: false,
    preferencesError: null,
    onRename: async () => true,
    onBattery: async () => true,
  });

test("Controles: o nome do cabeçalho é o nome de exibição e acompanha a troca", () =>
  mount(controls(astro), async (container, render) => {
    const heading = () => container.querySelector(".astro-heading");
    assert.deepEqual(titles(heading()), [astro.displayName]);
    assert.equal(heading().querySelector("h1").textContent, "Controles");

    await render(controls({ ...astro, displayName: long }));
    // Texto completo no DOM; o título, o estado e a bateria continuam.
    assert.deepEqual(titles(heading()), [long]);
    assert.equal(heading().querySelector("h1").textContent, "Controles");
    assert.ok(heading().querySelector(".astro-heading-status"));
  }));

test("Iluminação: o nome sobre a prévia vem do dispositivo, não do modelo", () => {
  const lighting = (device) =>
    createElement(VataLighting, {
      device,
      heading: { current: null },
      demo: true,
    });
  const named = { ...vata, displayName: "Teclado do João (2)" };
  return mount(lighting(named), async (container, render) => {
    const identity = () => container.querySelector(".vata-identity");
    assert.deepEqual(titles(identity()), ["Teclado do João (2)"]);
    assert.equal(identity().getAttribute("aria-label"), "Teclado do João (2)");

    await render(lighting({ ...named, displayName: "Mesa" }));
    assert.deepEqual(titles(identity()), ["Mesa"]);
    assert.equal(identity().getAttribute("aria-label"), "Mesa");
    assert.doesNotMatch(container.textContent, /Redragon VATA PRO/);
  });
});

test("Equalizador: o subtítulo é o nome de exibição, sem modelo nem variante", async () => {
  const library = new EqualizerLibrary({
    list: async () => [],
    edit: () => assert.fail("nada é gravado"),
  });
  const equalizer = (device) =>
    createElement(EqualizerPage, {
      library,
      heading: { current: null },
      demo: false,
      device,
      active: true,
    });
  await mount(
    equalizer({ ...astro, displayName: "Fone da sala" }),
    async (container, render) => {
      const heading = () => container.querySelector(".eq-heading");
      assert.deepEqual(titles(heading()), ["Fone da sala"]);
      assert.doesNotMatch(heading().textContent, /Gen 4|ASTRO A50/);

      // Sem dispositivo resolvido, não sobra linha nem nome presumido.
      await render(equalizer(undefined));
      assert.equal(heading().querySelectorAll("p").length, 0);
    },
    (command) => (command === "calculate_eq_response" ? [] : null),
  );
});

test("o nome trunca na largura do título, sem limite fixo nem crescer até o estado", async () => {
  const css = (path) =>
    readFile(new URL(`../../src/${path}`, import.meta.url), "utf8");
  const rule = (text, selector) =>
    text.match(
      new RegExp(
        `\\n${selector.replace(/[.*+?^${}()|[\]\\>]/g, "\\$&")} \\{([^}]*)\\}`,
      ),
    )?.[1] ?? "";
  // O nome não contribui para a largura do bloco (só o título da visão) e
  // ocupa 100% dela, numa linha com reticências.
  const title = rule(await css("styles/alloy.css"), ".device-title");
  for (const declaration of [
    "inline-size: 0;",
    "min-inline-size: 100%;",
    "overflow: hidden;",
    "text-overflow: ellipsis;",
    "white-space: nowrap;",
  ])
    assert.ok(title.includes(declaration), declaration);
  assert.doesNotMatch(title, /max-inline-size|max-width|ch\b/);
  // O bloco do nome e do título não cresce até o estado e a bateria.
  const astro = await css("features/astro/astro.css");
  assert.doesNotMatch(
    astro,
    /\.astro-heading > [^{]*\{[^}]*flex(-grow)?: *[1-9]/,
  );
});

test("renomear nas Configurações atualiza o cabeçalho de Controles sem recarregar", async () => {
  let stored = null;
  const snapshot = () => ({
    ...settings,
    revision: stored ? 2 : 1,
    devices: [
      {
        id: astro.id,
        scope: "device",
        customName: stored,
        lastAccess: null,
        battery: { mode: "global" },
        keyboard: { mode: "global" },
      },
    ],
  });
  const current = { ...inventory, devices: [astro] };
  const responses = {
    get_settings: snapshot,
    rename_device: ({ request: { name } }) => {
      stored = name;
      return snapshot();
    },
    list_inventory: () => current,
    refresh_inventory: () => current,
    watch_inventory: () => current,
    get_home_view_preference: () => ({ view: "grid", revision: 0 }),
    save_session_route: () => [],
  };
  await mount(
    createElement(App),
    async () => {
      const click = async (selector) => {
        await act(async () => document.querySelector(selector).click());
        await settle();
      };
      const card = () =>
        document.querySelector(`[data-device-id="${astro.id}"]`);
      const header = () =>
        document.querySelector(".astro-heading .device-title")?.textContent;
      assert.equal(
        card().querySelector(".device-card-name").textContent,
        astro.displayName,
      );
      await click(`[data-device-id="${astro.id}"]`);
      assert.equal(header(), astro.displayName, "igual ao cartão da Home");

      await click('[aria-label="Configurações do dispositivo"]');
      await click('[aria-label="Editar nome"]');
      const input = document.querySelector(".name-form input");
      await act(async () => {
        Object.getOwnPropertyDescriptor(
          window.HTMLInputElement.prototype,
          "value",
        ).set.call(input, "Fone da sala");
        input.dispatchEvent(new window.Event("input", { bubbles: true }));
      });
      await act(async () =>
        document
          .querySelector(".name-form")
          .dispatchEvent(
            new window.Event("submit", { bubbles: true, cancelable: true }),
          ),
      );
      await settle();
      assert.equal(stored, "Fone da sala");

      await click('[aria-label="Controles"]');
      assert.equal(header(), "Fone da sala");
      await click('[aria-label="Voltar à Home"]');
      assert.equal(
        card().querySelector(".device-card-name").textContent,
        "Fone da sala",
      );
    },
    (command, args) => responses[command]?.(args) ?? null,
  );
});
