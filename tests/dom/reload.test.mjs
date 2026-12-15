// REF-011: Recarregar mantém a tela atual. A recarga real (item Recarregar do
// menu de contexto do WebKitGTK, F5 ou Ctrl+R) troca o documento inteiro; o
// teste reproduz a troca: `pagehide` no documento atual, desmontagem e nova
// montagem com a entrada de navegação marcada como `reload`.
import assert from "node:assert/strict";
import { after, afterEach, before, test } from "node:test";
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
  vata,
  vataState,
  window,
} from "./support.mjs";

const calls = [];
let devices = [vata];
let changes = null;
const current = () => ({ ...inventory, devices });
const responses = {
  get_settings: () => settings,
  list_inventory: current,
  refresh_inventory: current,
  watch_inventory: (args) => {
    changes = args.changes;
    return current();
  },
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
  watch_vata: () => vataState,
};

let server;
let App;
let root;
let container;
const original = performance.getEntriesByType;

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

afterEach(() => {
  performance.getEntriesByType = original;
  window.sessionStorage.clear();
  devices = [vata];
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Abre o documento; `reload` marca a entrada de navegação como recarga. */
async function open({ reload = false } = {}) {
  performance.getEntriesByType = (type) =>
    type === "navigation" ? [{ type: reload ? "reload" : "navigate" }] : [];
  calls.length = 0;
  mockIPC((command, args) => {
    calls.push({ command, args });
    return responses[command]?.(args) ?? null;
  });
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
}

async function close() {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
}

/** O documento sai como numa recarga e o seguinte abre no lugar dele. */
async function reload() {
  await act(async () => {
    window.dispatchEvent(new window.Event("pagehide"));
  });
  await close();
  await open({ reload: true });
}

async function click(element) {
  await act(async () => {
    element.click();
  });
  await settle();
}

async function press(key) {
  await act(async () => {
    (document.activeElement ?? document.body).dispatchEvent(
      new window.KeyboardEvent("keydown", {
        key,
        bubbles: true,
        cancelable: true,
      }),
    );
  });
  await settle();
}

async function mouse(button) {
  const target = document.querySelector("main");
  await act(async () => {
    for (const type of ["mousedown", "mouseup"])
      target.dispatchEvent(
        new window.MouseEvent(type, {
          button,
          bubbles: true,
          cancelable: true,
        }),
      );
  });
  await settle();
}
const back = () => mouse(3);
const forward = () => mouse(4);

const heading = () => document.querySelector("h1")?.textContent ?? null;
const card = () => document.querySelector(`[data-device-id="${vata.id}"]`);
const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const onDevice = () => document.querySelector(".device-layout") !== null;
const onSettings = () => document.querySelector(".settings-page") !== null;
const count = (name) => calls.filter(({ command }) => command === name).length;
const writes = () => calls.filter(({ command }) => /^apply_/.test(command));

test("recarregar uma tela interna mantém o periférico, a tela e o histórico", async () => {
  await open();
  try {
    await click(card());
    await click(byLabel("Configurações do dispositivo"));
    const inner = heading();
    assert.notEqual(inner, "Iluminação");

    await reload();
    assert.equal(onDevice(), true, "o periférico continua aberto");
    assert.equal(heading(), inner, "a mesma tela interna");
    assert.equal(document.activeElement?.tagName, "H1", "foco no título");
    assert.equal(count("save_session_route"), 0, "o histórico não mudou");
    assert.equal(count("refresh_inventory"), 1, "o inventário foi consultado");
    assert.deepEqual(writes(), [], "nenhuma escrita física");

    // O histórico anterior à recarga continua o mesmo, sem entradas novas.
    await back();
    assert.equal(heading(), "Iluminação");
    await back();
    assert.equal(onDevice(), false, "a Home de origem");
    await back();
    assert.equal(onDevice(), false, "não havia nada antes da Home");
    await forward();
    await forward();
    assert.equal(heading(), inner);
  } finally {
    await close();
  }
});

test("recarregar as Configurações mantém a tela e a rota por baixo", async () => {
  await open();
  try {
    await click(card());
    await click(byLabel("Configurações"));
    assert.equal(onSettings(), true);

    await reload();
    assert.equal(onSettings(), true, "as Configurações continuam abertas");
    assert.equal(count("get_settings"), 1, "as configurações foram relidas");
    assert.equal(count("save_session_route"), 0);

    await press("Escape");
    assert.equal(onSettings(), false);
    assert.equal(heading(), "Iluminação", "a rota de origem");
    await forward();
    assert.equal(onSettings(), true, "o avanço foi preservado");
  } finally {
    await close();
  }
});

test("recarregar a Home mantém a Home e consulta o inventário", async () => {
  await open();
  try {
    await click(card());
    await back();
    assert.equal(onDevice(), false);

    await reload();
    assert.equal(onDevice(), false, "a Home");
    assert.notEqual(card(), null);
    assert.equal(count("refresh_inventory"), 1);
    await forward();
    assert.equal(heading(), "Iluminação", "o avanço sobreviveu à recarga");
  } finally {
    await close();
  }
});

test("um periférico ausente após a recarga cai na Home e volta ao chegar", async () => {
  await open();
  try {
    await click(card());
    devices = [];
    await reload();
    assert.equal(onDevice(), false, "Home de recuperação");
    assert.equal(document.activeElement, document.body, "sem foco forçado");

    // O backend publica a chegada do periférico pelo canal do inventário.
    await act(async () => {
      window.__TAURI_INTERNALS__.runCallback(changes.id, {
        index: 0,
        message: { ...inventory, revision: 2, devices: [vata] },
      });
    });
    await settle();
    assert.equal(heading(), "Iluminação", "a seleção restaurada reaparece");
  } finally {
    await close();
  }
});

test("uma abertura nova ignora a tela guardada", async () => {
  await open();
  try {
    await click(card());
    await act(async () => {
      window.dispatchEvent(new window.Event("pagehide"));
    });
  } finally {
    await close();
  }
  await open();
  try {
    assert.equal(onDevice(), false, "restoreView desligado: a Home");
    assert.equal(count("refresh_inventory"), 0);
  } finally {
    await close();
  }
});
