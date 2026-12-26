// REF-032: a marca de preset aplicado fica afastada do botão de três pontos.
// O afastamento (8 px, escala do Foundations) vale para presets de fábrica e
// personalizados, com ou sem o botão visível, e o botão aparece só por
// opacidade, sem empurrar a marca. Roda em processo próprio (veja o script
// `test`): registra globais de DOM.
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
  settle,
  window,
} from "./support.mjs";

let server;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function styles() {
  const css = (
    await readFile(
      new URL(
        "../../src/features/astro/equalizer/equalizer.css",
        import.meta.url,
      ),
      "utf8",
    )
  ).replace(/\/\*[\s\S]*?\*\//g, "");
  // Corpo de cada regra cujo seletor (sozinho ou numa lista) é o pedido.
  return (selector) =>
    Array.from(css.matchAll(/([^{}]+)\{([^{}]*)\}/g), ([, selectors, body]) =>
      selectors
        .split(",")
        .map((item) => item.trim())
        .includes(selector)
        ? body
        : "",
    ).join("\n");
}

test("a linha do preset separa o nome do botão de opções com 8 px", async () => {
  const body = await styles();
  const row = body(".eq-preset-row");
  // O afastamento é recuo do botão do nome, que continua clicável nele; a
  // linha não tem vão entre os botões.
  assert.doesNotMatch(row, /gap/);
  assert.match(body(".eq-preset-name"), /padding-inline-end: 8px;/);
  // O botão aparece e some só pela opacidade: nada de display ou visibility,
  // que tirariam o espaço dele e moveriam a marca.
  const trigger = body(".eq-preset-row .eq-menu-trigger");
  assert.match(trigger, /opacity: 0;/);
  assert.doesNotMatch(trigger, /display|visibility/);
  // Ajuste da REF-032: no preset aplicado o botão fica sempre visível.
  assert.match(
    body('.eq-preset-row[data-selected="true"] .eq-menu-trigger'),
    /opacity: 1;/,
  );
  const hover = body(".eq-preset-row:hover .eq-menu-trigger");
  assert.match(hover, /opacity: 1;/);
  assert.doesNotMatch(hover, /display|visibility|margin|inline-size/);
  // Nome longo trunca: o item da grade não cresce além da coluna.
  assert.match(body(".eq-preset-list > *"), /min-inline-size: 0;/);
  // A marca mantém o tamanho e a posição no fim do nome.
  assert.match(body(".eq-preset-name"), /justify-content: space-between;/);
});

test("ao sair da prévia, o foco do clique não mantém as opções visíveis", async () => {
  const body = await styles();
  assert.doesNotMatch(
    body(".eq-preset-row:focus-within .eq-menu-trigger"),
    /opacity: 1;/,
  );
  for (const selector of [
    ":root[data-focus-ring] .eq-preset-row:has(:focus-visible) .eq-menu-trigger",
    '.eq-preset-row .eq-menu-trigger[data-state="open"]',
  ]) {
    assert.match(body(selector), /opacity: 1;/);
  }
});

test("a marca de aplicado e o botão de opções são vizinhos separados pelo afastamento", async () => {
  const { PresetMenu } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/preset-menu.tsx",
  );
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  try {
    for (const factory of [true, false]) {
      await act(async () =>
        root.render(
          createElement(PresetMenu, {
            name: factory ? "Rock" : "TT",
            factory,
            disabled: false,
            selected: true,
            onSelect: () => {},
            onAction: () => {},
          }),
        ),
      );
      await settle();
      const row = container.querySelector(".eq-preset-row");
      const [name, trigger] = row.children;
      assert.equal(row.children.length, 2, "nome e botão, sem outro elemento");
      assert.ok(name.classList.contains("eq-preset-name"));
      assert.ok(trigger.classList.contains("eq-menu-trigger"));
      const check = name.querySelector(".eq-preset-check");
      assert.ok(check !== null, "o preset aplicado mostra a marca");
      assert.equal(
        check === name.lastElementChild,
        true,
        "a marca fica no fim do nome, antes do afastamento",
      );
      assert.equal(check.getAttribute("width"), "16", "marca de 16 px");
      assert.equal(
        trigger.querySelector("svg").getAttribute("width"),
        "16",
        "ícone do botão de 16 px",
      );
    }
  } finally {
    await act(async () => root.unmount());
    container.remove();
  }
});
