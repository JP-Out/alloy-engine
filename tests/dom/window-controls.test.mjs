// REF-073: a janela segue o ambiente. "Controles de janela" saiu de Aparência;
// o valor salvo continua legível, mas não aparece em tela nenhuma.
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
let imported = {};
const current = {
  ...settings,
  settings: { ...settings.settings, windowControls: "always_show" },
};

const responses = {
  get_settings: () => current,
  get_desktop_info: () => ({
    version: "0.0.0",
    commit: null,
    system: "linux",
    architecture: "x86_64",
    session: "Hyprland",
    trayAvailable: false,
    trayEffective: false,
    autostart: "unavailable",
    autostartEnabled: false,
  }),
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
  preview_settings_import: () => ({
    token: 1,
    revision: current.revision,
    preview: { patch: imported, ignoredFields: [], exceptions: [] },
  }),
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

const button = (label) =>
  [...document.querySelectorAll("button")].find(
    (item) => item.textContent.trim() === label,
  );

async function previewImport(patch) {
  imported = patch;
  await act(async () => button("Importar").click());
  await settle();
  const dialog = document.querySelector('[role="dialog"], dialog');
  const text = dialog.textContent;
  await act(async () => button("Cancelar").click());
  await settle();
  return text;
}

test("Aparência has no window controls option, even with one saved", () => {
  assert.match(container.textContent, /Animações da interface/);
  for (const text of ["Controles de janela", "Sempre exibir", "always_show"])
    assert.ok(!container.textContent.includes(text), text);
});

test("importing an old file does not announce the retired option", async () => {
  const only = await previewImport({ windowControls: "hide" });
  assert.match(only, /Nenhuma preferência global será alterada\./);
  assert.doesNotMatch(only, /janela|hide/);

  const mixed = await previewImport({ windowControls: "hide", theme: "light" });
  assert.match(mixed, /Tema/);
  assert.doesNotMatch(mixed, /janela|hide|Nenhuma preferência/);
});
