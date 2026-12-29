// REF-089: o aviso de versão nova no cabeçalho e as linhas em Sobre seguem o
// estado publicado pelo backend.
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

const base = {
  phase: "current",
  current: "0.5.0",
  version: null,
  notes: [],
  notesEn: [],
  progress: null,
  checkedAt: null,
  needsPassword: false,
  automatic: true,
};
const ready = {
  ...base,
  phase: "ready",
  version: "0.6.0",
  notes: ["Novidade A", "Novidade B"],
  notesEn: ["News A"],
};

let server;
let root;
let container;
let changes;
let keys;
let model;
let refuse = false;
const calls = [];

const responses = {
  watch_updates: (args) => {
    changes = args.changes;
    changes.onmessage(base);
    return null;
  },
  get_settings: () => settings,
  get_desktop_info: () => ({
    version: "0.5.0",
    commit: null,
    system: "linux",
    architecture: "x86_64",
    session: "",
    trayAvailable: true,
    trayEffective: false,
    autostart: "ready",
    autostartEnabled: false,
  }),
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
};
for (const command of [
  "search_updates",
  "cancel_update",
  "set_automatic_updates",
  "dismiss_failed_update",
  "apply_update",
  "open_release_notes",
])
  responses[command] = (args) => {
    calls.push([command, args]);
    if (command === "apply_update" && refuse)
      throw { code: "platform_unavailable", retryable: false };
    return null;
  };

const publish = async (status) => {
  await act(async () => changes.onmessage(status));
  await settle();
};
const press = async (element) => {
  await act(async () => element.click());
  await settle();
};
const trigger = () => container.querySelector(".update-trigger");
const panel = () => document.querySelector(".update-panel");
const button = (scope, text) =>
  [...scope.querySelectorAll("button")].find(
    (item) => item.textContent === text,
  );
const row = (label) =>
  [...container.querySelectorAll(".settings-row")].find((item) =>
    item.querySelector("dt")?.textContent.startsWith(label),
  );

before(async () => {
  server = await createAppServer();
  const { App } = await server.ssrLoadModule("/src/app.tsx");
  keys = await server.ssrLoadModule("/src/features/vata/keys-store.ts");
  model = await server.ssrLoadModule("/src/features/updates/model.ts");
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  await press(container.querySelector('button[aria-label="Configurações"]'));
});

beforeEach(async () => {
  refuse = false;
  await publish(base);
  calls.length = 0;
});

after(async () => {
  await act(async () => root?.unmount());
  clearMocks();
  await server?.close();
  window.close();
});

test("the header stays as it was while there is nothing to decide", async () => {
  for (const phase of [
    "unavailable",
    "current",
    "checking",
    "downloading",
    "failed",
  ]) {
    await publish({ ...base, phase });
    assert.equal(trigger(), null, phase);
  }
});

test("a ready version shows its news and restarts on request", async () => {
  await publish(ready);
  assert.equal(trigger().getAttribute("aria-label"), "Atualização pronta");
  assert.equal(panel(), null, "não abre sozinho");
  await press(trigger());
  assert.match(panel().textContent, /Alloy Engine 0\.6\.0/);
  assert.match(panel().textContent, /Já baixada\. Você usa a 0\.5\.0\./);
  assert.deepEqual(
    [...panel().querySelectorAll("li")].map((item) => item.textContent),
    ["Novidade A", "Novidade B"],
  );
  await press(button(panel(), "Ver todas as novidades"));
  await press(button(panel(), "Reiniciar e atualizar"));
  assert.deepEqual(
    calls.map(([command]) => command),
    ["open_release_notes", "apply_update"],
  );
  await publish({ ...ready, phase: "applying" });
  assert.equal(button(panel(), "Reiniciando…").disabled, true);
  await publish(ready);
  await press(button(panel(), "Depois"));
  assert.equal(panel(), null);
  assert.ok(trigger(), "o aviso continua no cabeçalho");
  assert.equal(calls.length, 2);
});

