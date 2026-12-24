// REF-028 e REF-029: Desfazer e Restaurar do editor do equalizador. O
// Desfazer tem o tamanho do Restaurar (botão de 36 px e ícone de 20 px, como no
// Figma), ocupa um lugar reservado à esquerda do Restaurar (a barra não se move
// quando ele aparece) e some depois de Restaurar, voltando só com uma nova
// edição. Roda em processo próprio (veja o script `test`): registra globais de DOM.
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

const factory = {
  id: "factory",
  origin: "factory",
  name: "Fábrica",
  schemaVersion: 1,
  revision: 0,
  bands: [0, 1, 2, 3, 4].map((i) => ({
    index: i + 1,
    kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
    gainDb: 0,
    frequencyHz: 500,
    bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
  })),
};

async function mountEqualizer() {
  const { EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  );
  const { EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  );
  const { createRef } = await import("react");
  // Preset de fábrica: Restaurar não pede confirmação e nada é gravado.
  const library = new EqualizerLibrary({
    list: async () => [factory],
    edit: () => assert.fail("o preset de fábrica não é gravado"),
  });
  await library.load();
  library.select(factory.id);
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
        active: true,
      }),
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

const actions = () => document.querySelector(".eq-toolbar-actions");
const undo = () =>
  actions().querySelector('.eq-undo-slot button[aria-label="Desfazer"]');
const restore = () =>
  actions().querySelector(
    'button[aria-label="Restaurar parâmetros do preset"]',
  );

async function edit(library, gainDb) {
  await act(async () => {
    library.previewBand(factory.id, 0, { gainDb });
    library.finish(factory.id);
  });
  await settle();
}

async function click(element) {
  await act(async () => element.click());
  await settle();
}

