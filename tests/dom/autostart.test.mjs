// REF-069: a linha do Hyprland só aparece onde a sessão não lê a pasta de
// início automático. GNOME, KDE e o Hyprland com uwsm precisam só da chave.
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

const LINE = "Cole a linha na configuração do Hyprland para concluir.";
const UNKNOWN = "Esta sessão pode não abrir o Alloy sozinha.";
const FAILURE = "Não foi possível alterar o início automático.";
const NEEDS = "Requer início automático e bandeja.";

let server;
let root;
let container;
let current = settings;
let desktop;
let refuse = false;
let copies = 0;
const patches = [];

const responses = {
  get_settings: () => current,
  update_settings: ({ request }) => {
    patches.push(request.patch);
    if (refuse) throw { code: "autostart_failure", retryable: true };
    current = {
      ...current,
      settings: { ...current.settings, ...request.patch },
      revision: current.revision + 1,
    };
    if ("autostart" in request.patch)
      desktop.autostartEnabled = request.patch.autostart;
    return current;
  },
  get_desktop_info: () => ({
    version: "0.0.0",
    commit: null,
    system: "linux",
    architecture: "x86_64",
    session: "",
    decoration: "system",
    trayAvailable: true,
    trayEffective: false,
    ...desktop,
  }),
  copy_autostart_line: () => {
    copies += 1;
    return null;
  },
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
};

const row = (label) =>
  [...container.querySelectorAll(".settings-row")].find(
    (item) => item.querySelector("label")?.textContent === label,
  );
const toggle = (label) => row(label).querySelector('[role="switch"]');
const copy = () =>
  row("Iniciar com o sistema").querySelector(".settings-row-actions button");
const press = async (element) => {
  await act(async () => element.click());
  await settle();
};
const session = async (next) => {
  desktop = { autostartEnabled: false, trayAvailable: true, ...next };
  await act(async () => window.dispatchEvent(new window.Event("focus")));
  await settle();
};

before(async () => {
  desktop = { autostart: "ready", autostartEnabled: false };
  server = await createAppServer();
  const { App } = await server.ssrLoadModule("/src/app.tsx");
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  await press(container.querySelector('button[aria-label="Configurações"]'));
});

beforeEach(() => {
  refuse = false;
  patches.length = 0;
});

after(async () => {
  await act(async () => root?.unmount());
  clearMocks();
  await server?.close();
  window.close();
});

test("a session that reads the folder needs only the switch", async () => {
  await session({ autostart: "ready" });
  const autostart = toggle("Iniciar com o sistema");
  assert.equal(autostart.disabled, false);
  assert.equal(toggle("Iniciar minimizado").disabled, true);
  await press(autostart);
  assert.deepEqual(patches, [{ autostart: true }]);
  assert.equal(
    toggle("Iniciar com o sistema").getAttribute("aria-checked"),
    "true",
  );
  assert.equal(row("Iniciar com o sistema").querySelector("p"), null);
  assert.equal(copy(), null);
  assert.ok(!container.textContent.includes("Hyprland"));

  assert.equal(toggle("Iniciar minimizado").disabled, false);
  await press(toggle("Iniciar minimizado"));
  assert.deepEqual(patches.at(-1), { startMinimized: true });
});

test("Hyprland that ignores the folder offers the line once enabled", async () => {
  await session({ autostart: "hyprland" });
  assert.ok(!container.textContent.includes(LINE));
  await press(toggle("Iniciar com o sistema"));
  assert.ok(row("Iniciar com o sistema").textContent.includes(LINE));
  assert.equal(copy().textContent, "Copiar linha");
  await press(copy());
  assert.equal(copies, 1);
  assert.equal(copy().textContent, "Linha copiada");
});

test("an unknown session is warned, without the Hyprland line", async () => {
  await session({ autostart: "unconfirmed", autostartEnabled: true });
  assert.ok(row("Iniciar com o sistema").textContent.includes(UNKNOWN));
  assert.equal(copy(), null);
  assert.ok(!container.textContent.includes(LINE));
});

test("a refused change stays off and says so in its row", async () => {
  await session({ autostart: "ready" });
  refuse = true;
  await press(toggle("Iniciar com o sistema"));
  const autostart = row("Iniciar com o sistema");
  assert.equal(
    toggle("Iniciar com o sistema").getAttribute("aria-checked"),
    "false",
  );
  assert.equal(autostart.querySelector('[role="alert"]').textContent, FAILURE);
  assert.equal(container.textContent.split(FAILURE).length, 2);
  refuse = false;
  await press(toggle("Iniciar com o sistema"));
  assert.ok(!container.textContent.includes(FAILURE));
});

test("without the installed version or a tray the switches are locked", async () => {
  await session({ autostart: "unavailable" });
  assert.equal(toggle("Iniciar com o sistema").disabled, true);
  assert.ok(
    row("Iniciar com o sistema").textContent.includes(
      "Disponível só na versão instalada.",
    ),
  );
  await session({
    autostart: "ready",
    autostartEnabled: true,
    trayAvailable: false,
  });
  assert.equal(toggle("Iniciar minimizado").disabled, true);
  assert.ok(row("Iniciar minimizado").textContent.includes(NEEDS));
});
