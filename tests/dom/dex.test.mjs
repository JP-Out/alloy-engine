// REF-050: Controles do mouse DEX, com o IPC simulado.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, test } from "node:test";
import {
  act,
  clearMocks,
  createAppServer,
  createElement,
  createRoot,
  document,
  mockIPC,
  settle,
  window,
} from "./support.mjs";

const device = {
  id: "dex-1",
  model: "logitech_superlight2_dex",
  displayName: "Logitech G PRO X SUPERLIGHT 2 DEX",
  connection: "connected",
  headset: "connected",
  transport: "wireless",
  generation: 1,
  capabilities: [],
};
const reading = {
  source: "simulation",
  id: device.id,
  generation: 1,
  revision: 1,
  link: "receiver",
  battery: {
    percent: 82,
    power: "discharging",
    freshness: "current",
    observedAtMs: 0,
  },
  dpi: [
    { from: 100, to: 200, step: 1 },
    { from: 200, to: 5000, step: 100 },
  ],
  lods: [1, 2],
  settings: {
    levels: [800, 1200, 1600, 2400, 3200].map((dpi) => ({
      x: dpi,
      y: dpi,
      lod: 2,
      pending: false,
    })),
    selected: 0,
    rate: 8000,
    ratePending: false,
    rates: [125, 250, 500, 1000, 2000, 4000, 8000],
    savable: false,
  },
  save: "idle",
  changeFailed: false,
};

let server, DexPage, LocaleContext, host, root, sent, current, publish;
before(async () => {
  server = await createAppServer();
  ({ DexPage } = await server.ssrLoadModule("/src/features/dex/page.tsx"));
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
});
after(async () => {
  await server?.close();
  window.close();
});
beforeEach(() => {
  sent = [];
  current = structuredClone(reading);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  // Responde como o app: cada pedido devolve a leitura seguinte.
  mockIPC((command, args) => {
    if (command === "watch_dex") {
      publish = (next) => act(async () => args.changes.onmessage(next));
      return current;
    }
    if (command !== "apply_dex" && command !== "save_dex") return null;
    sent.push({ command, revision: args.revision, intent: args.intent });
    current = structuredClone(current);
    current.revision += 1;
    if (command === "save_dex") current.save = "saving";
    if (args.intent?.kind === "select_level")
      current.settings.selected = args.intent.level;
    if (args.intent?.kind === "dpi") {
      const { level, x, y } = args.intent;
      Object.assign(current.settings.levels[level], { x, y, pending: true });
      current.settings.savable = true;
    }
    return current;
  });
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  clearMocks();
});

async function open(changes = {}) {
  await act(async () =>
    root.render(
      createElement(
        LocaleContext.Provider,
        { value: "pt-BR" },
        createElement(DexPage, {
          device: { ...device, ...changes },
          visible: true,
          heading: { current: null },
        }),
      ),
    ),
  );
  await settle();
}
const level = (index) => host.querySelectorAll(".eq-slot-open")[index];
const saveButton = () => host.querySelector(".eq-save");
const saveState = () => host.querySelector(".dex-save-state").textContent;
const click = async (element) => {
  await act(async () => element.click());
  await settle();
};
const setValue = (input, value) => {
  Object.getOwnPropertyDescriptor(
    window.HTMLInputElement.prototype,
    "value",
  ).set.call(input, String(value));
  input.dispatchEvent(new window.Event("input", { bubbles: true }));
};
const pointer = (type) => {
  const event = new window.Event(type, { bubbles: true });
  Object.defineProperty(event, "pointerId", { value: 1 });
  return event;
};

test("abrir a tela só lê: mostra o mouse, a bateria e os cinco níveis", async () => {
  await open();
  const text = host.textContent;
  assert.match(text, /Mouse conectado.*82%/);
  assert.match(level(0).textContent, /01800 DPIAo ligar/);
  assert.equal(level(0).getAttribute("aria-pressed"), "true");
  assert.equal(level(4).textContent, "053.200 DPI");
  assert.equal(saveButton().disabled, true);
  assert.equal(saveState(), "");
  assert.match(text, /Demonstração/);
  assert.deepEqual(sent, []);
});

test("escolher um nível envia só a escolha; o nível em uso não é reenviado", async () => {
  await open();
  await click(level(0));
  assert.deepEqual(sent, []);
  await click(level(2));
  assert.deepEqual(sent, [
    {
      command: "apply_dex",
      revision: 1,
      intent: { kind: "select_level", level: 2 },
    },
  ]);
  assert.equal(level(2).getAttribute("aria-pressed"), "true");
  assert.equal(host.querySelector("output").textContent, "1.600 DPI");
});

