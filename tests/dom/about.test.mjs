// REF-076: em Sobre, cada rótulo e o seu valor formam um par de `dl`. Com
// `span` numa linha flex, o WebKitGTK os tira da árvore de acessibilidade.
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
let root;
let container;

const responses = {
  get_settings: () => settings,
  get_desktop_info: () => ({
    version: "1.2.3",
    commit: "abc1234",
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
};

before(async () => {
  server = await createAppServer();
  const { App } = await server.ssrLoadModule("/src/app.tsx");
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

test("Sobre pairs every label with its value in a description list", () => {
  const card = document.getElementById("settings-about").parentElement;
  const rows = [...card.querySelectorAll(":scope > dl > .settings-row")];
  const pairs = rows.map((row) => {
    assert.deepEqual(
      [...row.children].map((item) => item.tagName),
      ["DT", "DD"],
    );
    return [...row.children].map((item) => item.textContent);
  });
  assert.deepEqual(
    pairs.map(([label]) => label),
    [
      "Versão do Alloy Engine",
      "Ambiente de execução",
      "Licença",
      "Repositório",
      "Créditos",
    ],
  );
  assert.match(pairs[0][1], /^1\.2\.3 · abc1234/);
  assert.equal(pairs[1][1], "Linux · Hyprland · x86_64");
  for (const [label, value] of pairs) assert.ok(value.trim(), label);
  assert.equal(card.querySelectorAll(".settings-row").length, rows.length);
});
