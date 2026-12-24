// REF-023: "Controles de janela" informa o que a janela mostra de fato e, sem
// efeito, o motivo. O resultado vem do backend e é relido a cada mudança.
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
let root;
let container;
let decoration = "compositor";
let current = settings;
let reads = 0;
const patches = [];

const responses = {
  get_settings: () => current,
  update_settings: ({ request }) => {
    patches.push(request.patch);
    current = {
      ...current,
      settings: { ...current.settings, ...request.patch },
      revision: current.revision + 1,
    };
    if (request.patch.windowControls === "always_show") decoration = "titlebar";
    return current;
  },
  get_desktop_info: () => {
    reads += 1;
    return {
      version: "0.0.0",
      commit: null,
      system: "linux",
      architecture: "x86_64",
      session: "Hyprland",
      decoration,
      trayAvailable: false,
      trayEffective: false,
      autostart: "unavailable",
      autostartEnabled: false,
    };
  },
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
};

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  await act(async () =>
    container.querySelector('button[aria-label="Configurações"]').click(),
  );
  await settle();
});

after(async () => {
  await act(async () => root?.unmount());
  clearMocks();
  await server?.close();
  window.close();
});

const shows = (text) => container.textContent.includes(text);

test("choosing Always show applies it at once and names who draws the bar", async () => {
  assert.ok(shows("O compositor gerencia a janela."));
  const trigger = [...container.querySelectorAll("button")].find(
    (button) => button.textContent.trim() === "Automático",
  );
  await act(async () => trigger.click());
  await settle();
  const option = [...document.querySelectorAll('[role="option"]')].find(
    (item) => item.textContent.trim() === "Sempre exibir",
  );
  await act(async () => option.click());
  await settle();
  assert.deepEqual(patches, [{ windowControls: "always_show" }]);
  assert.ok(shows("O Alloy mostra a própria barra de título"));
  assert.ok(!shows("O compositor gerencia a janela."));
});

test("changing the theme rereads the window, so the bar follows it", async () => {
  const before = reads;
  await act(async () =>
    container.querySelector('button[aria-label="Ativar tema claro"]').click(),
  );
  await settle();
  assert.ok(reads > before);
});

test("an option without effect states the reason", async () => {
  for (const [value, text] of [
    ["unconfirmed", "não reconhece esta sessão e ela pode não aparecer"],
    ["kept", "pode não haver outro modo de fechar a janela"],
    ["failed", "O sistema recusou a mudança"],
  ]) {
    decoration = value;
    await act(async () => window.dispatchEvent(new window.Event("focus")));
    await settle();
    assert.ok(shows(text), value);
  }
});
