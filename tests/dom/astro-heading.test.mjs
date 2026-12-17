// REF-033: o cabeçalho de Controles do headset não exibe a variante de
// hardware ("Gen 4 · PC/Xbox"). REF-044 (decisão do usuário, 17/12/2026): o
// bloco abaixo da imagem nas Configurações também não mostra fabricante,
// geração, variante nem números de peça, que eram texto fixo e não vinham da
// leitura do dispositivo.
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
  displayName: "ASTRO A50 Wireless Gen 4 PC/Xbox",
  headset: "connected",
  transport: "wireless",
};

let server;
let AstroPage;

before(async () => {
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Renderiza a página, devolve o texto do cabeçalho ou da página e desmonta. */
async function render(settings, read) {
  mockIPC(() => null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(AstroPage, {
        settings,
        visible: false,
        device: astro,
        originalName: astro.displayName,
        heading: { current: null },
        preferencesBusy: false,
        preferencesError: null,
        onRename: async () => true,
        onBattery: async () => true,
      }),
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

test("o cabeçalho de Controles não mostra a variante do hardware", async () => {
  const heading = await render(false, (container) => {
    const element = container.querySelector(".astro-heading");
    assert.ok(element, "o cabeçalho de Controles existe");
    return {
      text: element.textContent,
      title: element.querySelector("h1")?.textContent,
      lines: element.firstElementChild.childElementCount,
    };
  });
  assert.equal(heading.title, "Controles");
  assert.doesNotMatch(heading.text, /Gen 4|PC\/Xbox/);
  // Só o título da visão, sem linha vazia no lugar (o nome do dispositivo
  // também saiu do cabeçalho na REF-034, por decisão do usuário).
  assert.equal(heading.lines, 1);
});

test("o bloco abaixo da imagem nas Configurações não tem texto fixo de modelo", async () => {
  const identity = await render(true, (container) => {
    const block = container.querySelector(".astro-device");
    if (!block) return undefined;
    const name = block.querySelector(".device-local-name span")?.textContent;
    // O nome pode conter termos de modelo e variante (o nome padrão contém);
    // o texto fixo é o que sobra fora do componente de nome.
    const rest = block.cloneNode(true);
    rest.querySelector(".device-local-name")?.remove();
    return { name, rest: rest.textContent };
  });
  assert.ok(identity, "o bloco existe");
  assert.equal(identity.name, astro.displayName);
  assert.equal(identity.rest, "");
});

test("sem as linhas de texto, o bloco não reserva espaço abaixo do nome", async () => {
  // O espaço até os cartões é só o intervalo da página (`.astro-page`).
  const css = await readFile(
    new URL("../../src/features/astro/astro.css", import.meta.url),
    "utf8",
  );
  const block = css.match(/\n\.astro-device \{([^}]*)\}/)?.[1] ?? "";
  assert.ok(block.includes("display: grid;"), "a regra do bloco existe");
  assert.doesNotMatch(block, /padding|margin/);
});
