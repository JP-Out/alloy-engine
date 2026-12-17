// REF-031: a janela Duplicar preset abre com um nome de cópia sugerido, no
// idioma da interface e distinto dos presets existentes; o campo continua
// editável e confirmar sem editar grava o nome sugerido. Renomear e Novo preset
// não mudam. Roda em processo próprio (veja o script `test`): registra globais
// de DOM.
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

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

const bands = [0, 1, 2, 3, 4].map((i) => ({
  index: i + 1,
  kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
  gainDb: i,
  frequencyHz: 500,
  bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
}));
const preset = (id, origin, name) => ({
  id,
  origin,
  name,
  schemaVersion: 1,
  revision: 1,
  bands,
});

async function mountEqualizer(locale, onDuplicate) {
  const { EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  );
  const { EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  );
  const { LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts");
  const { createRef } = await import("react");
  const library = new EqualizerLibrary({
    list: async () => [
      preset("rock", "factory", "Rock"),
      preset(
        "copy",
        "custom",
        locale === "en" ? "Copy of Rock" : "Cópia de Rock",
      ),
    ],
  });
  await library.load();
  library.select("rock");
  mockIPC((command, args) => {
    if (command === "duplicate_eq_preset") return onDuplicate(args.request);
    return command === "calculate_eq_response" ? [] : null;
  });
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
          heading: createRef(),
          demo: false,
          active: false,
        }),
      ),
    ),
  );
  await settle();
  return {
    library,
    unmount: async () => {
      await act(async () => root.unmount());
      container.remove();
      clearMocks();
    },
  };
}

async function click(element) {
  await act(async () => element.click());
  await settle();
}

async function fromMenu(id, label) {
  const row = document.querySelector(`[data-eq-preset="${id}"] .eq-preset-row`);
  assert.ok(row, `a linha do preset ${id} aparece`);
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

const field = () => document.querySelector("dialog form input");
const button = (label) =>
  [...document.querySelectorAll("dialog form button")].find(
    (item) => item.textContent === label,
  );

async function type(value) {
  const input = field();
  const setter = Object.getOwnPropertyDescriptor(
    window.HTMLInputElement.prototype,
    "value",
  ).set;
  await act(async () => {
    setter.call(input, value);
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await settle();
}

test("Duplicar sugere um nome de cópia distinto e grava o sugerido", async () => {
  const requests = [];
  const { library, unmount } = await mountEqualizer("pt-BR", (request) => {
    requests.push(request);
    return preset(`dup${requests.length}`, "custom", request.name);
  });
  try {
    // "Cópia de Rock" já existe: a sugestão recebe o número seguinte.
    await fromMenu("rock", "Duplicar");
    assert.equal(field().value, "Cópia de Rock (2)");
    await click(button("Confirmar"));
    assert.deepEqual(requests.at(-1), {
      preset: { id: "rock", expectedRevision: 1 },
      name: "Cópia de Rock (2)",
    });
    assert.equal(document.querySelector("dialog"), null);
    assert.equal(library.get("dup1").preset.name, "Cópia de Rock (2)");
    assert.equal(library.get("rock").preset.name, "Rock", "original intacto");

    // Duplicar a cópia não acumula prefixo e evita os nomes já usados.
    await fromMenu("copy", "Duplicar");
    assert.equal(field().value, "Cópia de Rock (3)");

    // O campo continua editável: o nome digitado é o gravado.
    await type("Meu Rock");
    await click(button("Confirmar"));
    assert.equal(requests.at(-1).name, "Meu Rock");

    // Renomear e Novo preset não recebem a sugestão.
    await fromMenu("copy", "Renomear");
    assert.equal(field().value, "Cópia de Rock");
    await click(button("Cancelar"));
    await click(document.querySelector('[aria-label="Novo preset"]'));
    assert.equal(field().value, "");
    await click(button("Cancelar"));
  } finally {
    await unmount();
  }
});

test("a sugestão segue o idioma da interface", async () => {
  const { unmount } = await mountEqualizer("en", () =>
    assert.fail("nada é gravado"),
  );
  try {
    await fromMenu("rock", "Duplicate");
    assert.equal(field().value, "Copy of Rock (2)");
    await click(button("Cancel"));
  } finally {
    await unmount();
  }
});

// Trabalho extra registrado na REF-031: um nome longo rola dentro do campo,
// sem alargar a janela (o campo media o texto com `field-sizing: content`).
test("o campo de nome ocupa a coluna e não cresce com o texto", async () => {
  const css = (
    await readFile(
      new URL("../../src/features/settings/settings.css", import.meta.url),
      "utf8",
    )
  ).replace(/\/\*[\s\S]*?\*\//g, "");
  const rule = css.match(/\.settings-association-select\s*\{([^}]*)\}/)?.[1];
  assert.ok(rule, "a regra do campo existe");
  assert.doesNotMatch(rule, /field-sizing: content/);
  assert.match(rule, /inline-size: 100%;/);
  assert.match(rule, /min-inline-size: 0;/);
});
