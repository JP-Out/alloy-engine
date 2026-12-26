// REF-005: os menus suspensos usam o seletor compartilhado extraído do Noise
// Gate, sem `<select>` nativo. O happy-dom não calcula estilos nem o
// `:focus-visible`: o teste cobre estrutura, teclado, foco e a marca de foco
// silencioso; o visual fica para o WebKitGTK real.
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
  inventory,
  mockIPC,
  settings,
  settle,
  window,
} from "./support.mjs";

let server;
let App;
let Select;
let SettingsDialog;
let root;
let container;
let updates;

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
  ({ Select } = await server.ssrLoadModule("/src/components/ui/select.tsx"));
  ({ SettingsDialog } = await server.ssrLoadModule(
    "/src/features/settings/controls.tsx",
  ));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function mount(element) {
  updates = [];
  let current = structuredClone(settings);
  const responses = {
    get_settings: () => current,
    update_settings: ({ request }) => {
      updates.push(request.patch);
      current = {
        ...current,
        settings: { ...current.settings, ...request.patch },
        revision: current.revision + 1,
      };
      return current;
    },
    list_inventory: () => inventory,
    refresh_inventory: () => inventory,
    watch_inventory: () => inventory,
    get_home_view_preference: () => ({ view: "grid", revision: 0 }),
    save_session_route: () => [],
  };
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

/** Clique do ponteiro: o pointerdown marca a interação como do mouse. */
async function tap(element) {
  await act(async () => {
    element.dispatchEvent(
      new window.PointerEvent("pointerdown", { bubbles: true }),
    );
    element.focus();
  });
  await click(element);
}

async function press(key, target = document.activeElement ?? document.body) {
  const event = new window.KeyboardEvent("keydown", {
    key,
    bubbles: true,
    cancelable: true,
  });
  await act(async () => {
    target.dispatchEvent(event);
  });
  await settle();
  return event;
}

// Só valores primitivos nas asserções: um nó do DOM numa falha seria
// inspecionado por inteiro pelo relatório do node:test.
const list = () => document.querySelector('[role="listbox"]');
const options = () =>
  [...document.querySelectorAll('[role="option"]')].map((option) =>
    option.textContent.trim(),
  );
const focused = () => document.activeElement?.textContent.trim() ?? null;
const ring = () => document.documentElement.hasAttribute("data-focus-ring");
const named = (element) =>
  element
    .getAttribute("aria-labelledby")
    .split(" ")
    .map((id) => document.getElementById(id)?.textContent.trim());

/** Gatilho associado ao rótulo visível de uma linha das Configurações. */
function trigger(label) {
  const element = [...document.querySelectorAll(".settings-row label")].find(
    (candidate) => candidate.textContent.trim() === label,
  );
  assert.ok(element, `rótulo ${label}`);
  return document.getElementById(element.htmlFor);
}

test("Configurações: seletores sem <select> nativo, no padrão do Noise Gate", async () => {
  await mount(createElement(App));
  try {
    await click(document.querySelector('[aria-label="Configurações"]'));
    assert.equal(document.querySelectorAll("select").length, 0);
    const triggers = document.querySelectorAll(".settings-page .alloy-select");
    assert.ok(triggers.length >= 9, `${triggers.length} seletores`);
    for (const element of triggers) {
      assert.equal(element.getAttribute("aria-haspopup"), "listbox");
      assert.equal(element.tagName, "BUTTON");
    }

    // O nome acessível combina o rótulo visível com o valor atual.
    const theme = trigger("Tema");
    assert.deepEqual(named(theme), ["Tema", "Escuro"]);

    // Aberto pelo ponteiro: o foco vai à opção escolhida.
    await tap(theme);
    assert.ok(list(), "lista aberta");
    assert.equal(theme.getAttribute("data-state"), "open");
    assert.equal(theme.getAttribute("aria-expanded"), "true");
    assert.deepEqual(options(), ["Acompanhar o sistema", "Claro", "Escuro"]);
    assert.equal(focused(), "Escuro");
    assert.equal(
      document
        .querySelector('[role="option"][aria-selected="true"]')
        .textContent.trim(),
      "Escuro",
    );

    // Escolher fecha a lista, grava e devolve o foco ao gatilho.
    await click(document.querySelectorAll('[role="option"]')[1]);
    assert.equal(list(), null, "lista fechada");
    assert.deepEqual(updates, [{ theme: "light" }]);
    assert.equal(document.activeElement === theme, true, "foco no gatilho");
    assert.deepEqual(named(theme), ["Tema", "Claro"]);

    // Escolher o valor atual não grava de novo, como no seletor nativo.
    await click(theme);
    await click(
      document.querySelector('[role="option"][aria-selected="true"]'),
    );
    assert.equal(updates.length, 1);

    // Limiar padrão: desabilitado enquanto o alerta de bateria está desligado.
    assert.equal(trigger("Limiar padrão").disabled, true);
  } finally {
    await unmount();
  }
});

test("teclado: setas abrem e percorrem; Esc e Tab fecham no gatilho", async () => {
  await mount(createElement(App));
  try {
    await click(document.querySelector('[aria-label="Configurações"]'));
    const language = trigger("Idioma");
    await act(async () => language.focus());

    await press("ArrowDown", language);
    assert.ok(list(), "aberta pela seta");
    assert.equal(focused(), "Português");
    assert.equal(list().hasAttribute("data-arrows"), false);
    await press("ArrowDown");
    assert.equal(focused(), "English");
    assert.equal(list().hasAttribute("data-arrows"), true, "destaque próprio");
    await press("ArrowDown");
    assert.equal(focused(), "Idioma do sistema", "volta ao início");
    await press("End");
    assert.equal(focused(), "English");
    await press("Home");
    assert.equal(focused(), "Idioma do sistema");
    await press("ArrowUp");
    assert.equal(focused(), "English", "vai ao fim");

    // Esc fecha só a lista: a tela continua nas Configurações.
    const escape = await press("Escape");
    assert.equal(escape.defaultPrevented, true);
    assert.equal(list(), null);
    assert.ok(document.querySelector(".settings-page"), "rota mantida");
    assert.equal(document.activeElement === language, true);
    assert.equal(ring(), false, "setas e Esc não mostram o contorno");
    assert.deepEqual(updates, [], "nada foi gravado");

    // Tab dentro da lista fecha e o foco volta ao gatilho.
    await press("ArrowUp", language);
    assert.ok(list());
    await press("Tab");
    assert.equal(list(), null);
    assert.equal(document.activeElement === language, true);
    assert.equal(ring(), true, "Tab mostra o contorno");

    // Pelo ponteiro, Esc devolve o foco sem o contorno de teclado (REF-008).
    await tap(language);
    assert.ok(list());
    await press("Escape");
    assert.equal(list(), null);
    assert.equal(document.activeElement === language, true);
    assert.equal(ring(), false, "sem contorno após o mouse");
  } finally {
    await unmount();
  }
});

test("opções desabilitadas são puladas e o estado ocupado não abre", async () => {
  const changes = [];
  const render = (props) =>
    act(async () =>
      root.render(
        createElement(Select, {
          label: "Destino",
          value: "a",
          options: [
            { value: "a", label: "A" },
            { value: "b", label: "B", disabled: true },
            { value: "c", label: "C" },
          ],
          onChange: (value) => changes.push(value),
          ...props,
        }),
      ),
    );
  await mount(createElement("span"));
  try {
    await render({});
    const element = container.querySelector(".alloy-select");
    assert.equal(element.getAttribute("aria-label"), "Destino · A");
    await click(element);
    assert.equal(focused(), "A");
    await press("ArrowDown");
    assert.equal(focused(), "C", "pula a opção desabilitada");
    const disabled = document.querySelector('[aria-disabled="true"]');
    assert.equal(disabled.textContent.trim(), "B");
    await click(disabled);
    assert.ok(list(), "a opção desabilitada não fecha a lista");
    assert.deepEqual(changes, []);
    await press("Escape");

    await render({ busy: true });
    assert.equal(element.getAttribute("aria-disabled"), "true");
    await click(element);
    assert.equal(list(), null, "ocupado, não abre");

    // Desabilitado com a lista aberta: fecha e não reabre sozinho.
    await render({});
    await click(element);
    assert.ok(list());
    await render({ disabled: true });
    assert.equal(list(), null);
    await render({});
    assert.equal(list(), null);
  } finally {
    await unmount();
  }
});

test("num diálogo modal, a lista fica dentro do <dialog>", async () => {
  await mount(
    createElement(
      "dialog",
      { open: true },
      createElement(Select, {
        label: "Intervalo",
        value: "1",
        options: [
          { value: "1", label: "1 dia" },
          { value: "7", label: "7 dias" },
        ],
        onChange() {},
      }),
    ),
  );
  try {
    await click(container.querySelector(".alloy-select"));
    assert.ok(list());
    assert.equal(list().closest("dialog") !== null, true);
  } finally {
    await unmount();
  }
});

test("clicar no rótulo só foca o gatilho, como no seletor nativo", async () => {
  await mount(createElement(App));
  try {
    await click(document.querySelector('[aria-label="Configurações"]'));
    const label = [...document.querySelectorAll(".settings-row label")].find(
      (candidate) => candidate.textContent.trim() === "Tema",
    );
    const theme = trigger("Tema");
    await tap(label);
    assert.equal(list(), null, "o rótulo não abre a lista");
    assert.equal(document.activeElement === theme, true, "foco no gatilho");

    // Com a lista aberta, o clique no rótulo a fecha sem reabrir.
    await click(theme);
    assert.ok(list());
    await tap(label);
    assert.equal(list(), null, "fechada e não reaberta");
    assert.deepEqual(updates, []);
  } finally {
    await unmount();
  }
});

test("num diálogo, o Esc da lista não fecha o diálogo", async () => {
  let closed = 0;
  await mount(
    createElement(
      SettingsDialog,
      { label: "Importar", onClose: () => (closed += 1) },
      createElement(Select, {
        label: "Associar",
        value: "",
        options: [
          { value: "", label: "Não importar" },
          { value: "vata-1", label: "VATA" },
        ],
        onChange() {},
      }),
    ),
  );
  const dialog = container.querySelector("dialog");
  const cancel = () =>
    act(async () => {
      dialog.dispatchEvent(new window.Event("cancel", { cancelable: true }));
    });
  try {
    await click(container.querySelector(".alloy-select"));
    assert.ok(list());
    const escape = await press("Escape");
    assert.equal(escape.defaultPrevented, true, "a lista consumiu o Esc");
    // O navegador pode enviar o cancel do Esc mesmo assim.
    await cancel();
    assert.equal(list(), null, "lista fechada");
    assert.equal(closed, 0, "o diálogo continua aberto");

    // Sem lista aberta, Esc fecha o diálogo normalmente.
    await press("Escape", dialog);
    await cancel();
    assert.equal(closed, 1);
  } finally {
    await unmount();
  }
});
