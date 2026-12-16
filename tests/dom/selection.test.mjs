// REF-003: o ícone do botão com seleção persistente fica na cor de destaque,
// sem depender do cursor. O happy-dom não calcula estilos: o teste lê a regra
// de alloy.css e confere, no DOM real dos componentes, quais ícones ela pinta.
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
  vataState,
  window,
} from "./support.mjs";

const responses = {
  get_settings: () => settings,
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  set_home_view_preference: ({ request }) => ({
    view: request.view,
    revision: 1,
  }),
  save_session_route: () => [],
  watch_vata: () => vataState,
};

let server;
let App;
let NoiseGateControl;
let selector;
let textSelector;
let root;
let container;

before(async () => {
  const css = await readFile(
    new URL("../../src/styles/alloy.css", import.meta.url),
    "utf8",
  );
  // Regras precedidas de um comentário que cita a REF-003: uma para o ícone
  // (termina em `svg`) e outra para o texto.
  const rules = [
    ...css.matchAll(
      /\/\*(?:(?!\*\/)[\s\S])*?REF-003(?:(?!\*\/)[\s\S])*\*\/\s*([^{]+)\{\s*color: var\(--alloy-accent\);\s*\}/g,
    ),
  ].map((rule) => rule[1].replace(/\s+/g, " ").trim());
  selector = rules.find((rule) => rule.endsWith(" svg"));
  textSelector = rules.find((rule) => !rule.endsWith(" svg"));
  assert.ok(selector, "a regra do ícone existe em alloy.css");
  assert.ok(textSelector, "a regra do texto existe em alloy.css");
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
  ({ NoiseGateControl } = await server.ssrLoadModule(
    "/src/features/astro/controls.tsx",
  ));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function mount(element) {
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(element));
  await settle();
}

async function unmount() {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
}

async function click(element) {
  await act(async () => {
    element.click();
  });
  await settle();
}

// Só valores primitivos nas asserções: um nó do DOM numa falha seria
// inspecionado por inteiro pelo relatório do node:test.
const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const painted = (element) =>
  [...element.querySelectorAll("svg")].map((icon) => icon.matches(selector));
/** Rótulo de cada botão do grupo com o ícone pintado. */
const blue = (buttons) =>
  [...buttons]
    .filter((button) => painted(button).some(Boolean))
    .map(
      (button) =>
        button.getAttribute("aria-label") ?? button.textContent.trim(),
    );

test("as regras valem sem hover; o texto azul é só da lista", () => {
  assert.doesNotMatch(selector, /:hover|aria-checked/);
  for (const state of [
    'aria-pressed="true"',
    'aria-current="page"',
    'aria-current="location"',
    'aria-selected="true"',
    'data-state="open"',
  ]) {
    assert.ok(selector.includes(`[${state}]`), state);
  }
  // O texto azul vale para a opção escolhida e o gatilho aberto, não para a
  // navegação (barra lateral, categorias) nem para os rádios do painel.
  assert.doesNotMatch(
    textSelector,
    /:hover|aria-pressed|aria-current|aria-checked/,
  );
  for (const state of ['aria-selected="true"', 'data-state="open"']) {
    assert.ok(textSelector.includes(`[${state}]`), state);
  }
});

test("a lista de efeitos da VATA usa o mesmo azul da opção do Noise Gate", async () => {
  const css = await readFile(
    new URL("../../src/features/vata/vata.css", import.meta.url),
    "utf8",
  );
  const rule = css.match(
    /\.vata-catalog li\[aria-selected="true"\]\s*\{([^}]*)\}/,
  );
  assert.ok(rule, "a regra da opção escolhida existe");
  assert.match(rule[1], /color: var\(--alloy-accent\);/);
});

test("Home, barra lateral e cabeçalho: só o item selecionado tem o ícone azul", async () => {
  await mount(createElement(App));
  try {
    // Alternância grade/lista da Home.
    const views = [byLabel("Mostrar grade"), byLabel("Mostrar lista")];
    assert.deepEqual(blue(views), ["Mostrar grade"]);
    await click(views[1]);
    assert.deepEqual(blue(views), ["Mostrar lista"]);

    // Barra lateral do periférico: o destaque acompanha a tela atual.
    await click(document.querySelector(`[data-device-id="${vata.id}"]`));
    const sidebar = () => document.querySelectorAll(".device-sidebar button");
    assert.deepEqual(blue(sidebar()), ["Iluminação"]);

    // Seletor de efeito: aberto, texto e seta azuis; fechado, normais.
    const picker = document.querySelector(".vata-picker");
    assert.deepEqual(
      [picker.matches(textSelector), ...painted(picker)],
      [false, false],
    );
    await click(picker);
    assert.deepEqual(
      [picker.matches(textSelector), ...painted(picker)],
      [true, true],
    );
    await click(picker);
    assert.equal(picker.matches(textSelector), false);
    await click(byLabel("Configurações do dispositivo"));
    assert.deepEqual(blue(sidebar()), ["Configurações do dispositivo"]);
    await click(byLabel("Iluminação"));
    assert.deepEqual(blue(sidebar()), ["Iluminação"]);

    // Configurações globais: botão do cabeçalho aberto e categoria ativa.
    const gear = byLabel("Configurações");
    assert.deepEqual(blue([gear]), []);
    await click(gear);
    assert.deepEqual(blue([byLabel("Configurações")]), ["Configurações"]);
    const categories = () =>
      document.querySelectorAll(".settings-categories button");
    assert.equal(blue(categories()).length, 1);
    assert.equal(
      blue(categories())[0],
      categories()[0].textContent.trim(),
      "a primeira categoria começa ativa",
    );
    await click(categories()[2]);
    assert.deepEqual(blue(categories()), [categories()[2].textContent.trim()]);
  } finally {
    await unmount();
  }
});

test("Noise Gate: gatilho aberto e modo ativo com ícones e texto azuis", async () => {
  await mount(
    createElement(NoiseGateControl, {
      value: "night",
      disabled: false,
      onChange: () => {},
      availability: "available",
      visible: true,
      interactionRevision: 0,
    }),
  );
  try {
    const trigger = document.querySelector(".alloy-select");
    assert.equal(trigger.matches(textSelector), false, "fechado, sem destaque");
    assert.deepEqual(painted(trigger), [false, false]);
    await click(trigger);
    assert.equal(trigger.getAttribute("data-state"), "open");
    assert.equal(trigger.matches(textSelector), true, "aberto, texto azul");
    assert.deepEqual(painted(trigger), [true, true], "ícone do modo e seta");
    const options = document.querySelectorAll('[role="option"]');
    assert.equal(options.length, 4);
    assert.deepEqual(blue(options), ["Noturno"]);
    assert.deepEqual(
      [...options].map((option) => option.matches(textSelector)),
      [false, true, false, false],
      "só o texto do modo ativo fica azul",
    );
    const active = document.querySelector(
      '[role="option"][aria-selected="true"]',
    );
    assert.deepEqual(painted(active), [true, true], "ícone do modo e marca");
    await click(trigger);
    assert.equal(trigger.getAttribute("data-state"), "closed");
    assert.equal(trigger.matches(textSelector), false, "fechado de novo");
  } finally {
    await unmount();
  }
});