test("o lugar do Desfazer é fixo e do tamanho do botão (REF-028)", async () => {
  const css = (
    await readFile(
      new URL(
        "../../src/features/astro/equalizer/equalizer.css",
        import.meta.url,
      ),
      "utf8",
    )
  ).replace(/\/\*[\s\S]*?\*\//g, "");
  const body = (selector) =>
    css.match(
      new RegExp(
        `(?:^|[},])\\s*${selector.replace(".", "\\.")}\\s*\\{([^}]*)\\}`,
      ),
    )?.[1] ?? "";
  // O campo de ganho do Básico não passa da coluna da banda (revisão 3/5).
  const value = body(".eq-fader-value");
  assert.match(value, /max-inline-size: 100%;/);
  assert.match(value, /overflow: hidden;/);
  const slot = body(".eq-undo-slot");
  assert.match(slot, /inline-size: 36px;/);
  assert.match(slot, /block-size: 36px;/);
  assert.match(slot, /flex: none;/);
  assert.match(
    css,
    /\.eq-toolbar \.eq-tool,[^{]*\{[^}]*inline-size: 36px;[^}]*block-size: 36px;/,
    "o botão tem a mesma medida do lugar reservado",
  );
  // Na linha quebrada da janela estreita, as ações ficam à direita, como na
  // largura normal: o lugar vazio não vira recuo antes do Restaurar.
  const narrow = css.slice(css.indexOf("@container (max-width: 560px)"));
  assert.match(
    narrow,
    /^@container \(max-width: 560px\) \{[\s\S]*?\.eq-toolbar-actions \{\s*margin-inline-start: auto;\s*\}/,
  );
});

test("Desfazer tem o tamanho do Restaurar, fica à esquerda dele e some após Restaurar", async () => {
  const { library, unmount } = await mountEqualizer();
  try {
    for (const mode of ["basic", "advanced"]) {
      await act(async () => library.setMode(mode));
      await settle();
      const slot = actions().querySelector(".eq-undo-slot");
      assert.ok(
        slot !== null,
        `${mode}: o lugar do Desfazer existe sem histórico`,
      );
      assert.equal(undo() === null, true, `${mode}: sem edição, sem Desfazer`);
      assert.equal(
        slot.nextElementSibling === restore(),
        true,
        `${mode}: o lugar do Desfazer fica logo antes do Restaurar`,
      );

      await edit(library, 4);
      assert.ok(undo() !== null, `${mode}: a edição mostra o Desfazer`);
      assert.equal(
        actions().querySelector(".eq-undo-slot").nextElementSibling ===
          restore(),
        true,
        `${mode}: o Restaurar continua no mesmo lugar`,
      );
      for (const button of [undo(), restore()]) {
        assert.ok(button.classList.contains("eq-tool"));
        const icon = button.querySelector("svg");
        assert.equal(icon.getAttribute("width"), "20", "ícone de 20 px");
        assert.equal(icon.getAttribute("height"), "20", "ícone de 20 px");
      }

      // REF-029: Restaurar não deixa nada a desfazer.
      await click(restore());
      assert.equal(
        undo() === null,
        true,
        `${mode}: Restaurar esconde o Desfazer`,
      );
      assert.equal(library.get(factory.id).draft[0].gainDb, 0);
      assert.ok(actions().querySelector(".eq-undo-slot") !== null);

      // Uma nova edição traz o Desfazer, que desfaz só ela.
      await edit(library, -3);
      assert.ok(undo() !== null, `${mode}: a nova edição mostra o Desfazer`);
      await click(undo());
      assert.equal(library.get(factory.id).draft[0].gainDb, 0);
      assert.equal(undo() === null, true, `${mode}: nada mais a desfazer`);
    }
  } finally {
    await unmount();
  }
});

const setValue = Object.getOwnPropertyDescriptor(
  window.HTMLInputElement.prototype,
  "value",
).set;

/** Digita no campo controlado como o navegador faz. */
async function type(input, text) {
  await act(async () => {
    setValue.call(input, text);
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
}

/** Tecla no alvo; devolve se algum ouvinte a consumiu. */
async function key(target, init) {
  const event = new window.KeyboardEvent("keydown", {
    bubbles: true,
    cancelable: true,
    ...init,
  });
  await act(async () => target.dispatchEvent(event));
  await settle();
  return event.defaultPrevented;
}

const gainInputs = () => [
  ...document.querySelectorAll(".eq-fader-value input"),
];

test("Ctrl+Z aciona o Desfazer como o botão, também nos campos do editor (REF-029)", async () => {
  const { library, unmount } = await mountEqualizer();
  try {
    const gainOf = () => library.get(factory.id).draft[0].gainDb;
    assert.equal(
      await key(document.body, { key: "z", ctrlKey: true }),
      false,
      "sem histórico, o atalho não age",
    );
    await edit(library, 3);
    await edit(library, 5);
    assert.equal(
      undo().getAttribute("aria-keyshortcuts"),
      "Control+Z",
      "o botão anuncia o atalho",
    );
    // No campo de ganho, um texto ainda não aplicado é descartado primeiro, sem
    // o desfazer nativo do navegador (que alteraria outro campo).
    await type(gainInputs()[0], "2");
    assert.equal(await key(gainInputs()[0], { key: "z", ctrlKey: true }), true);
    assert.equal(gainInputs()[0].value, "+5");
    assert.equal(gainOf(), 5);
    // Fora de um campo de texto do editor, como na janela de nome, o atalho
    // não age: aqui, um campo de texto qualquer da página.
    const other = document.createElement("input");
    document.body.append(other);
    assert.equal(await key(other, { key: "z", ctrlKey: true }), false);
    other.remove();
    assert.equal(gainOf(), 5);
    // Com Shift ou Alt, não é o atalho.
    assert.equal(
      await key(document.body, { key: "Z", ctrlKey: true, shiftKey: true }),
      false,
    );
    assert.equal(await key(document.body, { key: "z", altKey: true }), false);
    assert.equal(gainOf(), 5);

    // Sem texto pendente, o Ctrl+Z no campo desfaz a última edição.
    assert.equal(await key(gainInputs()[0], { key: "z", ctrlKey: true }), true);
    assert.equal(gainOf(), 3, "desfaz a última edição");
    await edit(library, 5);
    assert.equal(await key(document.body, { key: "z", ctrlKey: true }), true);
    assert.equal(gainOf(), 3, "e também fora do campo");
    // Também com o foco num fader (controle não textual).
    const fader = document.querySelector('.eq-fader input[type="range"]');
    assert.equal(await key(fader, { key: "z", ctrlKey: true }), true);
    assert.equal(gainOf(), 0);
    assert.equal(undo() === null, true, "nada mais a desfazer");
    assert.equal(await key(document.body, { key: "z", ctrlKey: true }), false);
    // Sem nada a desfazer, o campo do editor ainda bloqueia o desfazer nativo.
    assert.equal(await key(gainInputs()[2], { key: "z", ctrlKey: true }), true);
    assert.equal(gainOf(), 0);

    // Depois de Restaurar, o atalho também não traz nada de volta.
    await edit(library, 6);
    await click(restore());
    assert.equal(await key(document.body, { key: "z", ctrlKey: true }), false);
    assert.equal(gainOf(), 0);
  } finally {
    await unmount();
  }
});

async function pointer(target, type, pointerId) {
  await act(async () =>
    target.dispatchEvent(
      new window.PointerEvent(type, { bubbles: true, pointerId }),
    ),
  );
  await settle();
}

test("Ctrl+Z não age durante um ajuste em andamento, mesmo de volta ao valor inicial (REF-029)", async () => {
  const { library, unmount } = await mountEqualizer();
  try {
    const gainOf = () => library.get(factory.id).draft[0].gainDb;
    await edit(library, 3);
    const fader = document.querySelector('.eq-fader input[type="range"]');
    // Arraste: pressiona, vai a 0 e volta a +3 sem soltar.
    await pointer(fader, "pointerdown", 7);
    for (const gainDb of [0, 3]) {
      await act(async () => library.previewBand(factory.id, 0, { gainDb }));
    }
    assert.equal(await key(fader, { key: "z", ctrlKey: true }), false);
    assert.equal(gainOf(), 3, "o ajuste em andamento não é desfeito");
    await pointer(document, "pointerup", 7);
    await act(async () => library.finish(factory.id));
    assert.equal(await key(fader, { key: "z", ctrlKey: true }), true);
    assert.equal(gainOf(), 0, "depois da soltura, desfaz");

    // Tecla de ajuste mantida no fader.
    await edit(library, 2);
    await key(fader, { key: "ArrowUp" });
    assert.equal(await key(fader, { key: "z", ctrlKey: true }), false);
    assert.equal(gainOf(), 2);
    await act(async () =>
      fader.dispatchEvent(
        new window.KeyboardEvent("keyup", { key: "ArrowUp", bubbles: true }),
      ),
    );
    assert.equal(await key(fader, { key: "z", ctrlKey: true }), true);
    assert.equal(gainOf(), 0);
  } finally {
    await unmount();
  }
});

test("Home, End ou seta mantidas num campo de texto não bloqueiam o Ctrl+Z (REF-029)", async () => {
  const { library, unmount } = await mountEqualizer();
  try {
    const gainOf = () => library.get(factory.id).draft[0].gainDb;
    for (const [mode, selector] of [
      ["basic", ".eq-fader-value input"],
      ["advanced", ".eq-field-box input"],
    ]) {
      await act(async () => library.setMode(mode));
      await settle();
      for (const held of ["Home", "End", "ArrowLeft"]) {
        await edit(library, 4);
        const input = document.querySelector(selector);
        // A tecla só move o cursor; o Ctrl+Z chega antes da soltura.
        await key(input, { key: held });
        assert.equal(await key(input, { key: "z", ctrlKey: true }), true);
        assert.equal(gainOf(), 0, `${mode}: ${held}`);
        await act(async () =>
          input.dispatchEvent(
            new window.KeyboardEvent("keyup", { key: held, bubbles: true }),
          ),
        );
      }
    }
  } finally {
    await unmount();
  }
});

test("o ganho das cinco bandas do modo Básico pode ser digitado (REF-028)", async () => {
  const { library, unmount } = await mountEqualizer();
  try {
    const gains = () =>
      library.get(factory.id).completed.map((band) => band.gainDb);
    const inputs = gainInputs();
    assert.equal(inputs.length, 5, "um campo por banda");
    assert.equal(inputs[0].getAttribute("aria-label"), "Banda 1, Ganho (dB)");
    assert.equal(inputs[0].getAttribute("inputmode"), "numeric");
    assert.equal(inputs[0].value, "0");

    await type(inputs[0], "+5");
    assert.equal(await key(inputs[0], { key: "Enter" }), false);
    await type(inputs[3], "−3 dB");
    await key(inputs[3], { key: "Enter" });
    assert.deepEqual(gains(), [5, 0, 0, -3, 0]);
    assert.equal(gainInputs()[0].value, "+5");
    assert.equal(gainInputs()[3].value, "−3", "exibe o sinal tipográfico");
    assert.equal(undo() !== null, true, "o valor digitado entra no Desfazer");

    // Fora da faixa ou fracionário: marcado como inválido e não aplicado.
    for (const text of ["8", "-9", "2,5", "abc"]) {
      await type(gainInputs()[1], text);
      assert.equal(gainInputs()[1].getAttribute("aria-invalid"), "true", text);
      await key(gainInputs()[1], { key: "Enter" });
      assert.deepEqual(gains(), [5, 0, 0, -3, 0], text);
    }
    // Esc devolve o valor atual.
    await key(gainInputs()[1], { key: "Escape" });
    assert.equal(gainInputs()[1].value, "0");
    assert.equal(gainInputs()[1].getAttribute("aria-invalid"), "false");

    await click(undo());
    assert.deepEqual(gains(), [5, 0, 0, 0, 0], "desfaz só a última digitada");
  } finally {
    await unmount();
  }
});