test("the panel says what the restart costs before it happens", async () => {
  const [draft] = [{ base: "", colors: "", undo: [] }];
  function Holder() {
    const [, set] = keys.useKeysDraft("vata-1");
    Holder.set = set;
    return null;
  }
  const extra = createRoot(document.createElement("div"));
  await act(async () => extra.render(createElement(Holder)));
  await publish({ ...ready, needsPassword: true });
  await press(trigger());
  assert.match(panel().textContent, /O sistema vai pedir a sua senha uma vez/);
  assert.doesNotMatch(panel().textContent, /cores ainda não gravadas/);
  await act(async () => Holder.set(() => draft));
  assert.match(panel().textContent, /cores ainda não gravadas/);
  await act(async () => keys.resetKeysDrafts());
  await press(button(panel(), "Depois"));
  await act(async () => extra.unmount());
});

test("a refused restart says that nothing changed", async () => {
  refuse = true;
  await publish(ready);
  await press(trigger());
  await press(button(panel(), "Reiniciar e atualizar"));
  assert.equal(
    panel().querySelector('[role="alert"]').textContent,
    "Não foi possível atualizar. Nada mudou.",
  );
  // Sem agente do polkit, a janela da senha não aparece: há outro caminho.
  await publish({ ...ready, needsPassword: true });
  assert.match(
    panel().querySelector('[role="alert"]').textContent,
    /atualize pelo comando de instalação/,
  );
  await press(button(panel(), "Depois"));
});

test("a version that went back explains itself once", async () => {
  await publish({ ...base, phase: "reverted", version: "0.6.0" });
  assert.match(panel().textContent, /A 0\.6\.0 não abriu/);
  assert.match(panel().textContent, /O Alloy voltou para a 0\.5\.0\./);
  await press(button(panel(), "Fechar"));
  assert.deepEqual(calls, [["dismiss_failed_update", {}]]);
  await publish(base);
  assert.equal(trigger(), null);
});

test("Sobre follows each step and offers the action of that step", async () => {
  const steps = [
    [base, "Ainda não conferido.", "Buscar agora", "search_updates"],
    [
      { ...base, phase: "checking" },
      "Procurando…",
      "Cancelar",
      "cancel_update",
    ],
    [
      { ...base, phase: "downloading", version: "0.6.0", progress: 42 },
      "Baixando a 0.6.0… 42%",
      "Cancelar",
      "cancel_update",
    ],
    [
      ready,
      "0.6.0 pronta para instalar",
      "Reiniciar e atualizar",
      "apply_update",
    ],
    [
      { ...base, phase: "failed", version: "0.6.0" },
      "Não foi possível baixar a 0.6.0. Nada mudou.",
      "Tentar de novo",
      "search_updates",
    ],
    [
      { ...base, phase: "failed" },
      "Sem conexão.",
      "Tentar de novo",
      "search_updates",
    ],
  ];
  for (const [status, detail, action, command] of steps) {
    await publish(status);
    const line = row("Atualizações");
    assert.equal(line.querySelector("p").textContent, detail);
    calls.length = 0;
    await press(button(line, action));
    assert.deepEqual(calls, [[command, {}]]);
  }
  await publish(base);
  await press(
    row("Baixar atualizações automaticamente").querySelector("[role=switch]"),
  );
  assert.deepEqual(calls.at(-1), [
    "set_automatic_updates",
    { automatic: false },
  ]);
});

test("a package from the distribution offers no action", async () => {
  await publish({ ...base, phase: "unavailable" });
  assert.match(
    row("Atualizações").textContent,
    /Esta instalação não se atualiza sozinha\./,
  );
  assert.equal(row("Atualizações").querySelector("button"), null);
  assert.equal(
    row("Baixar atualizações automaticamente").querySelector("[role=switch]")
      .disabled,
    true,
  );
});

test("the last check reads as today, yesterday or a date", () => {
  const now = new Date(2026, 11, 29, 21, 0);
  const at = (...parts) =>
    model.checkedText(
      new Date(...parts).getTime() / 1000,
      now,
      "pt-BR",
      (text) => text,
    );
  assert.equal(at(2026, 11, 29, 14, 20), "hoje, 14:20");
  assert.equal(at(2026, 11, 28, 20, 5), "ontem, 20:05");
  assert.equal(at(2026, 10, 3, 9, 0), "03/11/2026");
});
