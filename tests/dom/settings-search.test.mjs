// REF-075: a pesquisa nas Configurações, no App real com o IPC simulado.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, test } from "node:test";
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
  vataState,
  window,
} from "./support.mjs";

let server;
let App;
let root;
let container;
let calls;

const responses = {
  get_settings: () => settings,
  update_settings: ({ request }) => ({
    ...settings,
    settings: { ...settings.settings, ...request.patch },
    revision: 2,
  }),
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
  list_diagnostics: () => [],
  watch_vata: () => vataState,
};

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});
after(async () => {
  await server?.close();
  window.close();
});
beforeEach(async () => {
  calls = [];
  mockIPC((command, args) => {
    calls.push({ command, args });
    return responses[command]?.(args) ?? null;
  });
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  await click(byLabel("Configurações"));
});
afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
});

const byLabel = (label) => container.querySelector(`[aria-label="${label}"]`);
const field = () => container.querySelector('[role="searchbox"]');
const visible = (selector) =>
  [...container.querySelectorAll(selector)].filter(
    (item) => !item.closest("[hidden]"),
  );
const rows = () =>
  visible(".settings-cards .settings-row").map(
    (row) => row.querySelector("label, dt")?.textContent ?? row.textContent,
  );
const open = () => container.querySelector(".settings-page") !== null;
const status = () =>
  container.querySelector('.settings-heading [role="status"]').textContent;

async function click(element) {
  await act(async () => element.click());
  await settle();
}
async function type(text) {
  await act(async () => {
    const input = field();
    Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    ).set.call(input, text);
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
  });
  await settle();
}
async function press(key, target = document.activeElement, modifiers = {}) {
  const event = new window.KeyboardEvent("keydown", {
    ...modifiers,
    key,
    bubbles: true,
    cancelable: true,
  });
  await act(async () => target.dispatchEvent(event));
  await settle();
  return event;
}

test("typing leaves only the matching rows, ready to change", async () => {
  const total = rows().length;
  await type("anima");
  assert.deepEqual(rows(), [
    "Animações da interface",
    "Animações da prévia RGB",
    "Fluidez da prévia",
  ]);
  assert.deepEqual(
    visible(".settings-card h2").map((item) => item.textContent),
    ["Aparência", "Teclados"],
  );
  const nav = [...container.querySelectorAll(".settings-categories button")];
  assert.deepEqual(
    nav.filter((item) => !item.disabled).map((item) => item.textContent),
    ["Aparência1", "Teclados2"],
  );
  assert.equal(status(), "3 configurações encontradas");

  await click(visible('.settings-row [role="switch"]')[0]);
  const change = calls.find(({ command }) => command === "update_settings");
  assert.deepEqual(change.args.request.patch, { animations: true });
  assert.equal(rows().length, 3, "a linha continua à mostra");

  await click(byLabel("Limpar pesquisa"));
  assert.equal(field().value, "");
  assert.equal(rows().length, total);
  assert.equal(
    [...container.querySelectorAll(".settings-categories button")].some(
      (item) => item.disabled,
    ),
    false,
  );
});

test("every row on the page can be found by its own name", async () => {
  for (const label of rows()) {
    await type(label);
    assert.ok(rows().includes(label), label);
  }
});

test("no result says so", async () => {
  await type("bluetooth");
  assert.deepEqual(rows(), []);
  assert.equal(
    container.querySelector(".settings-no-results").textContent,
    "Nenhuma configuração encontradaTente outra palavra.",
  );
  assert.equal(status(), "Nenhuma configuração encontrada");
});

test("clearing returns to the previous scroll", async () => {
  const page = container.querySelector(".settings-page");
  page.scrollTop = 240;
  await type("te");
  assert.equal(page.scrollTop, 0);
  await type("tema");
  await press("Escape", field());
  assert.equal(page.scrollTop, 240);
});

test("Esc clears first, then leaves the field, then Settings", async () => {
  await type("tema");
  // Fora do campo também limpa antes de sair.
  const event = await press("Escape", document.body);
  assert.equal(event.defaultPrevented, true);
  assert.equal(field().value, "");
  assert.equal(open(), true);
  assert.equal(document.activeElement === field(), true);
  await press("Escape", field());
  assert.equal(open(), true);
  assert.equal(document.activeElement.tagName, "H1");
  await press("Escape");
  assert.equal(open(), false);
});

