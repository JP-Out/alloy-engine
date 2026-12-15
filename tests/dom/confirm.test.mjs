// REF-030: as confirmações primária e destrutiva dos diálogos não ficam cinza
// no hover nem no pressionamento. O happy-dom não calcula a cascata: o teste
// lê as regras de alloy.css (tokens e especificidade) e confere, no DOM real
// do equalizador, que cada diálogo usa a variante compartilhada certa.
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
  window,
} from "./support.mjs";

let server;
let rules;

before(async () => {
  const css = await readFile(
    new URL("../../src/styles/alloy.css", import.meta.url),
    "utf8",
  );
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  rules = new Map(
    [...plain.matchAll(/([^{}@;]+)\{([^{}]*)\}/g)].map((rule) => [
      rule[1].replace(/\s+/g, " ").trim(),
      rule[2].replace(/\s+/g, " ").trim(),
    ]),
  );
  // O editor formata números com o idioma do documento, como no app.
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

// Especificidade (classes, atributos e pseudoclasses) dos seletores simples
// usados aqui; `:not(x)` conta como o seu argumento.
function specificity(selector) {
  const flat = selector.replace(/:not\(([^)]*)\)/g, "$1");
  return flat.match(/\.[\w-]+|\[[^\]]+\]|:(?!:)[\w-]+/g).length;
}

function rule(selector) {
  const body = rules.get(selector);
  assert.ok(body, `a regra ${selector} existe em alloy.css`);
  return body;
}

const variants = {
  primary: { base: "--alloy-selected", hover: "--alloy-selected" },
  destructive: { base: "--alloy-error", hover: "--alloy-hover" },
};

test("hover e pressionado das confirmações vencem o fundo neutro do botão", () => {
  const neutralHover = ".alloy-button:hover:not(:disabled)";
  const neutralActive = ".alloy-button:active:not(:disabled)";
  assert.match(rule(neutralHover), /var\(--alloy-hover\)/);
  for (const [name, tokens] of Object.entries(variants)) {
    const own = `.alloy-button.alloy-confirm-${name}`;
    const hover = rule(`${own}:hover:not(:disabled)`);
    const active = rule(`${own}:active:not(:disabled)`);
    for (const body of [rule(own), hover, active]) {
      assert.doesNotMatch(
        body,
        /#[0-9a-f]{3,8}\b|rgb\(/i,
        `${name}: só tokens`,
      );
    }
    assert.ok(
      specificity(`${own}:hover:not(:disabled)`) > specificity(neutralHover),
      `${name}: o hover próprio vence o hover neutro`,
    );
    assert.ok(
      specificity(`${own}:active:not(:disabled)`) > specificity(neutralActive),
      `${name}: o pressionado próprio vence o neutro`,
    );
    // O fundo de base fica por baixo em todos os estados (nunca só o cinza).
    for (const body of [hover, active]) {
      assert.match(
        body,
        new RegExp(`background:.*var\\(${tokens.base}\\);`),
        `${name}: o fundo de base continua na última camada`,
      );
    }
    assert.match(
      hover,
      new RegExp(`linear-gradient\\(var\\(${tokens.hover}\\)`),
      `${name}: o hover sobrepõe o token aprovado no Figma`,
    );
    assert.match(active, /linear-gradient\(var\(--alloy-pressed\)/);
  }
  // Primária: o pressionado empilha Pressed sobre o hover (Selected + Selected)
  // e, com o fundo mais azul, o rótulo usa o texto padrão (contraste 4,5:1).
  const primary = ".alloy-button.alloy-confirm-primary";
  const pressed = rule(`${primary}:active:not(:disabled)`);
  assert.match(
    pressed,
    /background: linear-gradient\(var\(--alloy-pressed\), var\(--alloy-pressed\)\), linear-gradient\(var\(--alloy-selected\), var\(--alloy-selected\)\), var\(--alloy-selected\);/,
  );
  for (const state of ["hover", "active"]) {
    assert.match(
      rule(`${primary}:${state}:not(:disabled)`),
      /color: var\(--alloy-text\);/,
      `primária: rótulo com o texto padrão em ${state}`,
    );
  }
});

async function mountEqualizer() {
  const { EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  );
  const { EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  );
  const { createRef } = await import("react");
  const preset = {
    id: "custom",
    origin: "custom",
    name: "Teste",
    schemaVersion: 1,
    revision: 3,
    bands: [0, 1, 2, 3, 4].map((i) => ({
      index: i + 1,
      kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
      gainDb: 0,
      frequencyHz: 500,
      bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
    })),
  };
  const library = new EqualizerLibrary({ list: async () => [preset] });
  await library.load();
  library.select(preset.id);
  mockIPC((command) => (command === "calculate_eq_response" ? [] : null));
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(EqualizerPage, {
        library,
        heading: createRef(),
        demo: false,
        active: false,
      }),
    ),
  );
  await settle();
  return async () => {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  };
}

async function click(element) {
  await act(async () => element.click());
  await settle();
}

// Botão de envio do diálogo aberto: classe da variante e rótulo.
function confirmation() {
  const submit = document.querySelector("dialog form button[type=submit]");
  assert.ok(submit, "o diálogo tem um botão de confirmação");
  const variant = ["primary", "destructive"].find((name) =>
    submit.classList.contains(`alloy-confirm-${name}`),
  );
  return { label: submit.textContent, variant: variant ?? null };
}

async function closeDialog() {
  const cancel = [...document.querySelectorAll("dialog form button")].find(
    (button) => button.textContent === "Cancelar",
  );
  assert.ok(cancel, "o diálogo tem Cancelar");
  await click(cancel);
  assert.equal(document.querySelector("dialog"), null, "o diálogo fechou");
}

async function fromMenu(label) {
  const row = document.querySelector(".eq-preset-row");
  assert.ok(row, "a linha do preset aparece");
  await act(async () => {
    row.dispatchEvent(
      new window.MouseEvent("contextmenu", { bubbles: true, cancelable: true }),
    );
  });
  await settle();
  const item = [...document.querySelectorAll("[role=menuitem]")].find(
    (button) => button.textContent === label,
  );
  assert.ok(item, `o menu do preset tem ${label}`);
  await click(item);
}

test("diálogos do equalizador usam as variantes primária e destrutiva", async () => {
  const unmount = await mountEqualizer();
  try {
    await click(document.querySelector('[aria-label="Novo preset"]'));
    assert.deepEqual(confirmation(), {
      label: "Criar preset",
      variant: "primary",
    });
    await closeDialog();

    for (const [action, expected] of [
      ["Renomear", { label: "Confirmar", variant: "primary" }],
      ["Duplicar", { label: "Confirmar", variant: "primary" }],
      ["Excluir", { label: "Excluir", variant: "destructive" }],
    ]) {
      await fromMenu(action);
      assert.deepEqual(confirmation(), expected, action);
      await closeDialog();
    }

    await click(document.querySelector('[aria-label="Importar .astroeq"]'));
    const select = [...document.querySelectorAll("dialog form button")].find(
      (button) => button.textContent === "Selecionar arquivo",
    );
    assert.ok(select, "a importação oferece Selecionar arquivo");
    assert.equal(select.classList.contains("alloy-confirm-primary"), true);
    await closeDialog();
  } finally {
    await unmount();
  }
});