test("arrastar o DPI envia um valor ao soltar e nunca grava", async () => {
  await open();
  const slider = host.querySelector('input[type="range"]');
  await act(async () => {
    slider.dispatchEvent(pointer("pointerdown"));
    for (const index of [103, 104, 105]) setValue(slider, index);
  });
  assert.equal(host.querySelector("output").textContent, "700 DPI");
  assert.deepEqual(sent, []);
  await act(async () => slider.dispatchEvent(pointer("pointerup")));
  await settle();
  assert.deepEqual(
    sent.map(({ intent }) => intent),
    [{ kind: "dpi", level: 0, x: 700, y: 700 }],
  );
  assert.match(level(0).textContent, /700 DPIAo ligarNão gravado/);
  assert.equal(saveState(), "Não gravado");
  assert.equal(saveButton().disabled, false);
});

test("Esc descarta o arraste em curso", async () => {
  await open();
  const slider = host.querySelector('input[type="range"]');
  await act(async () => {
    slider.dispatchEvent(pointer("pointerdown"));
    setValue(slider, 105);
    slider.dispatchEvent(
      new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
    );
  });
  await act(async () => slider.dispatchEvent(pointer("pointerup")));
  await settle();
  assert.deepEqual(sent, []);
  assert.equal(host.querySelector("output").textContent, "800 DPI");
});

test("o ajuste avançado bloqueia o DPI geral e muda um eixo por vez", async () => {
  await open();
  await click(host.querySelector(".dex-advanced-toggle"));
  const [both, x, y] = host.querySelectorAll('input[type="range"]');
  assert.deepEqual(
    [both.disabled, x.disabled, y.disabled],
    [true, false, false],
  );
  await act(async () => {
    y.dispatchEvent(pointer("pointerdown"));
    setValue(y, 107);
    y.dispatchEvent(pointer("pointerup"));
  });
  await settle();
  assert.deepEqual(sent.at(-1).intent, {
    kind: "dpi",
    level: 0,
    x: 800,
    y: 900,
  });
  assert.equal(host.querySelector("output").textContent, "800 / 900 DPI");
  assert.match(level(0).textContent, /800 \/ 900 DPI/);
});

test("gravar só pelo botão, com Gravando, Gravado e a falha à vista", async () => {
  current.settings.ratePending = true;
  current.settings.savable = true;
  await open();
  assert.equal(host.querySelectorAll(".eq-slot [data-unsaved]").length, 0);
  assert.equal(saveState(), "Não gravado");
  await click(saveButton());
  assert.deepEqual(
    sent.map(({ command }) => command),
    ["save_dex"],
  );
  assert.equal(saveState(), "Gravando…");
  assert.equal(saveButton().disabled, true);
  await click(level(3));
  assert.equal(sent.length, 1, "durante a gravação nenhum nível é escolhido");

  const saved = structuredClone(current);
  saved.revision += 1;
  saved.save = "idle";
  Object.assign(saved.settings, { ratePending: false, savable: false });
  await publish(saved);
  assert.equal(saveState(), "Gravado");
  assert.equal(saveButton().disabled, true);

  const failed = structuredClone(saved);
  failed.revision += 1;
  failed.save = "failed";
  Object.assign(failed.settings, { ratePending: true, savable: true });
  await publish(failed);
  assert.equal(saveState(), "Falha na gravação");
  assert.equal(saveButton().disabled, false);
});

test("um nível sem gravação comprovada fica não gravado, com o botão bloqueado", async () => {
  current.settings.levels[3].pending = true;
  await open();
  assert.equal(saveState(), "Não gravado");
  assert.equal(saveButton().disabled, true);
  assert.equal(saveButton().dataset.tooltip, "Operação em validação.");
});

test("uma gravação sem confirmação bloqueia os ajustes", async () => {
  current.save = "unconfirmed";
  await open();
  assert.equal(saveState(), "Gravação não confirmada");
  assert.equal(host.querySelector('input[type="range"]').disabled, true);
  await click(level(1));
  assert.deepEqual(sent, []);
});

test("sem resposta ou desconectado, nenhum valor anterior aparece", async () => {
  Object.assign(current, { link: null, battery: null, settings: null });
  await open();
  assert.match(host.textContent, /Sem resposta/);
  assert.doesNotMatch(host.textContent, /82%|800 DPI/);
  assert.equal(level(0).disabled, true);
  await open({ connection: "disconnected" });
  assert.match(host.textContent, /Mouse desconectado/);
});
