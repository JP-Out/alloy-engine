// REF-034: por decisão do usuário (17/12/2026), os cabeçalhos das visões
// (Controles e Equalizador) mostram só o título, sem o nome do periférico nem
// nomes de modelo. O nome fica só sobre a prévia do teclado, onde vem do nome
// de exibição global (o mesmo da Home e das Configurações) e acompanha a
// renomeação sem recarregar; o truncamento é só de CSS e o texto completo fica
// no DOM.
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
    onPersonalize: async () => true,
    onBattery: async () => true,
  });

test("Controles: o cabeçalho tem só o título, sem o nome do periférico", () =>
  mount(controls(astro), async (container, render) => {
    const heading = () => container.querySelector(".device-header");
    const read = () => ({
      titles: titles(heading()),
      title: heading().querySelector("h1").textContent,
      blocks: [...heading().children].map(({ tagName }) => tagName),
      status: !!heading().querySelector(".device-header-status"),
    });
    const expected = {
      titles: [],
      title: "Controles",
      blocks: ["H1", "DIV"],
      status: true,
    };
    assert.deepEqual(read(), expected);
    assert.doesNotMatch(heading().textContent, /ASTRO/);

    await render(controls({ ...astro, displayName: long }));
    assert.deepEqual(read(), expected);
    assert.doesNotMatch(heading().textContent, /Headset sem fio/);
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

test("Equalizador: o cabeçalho tem só o título, sem nome, modelo nem variante", async () => {
  const library = new EqualizerLibrary({
    list: async () => [],
    edit: () => assert.fail("nada é gravado"),
  });
  await mount(
    createElement(EqualizerPage, {
      library,
      heading: { current: null },
      demo: false,
      device: { ...astro, displayName: "Fone da sala" },
      active: true,
    }),
    async (container) => {
      const heading = container.querySelector(".device-header");
      assert.equal(heading.querySelector("h1").textContent, "Equalizador");
      assert.deepEqual(titles(heading), []);
      assert.doesNotMatch(container.textContent, /Fone da sala|Gen 4/);
    },
    (command) => (command === "calculate_eq_response" ? [] : null),
  );
});

test("o nome da prévia trunca numa linha, sem limite fixo", async () => {
  const css = await readFile(
    new URL("../../src/styles/alloy.css", import.meta.url),
    "utf8",
  );
  const title = css.match(/\n\.device-title \{([^}]*)\}/)?.[1] ?? "";
  for (const declaration of [
    "inline-size: 0;",
    "min-inline-size: 100%;",
    "overflow: hidden;",
    "text-overflow: ellipsis;",
    "white-space: nowrap;",
  ])
    assert.ok(title.includes(declaration), declaration);
  assert.doesNotMatch(title, /max-inline-size|max-width|ch\b/);
});

test("renomear o teclado nas Configurações atualiza o nome da prévia sem recarregar", async () => {
  let stored = null;
  const snapshot = () => ({
    ...settings,
    revision: stored ? 2 : 1,
    devices: [
      {
        id: vata.id,
        scope: "device",
        customName: stored,
        lastAccess: null,
        battery: { mode: "global" },
        keyboard: { mode: "global" },
        highlightKeys: false,
        appearance: null,
      },
    ],
  });
  const current = { ...inventory, devices: [vata] };
  const responses = {
    get_settings: snapshot,
    personalize_device: ({ request: { name, appearance } }) => {
      assert.equal(appearance, null, "só o nome mudou");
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
        document.querySelector(`[data-device-id="${vata.id}"]`);
      const header = () =>
        document.querySelector(".vata-identity .device-title")?.textContent;
      assert.equal(
        card().querySelector(".device-card-name").textContent,
        vata.displayName,
      );
      await click(`[data-device-id="${vata.id}"]`);
      assert.equal(header(), vata.displayName, "igual ao cartão da Home");

      await click('[aria-label="Configurações do dispositivo"]');
      await click('[aria-label="Editar dispositivo"]');
      const input = document.querySelector(".device-editor input");
      await act(async () => {
        Object.getOwnPropertyDescriptor(
          window.HTMLInputElement.prototype,
          "value",
        ).set.call(input, "Teclado da mesa");
        input.dispatchEvent(new window.Event("input", { bubbles: true }));
      });
      await act(async () =>
        document
          .querySelector(".device-editor-form")
          .dispatchEvent(
            new window.Event("submit", { bubbles: true, cancelable: true }),
          ),
      );
      await settle();
      assert.equal(stored, "Teclado da mesa");

      await click('[aria-label="Iluminação"]');
      assert.equal(header(), "Teclado da mesa");
      await click('[aria-label="Voltar à Home"]');
      assert.equal(
        card().querySelector(".device-card-name").textContent,
        "Teclado da mesa",
      );
    },
    (command, args) => responses[command]?.(args) ?? null,
  );
});
