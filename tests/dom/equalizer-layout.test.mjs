// REF-052 e REF-061: o Equalizador em janela estreita e a altura dos painéis.
// O happy-dom não calcula layout; aqui ficam a estrutura, os nomes acessíveis
// e as regras de CSS que sustentam a validação visual feita no WebKitGTK.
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

const preset = (id, origin) => ({
  id,
  origin,
  name: id,
  schemaVersion: 1,
  revision: 1,
  bands: [80, 1250, 9999, 14888, 15000].map((frequencyHz, i) => ({
    index: i + 1,
    kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
    gainDb: 7,
    frequencyHz,
    bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
  })),
});

let server;
let EqualizerPage;
let EqualizerLibrary;
let LocaleContext;
let css;

before(async () => {
  document.documentElement.lang = "pt-BR";
  css = (
    await readFile(
      new URL(
        "../../src/features/astro/equalizer/equalizer.css",
        import.meta.url,
      ),
      "utf8",
    )
  ).replace(/\/\*[\s\S]*?\*\//g, "");
  server = await createAppServer();
  ({ EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  ));
  ({ EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  ));
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Conteúdo do primeiro bloco `{…}` depois de `start`, com chaves aninhadas. */
function block(source, start) {
  const from = source.indexOf(start);
  assert.notEqual(from, -1, `regra ausente: ${start}`);
  const open = source.indexOf("{", from);
  let depth = 0;
  for (let i = open; i < source.length; i++) {
    if (source[i] === "{") depth++;
    else if (source[i] === "}" && --depth === 0)
      return source.slice(open + 1, i);
  }
  throw new Error(`bloco sem fim: ${start}`);
}

/** CSS fora de qualquer `@container` e `@media`. */
function base() {
  let source = css;
  for (let at; (at = source.search(/@(container|media)/)) !== -1;) {
    const open = source.indexOf("{", at);
    const body = block(source.slice(at), "@");
    source = source.slice(0, at) + source.slice(open + body.length + 2);
  }
  return source;
}

async function mount(custom, check, { list, locale = "pt-BR" } = {}) {
  const library = new EqualizerLibrary({
    list:
      list ??
      (async () => [
        preset("Fábrica", "factory"),
        ...Array.from({ length: custom }, (_, i) =>
          preset(`Meu preset ${i + 1}`, "custom"),
        ),
      ]),
  });
  // Uma carga que não termina também precisa ser montada.
  void library.load();
  await settle();
  library.select("Fábrica");
  mockIPC((command) => (command === "calculate_eq_response" ? [] : null));
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(
        LocaleContext.Provider,
        { value: locale },
        createElement(EqualizerPage, {
          library,
          heading: { current: null },
          demo: false,
          active: true,
        }),
      ),
    ),
  );
  await settle();
  try {
    await check(container, library);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

test("REF-052: só rótulos repetidos saem da vista, e o texto completo permanece", async () => {
  await mount(0, (container) => {
    const faders = [...container.querySelectorAll(".eq-fader")];
    assert.equal(faders.length, 5);
    const visible = (node) => {
      const copy = node.cloneNode(true);
      copy.querySelectorAll(".eq-wide-label").forEach((e) => e.remove());
      return copy.textContent;
    };
    const texts = (read) =>
      faders.map((fader) => [...fader.children].slice(0, 2).map(read));
    assert.deepEqual(
      texts((e) => e.textContent),
      [
        ["Banda 1", "80 Hz"],
        ["Banda 2", "1.250 Hz"],
        ["Banda 3", "9.999 Hz"],
        ["Banda 4", "14.888 Hz"],
        ["Banda 5", "15.000 Hz"],
      ],
    );
    assert.deepEqual(texts(visible), [
      ["1", "80"],
      ["2", "1.250"],
      ["3", "9.999"],
      ["4", "14.888"],
      ["5", "15.000"],
    ]);
    // As unidades retiradas das colunas ficam na escala lateral.
    assert.deepEqual(
      [...container.querySelectorAll(".eq-fader-labels > span")].map(
        (e) => e.textContent,
      ),
      ["Hz", "dB"],
    );
    for (const [i, fader] of faders.entries())
      assert.match(
        fader.querySelector("input").getAttribute("aria-label"),
        new RegExp(`Banda ${i + 1}`),
      );
  });
});

test("REF-052: a composição estreita vale só até 440 px de contêiner", () => {
  const narrow = block(css, "@container (max-width: 440px)");
  // Oculto só para a vista: `display: none` tiraria o texto do leitor de tela.
  const hidden = block(narrow, ".eq-wide-label");
  assert.match(hidden, /clip-path: inset\(50%\)/);
  assert.doesNotMatch(hidden, /display: none/);
  assert.match(
    block(narrow, ".eq-faders"),
    /grid-template-columns: 16px repeat\(5, minmax\(0, 1fr\)\)/,
  );
  assert.match(block(narrow, ".eq-fader-hz"), /display: block/);
  assert.match(block(narrow, ".eq-modes"), /inline-size: 100%/);
  const wide = base();
  assert.doesNotMatch(wide, /\.eq-wide-label/);
  assert.match(block(wide, ".eq-fader-hz"), /display: none/);
});

test("REF-061: a quantidade de presets não define a altura dos painéis", () => {
  // Sem teto fixo em nenhuma largura; em duas colunas a lista tem base zero.
  for (const [, body] of css.matchAll(/\.eq-custom-list\s*\{([^{}]*)\}/g))
    assert.doesNotMatch(body, /max-block-size/);
  const columns = block(css, "@container (width > 880px)");
  assert.match(block(columns, ".eq-columns"), /align-items: stretch/);
  const list = block(columns, ".eq-custom-list");
  assert.match(list, /flex: 1 0 0/);
  assert.match(list, /min-block-size: 136px/);
  // A altura também não segue a janela: tela cheia não estica os trilhos.
  assert.doesNotMatch(block(css, ".eq-page"), /min-block-size/);
});

test("REF-061: o gráfico cresce e fica separado dos campos da banda", () => {
  const wide = base();
  assert.match(block(wide, ".eq-editor-body"), /display: grid;\s*gap: 16px/);
  assert.match(
    block(wide, ".eq-editor-body:has(> .eq-curve)"),
    /grid-template-rows: minmax\(0, 1fr\) auto/,
  );
  assert.match(block(wide, ".eq-chart"), /min-block-size: 234px/);
});

test("REF-061: criar e importar ficam fora da área que rola", async () => {
  for (const count of [0, 1, 8])
    await mount(count, (container) => {
      const list = container.querySelector(".eq-custom-list");
      assert.equal(list.querySelectorAll(".eq-preset-row").length, count);
      const library = container.querySelector(".eq-library");
      for (const name of [/Importar/, /Criar|Novo/]) {
        const button = [...library.querySelectorAll("button")].find((b) =>
          name.test(b.getAttribute("aria-label") ?? b.textContent),
        );
        assert.ok(button, String(name));
        assert.ok(!list.contains(button));
      }
    });
});

test("REF-061: o contorno de foco cabe na lista que rola", () => {
  const list = block(base(), ".eq-custom-list");
  assert.match(list, /padding: 4px/);
  assert.match(list, /margin: -4px/);
});

test("REF-062: o texto de lista vazia aparece só sem presets pessoais", async () => {
  const empty = (container) =>
    container.querySelector(".eq-custom-list > .eq-custom-empty");
  await mount(0, (container) => {
    assert.equal(empty(container)?.textContent, "Nenhum preset personalizado");
  });
  await mount(1, (container) => assert.equal(empty(container), null));
  await mount(
    0,
    (container) =>
      assert.equal(empty(container)?.textContent, "No custom presets"),
    { locale: "en" },
  );
});

test("REF-062: o texto some ao criar o primeiro preset e volta ao excluir o último", async () => {
  await mount(0, async (container, library) => {
    const empty = () => container.querySelector(".eq-custom-empty");
    await act(async () => library.accept(preset("Primeiro", "custom")));
    assert.equal(empty(), null);
    await act(async () => library.remove("Primeiro"));
    assert.ok(empty());
  });
});

test("REF-062: carregamento e falha não dizem que a lista está vazia", async () => {
  await mount(
    0,
    (container) =>
      assert.equal(container.querySelector(".eq-custom-empty"), null),
    { list: () => new Promise(() => {}) },
  );
  await mount(
    0,
    (container) => {
      assert.ok(container.querySelector('.eq-editor [role="alert"]'));
      assert.equal(container.querySelector(".eq-custom-empty"), null);
    },
    { list: () => Promise.reject(new Error("falha")) },
  );
});

test("REF-062: o texto fica no centro e não define a altura do painel", () => {
  const wide = base();
  assert.match(
    block(wide, ".eq-custom-list:has(> .eq-custom-empty)"),
    /align-content: center/,
  );
  const text = block(wide, "\n.eq-custom-empty");
  assert.match(text, /text-align: center/);
  // Cabe na lista de 136 px das duas colunas (REF-061).
  assert.match(text, /min-block-size: 40px/);
});
