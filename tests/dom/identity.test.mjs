// REF-020: sem identidade persistente (toda unidade real hoje, pois A50 e VATA
// não informam um identificador único), o nome e as preferências individuais
// não são editáveis. As Configurações mostram o nome sem o lápis e o motivo; as
// preferências continuam como seletores, desabilitados enquanto bloqueados.
// Layout e formato só se liberam em "Personalizar".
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

const reason =
  "Nome e preferências individuais indisponíveis: a unidade não informa um identificador único.";

let server;
let AstroPage;
let VataSettings;
let LocaleContext;

before(async () => {
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ VataSettings } = await server.ssrLoadModule(
    "/src/features/vata/settings.tsx",
  ));
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Renderiza, lê o estado da página e desmonta. */
async function render(element, read, locale = "pt-BR") {
  mockIPC(() => null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(LocaleContext.Provider, { value: locale }, element),
    ),
  );
  await settle();
  try {
    return read(container);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

const common = {
  heading: { current: null },
  preferencesBusy: false,
  preferencesError: null,
  onRename: async () => true,
};

const astroSettings = (persistentIdentity) =>
  createElement(AstroPage, {
    ...common,
    settings: true,
    visible: false,
    device: { ...astro, persistentIdentity },
    originalName: astro.displayName,
    onBattery: async () => true,
  });

const vataSettings = (persistentIdentity) =>
  createElement(VataSettings, {
    ...common,
    device: { ...vata, persistentIdentity },
    originalName: vata.displayName,
    onKeyboard: async () => true,
  });

/** Lápis do nome: `null` sem ele; senão, se está habilitado (dados simples). */
function pencil(container) {
  const element = container.querySelector('[aria-label="Editar nome"]');
  return element && { disabled: element.disabled };
}
const selects = (container) =>
  [...container.querySelectorAll(".alloy-select")].map((element) => ({
    label: document.getElementById(
      element.getAttribute("aria-labelledby")?.split(" ")[0],
    )?.textContent,
    disabled: element.disabled,
  }));

const removed = [
  "Layout e formato seguem o padrão global.",
  "Define só o desenho da prévia.",
];

const keyboard = (representation, locked) => [
  { label: "Representação do teclado", disabled: representation },
  { label: "Layout", disabled: locked },
  { label: "Formato", disabled: locked },
];

const battery = (state) =>
  state.selects.filter(({ label }) => label === "Notificações de bateria");

test("A50 sem identidade: nome sem lápis, motivo e política de bateria bloqueada", async () => {
  const state = await render(astroSettings(false), (container) => ({
    pencil: pencil(container),
    name: container.querySelector(".device-local-name")?.textContent,
    text: container.textContent,
    selects: selects(container),
  }));
  assert.equal(state.pencil, null, "nenhum lápis desabilitado");
  assert.equal(state.name, "ASTRO A50");
  assert.ok(state.text.includes(reason), "o motivo aparece junto ao nome");
  assert.deepEqual(battery(state), [
    { label: "Notificações de bateria", disabled: true },
  ]);
});

test("A50 com identidade: lápis e política de bateria editáveis", async () => {
  const state = await render(astroSettings(true), (container) => ({
    pencil: pencil(container),
    text: container.textContent,
    selects: selects(container),
  }));
  assert.deepEqual(state.pencil, { disabled: false }, "lápis habilitado");
  assert.ok(!state.text.includes(reason));
  assert.deepEqual(battery(state), [
    { label: "Notificações de bateria", disabled: false },
  ]);
});

test("VATA sem identidade: nome sem lápis e preferências como seletores bloqueados", async () => {
  const state = await render(vataSettings(false), (container) => ({
    pencil: pencil(container),
    name: container.querySelector(".device-local-name")?.textContent,
    text: container.textContent,
    selects: selects(container),
  }));
  assert.equal(state.pencil, null, "nenhum lápis desabilitado");
  assert.equal(state.name, "Redragon VATA PRO");
  assert.equal(
    state.text.split(reason).length - 1,
    1,
    "o motivo aparece uma única vez",
  );
  assert.deepEqual(state.selects, keyboard(true, true));
  for (const text of removed) assert.ok(!state.text.includes(text), text);
});

test("VATA com identidade no padrão global: só a representação fica liberada", async () => {
  const state = await render(vataSettings(true), (container) => ({
    pencil: pencil(container),
    text: container.textContent,
    selects: selects(container),
  }));
  assert.deepEqual(state.pencil, { disabled: false }, "lápis habilitado");
  assert.ok(!state.text.includes(reason));
  assert.deepEqual(state.selects, keyboard(false, true));
  for (const text of removed) assert.ok(!state.text.includes(text), text);
});

test("VATA com identidade personalizada: layout e formato liberados", async () => {
  const element = createElement(VataSettings, {
    ...common,
    device: { ...vata, persistentIdentity: true },
    originalName: vata.displayName,
    preferences: {
      id: vata.id,
      customName: null,
      lastAccess: null,
      battery: { mode: "global" },
      keyboard: { mode: "custom", layout: "abnt2", format: "full_size" },
    },
    onKeyboard: async () => true,
  });
  const selected = await render(element, (container) => selects(container));
  assert.deepEqual(selected, keyboard(false, false));
});

test("o motivo é traduzido em inglês", async () => {
  const text = await render(
    vataSettings(false),
    (container) => container.textContent,
    "en",
  );
  assert.ok(
    text.includes(
      "Name and individual preferences unavailable: the unit reports no unique identifier.",
    ),
  );
  assert.ok(!text.includes(reason));
});
