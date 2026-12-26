// REF-074: botões da janela no cabeçalho, no lugar da barra do sistema. Só
// aparecem quando o backend diz que são do Alloy; no Hyprland e em sessão
// desconhecida ele não avisa nada, e o cabeçalho fica como era.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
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
let root;
let container;
let changes;
let index = 0;
let actions = [];

const responses = {
  get_settings: () => settings,
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
  watch_window_frame: (args) => {
    changes = args.changes;
    return null;
  },
  control_window: ({ action }) => {
    actions.push(action);
    return null;
  },
};

const report = async (message) => {
  await act(async () =>
    window.__TAURI_INTERNALS__.runCallback(changes.id, {
      message,
      index: index++,
    }),
  );
  await settle();
};

const header = () => container.querySelector(".alloy-header");
const labels = () =>
  [...header().querySelectorAll("button")].map((button) =>
    button.getAttribute("aria-label"),
  );
const button = (label) =>
  header().querySelector(`button[aria-label="${label}"]`);
const outlined = () =>
  container.querySelector(".alloy-window").hasAttribute("data-outlined");
const pointer = (target, type, init = {}) =>
  act(async () =>
    target.dispatchEvent(
      new window.PointerEvent(type, {
        bubbles: true,
        button: 0,
        buttons: 1,
        ...init,
      }),
    ),
  );
const doubleClick = (target) =>
  act(async () =>
    target.dispatchEvent(new window.MouseEvent("dblclick", { bubbles: true })),
  );

before(async () => {
  server = await createAppServer();
  const { App } = await server.ssrLoadModule("/src/app.tsx");
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
});

beforeEach(() => {
  actions = [];
});

after(async () => {
  await act(async () => root?.unmount());
  clearMocks();
  await server?.close();
  window.close();
});

test("without a report from the backend the header has no window buttons", async () => {
  assert.equal(labels().length, 2);
  assert.ok(labels().includes("Configurações"));
  assert.equal(outlined(), false);
  await pointer(header(), "pointerdown", { clientX: 300, clientY: 20 });
  await pointer(header(), "pointermove", { clientX: 340, clientY: 20 });
  await doubleClick(header());
  assert.deepEqual(actions, []);
});

test("a floating window has the three buttons after the gear", async () => {
  await report({ controls: true, maximized: false });
  assert.deepEqual(labels().slice(1), [
    "Configurações",
    "Minimizar",
    "Maximizar",
    "Fechar",
  ]);
  assert.equal(outlined(), true);
  for (const label of ["Minimizar", "Maximizar", "Fechar"]) {
    assert.equal(button(label).dataset.tooltip, label);
    await act(async () => button(label).click());
  }
  assert.deepEqual(actions, ["minimize", "toggle_maximize", "close"]);
});

test("a maximized window offers Restaurar and loses the outline", async () => {
  await report({ controls: true, maximized: true });
  assert.equal(button("Maximizar"), null);
  assert.equal(outlined(), false);
  await act(async () => button("Restaurar").click());
  assert.deepEqual(actions, ["toggle_maximize"]);
  await report({ controls: true, maximized: false });
  assert.equal(button("Restaurar"), null);
  assert.equal(outlined(), true);
});

test("the empty part of the header moves the window, once per drag", async () => {
  await pointer(header(), "pointerdown", { clientX: 300, clientY: 20 });
  await pointer(header(), "pointermove", { clientX: 302, clientY: 20 });
  assert.deepEqual(actions, [], "a small slip is still a click");
  await pointer(header(), "pointermove", { clientX: 310, clientY: 20 });
  await pointer(header(), "pointermove", { clientX: 330, clientY: 20 });
  assert.deepEqual(actions, ["move"]);
});

test("a button released outside the page does not start a drag later", async () => {
  await pointer(header(), "pointerdown", { clientX: 300, clientY: 20 });
  await pointer(header(), "pointermove", {
    clientX: 340,
    clientY: 20,
    buttons: 0,
  });
  await pointer(header(), "pointermove", { clientX: 380, clientY: 20 });
  assert.deepEqual(actions, []);
});

test("only the main button moves, and never from a control", async () => {
  await pointer(header(), "pointerdown", { clientX: 300, button: 2 });
  await pointer(header(), "pointermove", { clientX: 340 });
  const icon = button("Fechar").querySelector("svg");
  await pointer(icon, "pointerdown", { clientX: 300 });
  await pointer(header(), "pointermove", { clientX: 340 });
  await doubleClick(icon);
  assert.deepEqual(actions, []);
});

test("a double click on the header maximizes or restores", async () => {
  await doubleClick(header().querySelector(".alloy-wordmark"));
  assert.deepEqual(actions, ["toggle_maximize"]);
});