test("Ctrl+F goes to the field, except under a dialog", async () => {
  const event = await press("f", document.body, { ctrlKey: true });
  assert.equal(event.defaultPrevented, true);
  assert.equal(document.activeElement === field(), true);

  await type("log");
  const consult = visible(".settings-row button").find(
    (item) => item.textContent === "Consultar",
  );
  await click(consult);
  const dialog = container.querySelector("dialog");
  assert.equal(
    dialog.querySelector(".settings-row")?.hidden,
    false,
    "as linhas do diálogo não são filtradas",
  );
  const inside = await press("f", dialog, { ctrlKey: true });
  assert.equal(inside.defaultPrevented, false);
  await press("Escape", dialog);
  assert.equal(field().value, "log", "Esc do diálogo não limpa a pesquisa");
});

test("in a narrow window, clearing returns the focus to the magnifier", async () => {
  // Como a regra de settings.css até 580 px. O happy-dom, como o WebKitGTK,
  // mantém o campo escondido como activeElement.
  const style = document.createElement("style");
  style.textContent =
    ".settings-heading:not([data-search-open]) .settings-search { display: none; }";
  document.head.append(style);
  try {
    const opener = () => container.querySelector(".settings-search-open");
    for (const clear of [
      () => press("Escape", field()),
      () => click(byLabel("Limpar pesquisa")),
    ]) {
      await click(opener());
      assert.equal(document.activeElement === field(), true);
      await type("layout");
      await clear();
      assert.equal(field().value, "");
      assert.equal(document.activeElement === opener(), true);
    }
  } finally {
    style.remove();
  }
});

for (const outcome of ["preview", "failure"])
  test(`an import ${outcome} is never left inside a hidden card`, async () => {
    let finish;
    responses.preview_settings_import = () =>
      new Promise((resolve, reject) => {
        finish = () =>
          outcome === "preview"
            ? resolve({
                token: 1,
                revision: 1,
                preview: { patch: {}, ignoredFields: [], exceptions: [] },
              })
            : reject("Falha de teste.");
      });
    try {
      const button = visible(".settings-row button").find(
        (item) => item.textContent === "Importar",
      );
      await click(button);
      await type("tema");
      assert.ok(button.closest("[hidden]"));
      await act(async () => finish());
      await settle();
      assert.equal(field().value, "");
      const shown = container.querySelector(
        outcome === "preview"
          ? "dialog[open]"
          : '.settings-card [role="alert"]',
      );
      assert.ok(shown);
      assert.equal(shown.closest("[hidden]"), null);
      if (outcome === "preview") {
        await click(
          [...shown.querySelectorAll("button")].find(
            (item) => item.textContent === "Cancelar",
          ),
        );
      }
      assert.equal(document.activeElement === button, true);
    } finally {
      delete responses.preview_settings_import;
    }
  });

// O aviso sai depois da última linha do card e, com a janela baixa, abaixo dela.
for (const outcome of ["failure", "success"])
  test(`the ${outcome} of a data action is brought into view`, async () => {
    const shown = [];
    const native = window.Element.prototype.scrollIntoView;
    window.Element.prototype.scrollIntoView = function () {
      shown.push([this.getAttribute("role"), this.textContent]);
    };
    responses.preview_settings_import = () => Promise.reject("Falha de teste.");
    responses.reset_settings = () => ({ ...settings, revision: 2 });
    const press = (text, from = visible(".settings-row button")) =>
      click(from.find((item) => item.textContent === text));
    try {
      if (outcome === "failure") {
        await press("Importar");
        await settle();
        assert.equal(shown.at(-1)[0], "alert");
      } else {
        await press("Restaurar");
        assert.deepEqual(shown, []);
        await press("Restaurar", [
          ...container.querySelectorAll("dialog[open] button"),
        ]);
        await settle();
        assert.deepEqual(shown.at(-1), ["status", "Preferências restauradas."]);
      }
    } finally {
      window.Element.prototype.scrollIntoView = native;
      delete responses.preview_settings_import;
      delete responses.reset_settings;
    }
  });

test("a device result opens its settings", async () => {
  await type("layout");
  const [result] = visible(".settings-device-row");
  assert.match(result.textContent, /^LayoutRedragon VATA PRO/);
  await click(result);
  assert.equal(open(), false);
  assert.ok(container.querySelector(".vata-settings"));
});
