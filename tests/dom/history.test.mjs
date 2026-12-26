// REF-010: botões Voltar e Avançar do mouse no App real (DOM do happy-dom, IPC
// do Tauri simulado). No Linux, o wry converte os botões 8 e 9 do GTK em
// `mousedown` e `mouseup` sintéticos com `button` 3 e 4 no elemento sob o
// cursor; o teste entrega os mesmos eventos.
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
  vata,
  vataState,
  window,
} from "./support.mjs";

const calls = [];
let changes = null;
let published = 0;
const responses = {
  get_settings: () => settings,
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: (args) => {
    changes = args.changes;
    published = 0;
    return inventory;
  },
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
  watch_vata: () => vataState,
};

let server;
let App;
let root;
let container;

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function mount() {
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

async function unmount() {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
}

const buttonOf = { back: 3, forward: 4 };

/**
 * Um acionamento, como o wry o despacha: `mousedown` e `mouseup` canceláveis
 * no elemento sob o cursor. Devolve se a página recebeu algum deles e se o
 * `mouseup` foi cancelado (sem isso, o wry chamaria `history.back()`).
 */
async function mouse(step, target = document.querySelector("main")) {
  let reached = 0;
  const count = () => (reached += 1);
  target.addEventListener("mousedown", count);
  target.addEventListener("mouseup", count);
  const events = ["mousedown", "mouseup"].map(
    (type) =>
      new window.MouseEvent(type, {
        button: buttonOf[step],
        bubbles: true,
        cancelable: true,
      }),
  );
  await act(async () => {
    for (const event of events) target.dispatchEvent(event);
  });
  await settle();
  target.removeEventListener("mousedown", count);
  target.removeEventListener("mouseup", count);
  return { reached, prevented: events[1].defaultPrevented };
}

async function click(element) {
  await act(async () => {
    element.click();
  });
  await settle();
}

async function press(key, target = document.activeElement ?? document.body) {
  await act(async () => {
    target.dispatchEvent(
      new window.KeyboardEvent("keydown", {
        key,
        bubbles: true,
        cancelable: true,
      }),
    );
  });
  await settle();
}

const heading = () => document.querySelector("h1")?.textContent ?? null;
const card = () => document.querySelector(`[data-device-id="${vata.id}"]`);
const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const shows = (selector) => document.querySelector(selector) !== null;
const onDevice = () => shows(".device-layout");
const onSettings = () => shows(".settings-page");
const routeSaves = () =>
  calls.filter(({ command }) => command === "save_session_route").length;
const writes = () =>
  calls.filter(({ command }) => /^(apply|refresh|retry)_/.test(command));

async function openDevice() {
  await click(card());
  assert.equal(heading(), "Iluminação");
}

test("Voltar retorna à Home e Avançar restaura o periférico", async () => {
  await mount();
  try {
    await openDevice();
    const back = await mouse("back");
    assert.deepEqual(back, { reached: 0, prevented: true });
    assert.equal(onDevice(), false, "a Home voltou");
    assert.equal(document.activeElement === card(), true, "foco no cartão");
    assert.equal(
      document.documentElement.hasAttribute("data-focus-ring"),
      false,
    );

    await mouse("forward");
    assert.equal(heading(), "Iluminação", "o periférico voltou");

    // Sem avanço, o botão não navega.
    const saves = routeSaves();
    await mouse("forward");
    assert.equal(heading(), "Iluminação");
    assert.equal(routeSaves(), saves, "nenhuma navegação extra");
    assert.deepEqual(writes(), [], "navegar não grava nem relê o hardware");
  } finally {
    await unmount();
  }
});

test("só a soltura navega: o pressionamento sozinho não muda a tela", async () => {
  await mount();
  try {
    await openDevice();
    const down = new window.MouseEvent("mousedown", {
      button: 3,
      bubbles: true,
      cancelable: true,
    });
    await act(async () => {
      document.querySelector("main").dispatchEvent(down);
    });
    await settle();
    assert.equal(down.defaultPrevented, true);
    assert.equal(heading(), "Iluminação");
  } finally {
    await unmount();
  }
});

test("na Home inicial, sem histórico, os botões não navegam", async () => {
  await mount();
  try {
    const back = await mouse("back");
    await mouse("forward");
    assert.equal(back.prevented, true, "o documento também não navega");
    assert.equal(onDevice(), false);
    assert.equal(onSettings(), false);
    assert.equal(routeSaves(), 0);

    // Os demais botões seguem para a página.
    const other = new window.MouseEvent("mouseup", {
      button: 1,
      bubbles: true,
      cancelable: true,
    });
    await act(async () => {
      document.querySelector("main").dispatchEvent(other);
    });
    assert.equal(other.defaultPrevented, false);
  } finally {
    await unmount();
  }
});

test("as telas internas, a seta e o Esc compartilham o histórico", async () => {
  await mount();
  try {
    await openDevice();
    await click(byLabel("Configurações do dispositivo"));
    const inner = heading();
    assert.notEqual(inner, "Iluminação");

    await mouse("back");
    assert.equal(heading(), "Iluminação", "uma tela por acionamento");
    await mouse("back");
    assert.equal(onDevice(), false);
    await mouse("forward");
    assert.equal(heading(), "Iluminação");

    // A seta volta à Home e mantém o avanço, como o botão Voltar.
    await click(byLabel("Voltar à Home"));
    assert.equal(onDevice(), false);
    await mouse("forward");
    assert.equal(heading(), "Iluminação");
    await mouse("forward");
    assert.equal(heading(), inner);

    // Esc também: a tela anterior era a Iluminação, não a Home, e o retorno
    // entra como um acesso novo; o Voltar seguinte reabre a tela de origem.
    await press("Escape");
    assert.equal(onDevice(), false);
    await mouse("back");
    assert.equal(heading(), inner);
  } finally {
    await unmount();
  }
});

test("um destino novo depois de voltar descarta o avanço", async () => {
  await mount();
  try {
    await openDevice();
    await click(byLabel("Configurações do dispositivo"));
    await mouse("back");
    await mouse("back");
    assert.equal(onDevice(), false);
    await openDevice();
    await mouse("forward");
    assert.equal(heading(), "Iluminação", "o avanço antigo foi descartado");
  } finally {
    await unmount();
  }
});

test("as Configurações globais entram no histórico", async () => {
  await mount();
  try {
    await openDevice();
    await click(byLabel("Configurações"));
    assert.equal(onSettings(), true);
    await mouse("back");
    assert.equal(onSettings(), false);
    assert.equal(heading(), "Iluminação");
    await mouse("forward");
    assert.equal(onSettings(), true, "Avançar reabre as Configurações");

    // Fechar pelo Esc também preserva o avanço.
    await press("Escape");
    assert.equal(onSettings(), false);
    await mouse("forward");
    assert.equal(onSettings(), true);
    await mouse("back");
    await mouse("back");
    assert.equal(onDevice(), false, "a Home de origem");
  } finally {
    await unmount();
  }
});

/** Nova revisão do inventário, como o canal do backend a publica. */
async function publish(devices, revision) {
  await act(async () => {
    window.__TAURI_INTERNALS__.runCallback(changes.id, {
      index: published,
      message: { ...inventory, revision, devices },
    });
    published += 1;
  });
  await settle();
}

test("um periférico que sai e volta não reabre sozinho depois de Voltar", async () => {
  await mount();
  try {
    await openDevice();
    await click(byLabel("Configurações"));
    await publish([], 2);
    await mouse("back");
    assert.equal(onSettings(), false);
    assert.equal(onDevice(), false, "a Home");
    await publish([vata], 3);
    assert.equal(onDevice(), false, "a Home continua até o usuário agir");
    await mouse("forward");
    assert.equal(heading(), "Iluminação", "Avançar reabre o periférico");
  } finally {
    await unmount();
  }
});

test("com uma lista aberta, os botões não navegam", async () => {
  await mount();
  try {
    await openDevice();
    await click(document.querySelector(".vata-picker"));
    assert.equal(shows("[role=listbox]"), true, "lista aberta");
    const back = await mouse("back", document.querySelector("[role=listbox]"));
    assert.equal(back.prevented, true);
    assert.equal(shows("[role=listbox]"), true, "a lista continua aberta");
    assert.equal(heading(), "Iluminação");
  } finally {
    await unmount();
  }
});
