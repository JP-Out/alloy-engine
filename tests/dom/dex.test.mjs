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
  identity: {
    link: "receiver",
    usbId: "046d:c54d",
    usbRevision: "14.04",
    application: "MPM 37.03.0007",
    bootloader: "BL2 38.03.0007",
    receiver: "07.02.B0011",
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
  adjustable: true,
  changeFailed: false,
};

let server,
  DexPage,
  LocaleContext,
  host,
  root,
  sent,
  current,
  publish,
  watching;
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
      watching = true;
      publish = (next) => act(async () => args.changes.onmessage(next));
      return current;
    }
    if (command === "unwatch_dex") watching = false;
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

async function open(changes = {}, view = {}) {
  await act(async () =>
    root.render(
      createElement(
        LocaleContext.Provider,
        { value: "pt-BR" },
        createElement(DexPage, {
          device: { ...device, ...changes },
          visible: true,
          heading: { current: null },
          settings: false,
          originalName: device.displayName,
          preferencesBusy: false,
          preferencesError: null,
          onPersonalize: async () => true,
          onBattery: async () => true,
          ...view,
        }),
      ),
    ),
  );
  await settle();
}
const status = () => host.querySelector(".device-header-status").textContent;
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
  assert.match(status(), /^Conectado.*82%/);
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

test("REF-092: sem carga para gravar, o motivo aparece e o ajuste segue pendente", async () => {
  const notice = () => host.querySelector('.eq-memory [role="alert"]');
  const next = async (save) => {
    current = { ...structuredClone(current), save };
    current.revision += 1;
    await publish(current);
  };
  Object.assign(current.settings.levels[2], { x: 1650, pending: true });
  current.settings.savable = true;
  await open();
  await next("failed");
  assert.equal(notice(), null, "outra falha mantém o próprio texto");
  assert.equal(saveState(), "Falha na gravação");

  await next("low_battery");
  assert.equal(
    notice().textContent,
    "Bateria baixa para gravar. Nada foi gravado. Carregue o mouse e tente de novo.",
  );
  assert.equal(saveState(), "Não gravado");
  assert.match(level(2).textContent, /Não gravado/);
  assert.equal(host.querySelector('input[type="range"]').disabled, false);
  assert.equal(saveButton().disabled, false);

  await click(saveButton());
  assert.equal(saveState(), "Gravando…");
  assert.equal(notice(), null, "a nova tentativa tira o aviso");
});

test("REF-092: o aviso clareia no lugar, e não anima com a opção desligada", async () => {
  const { prototype } = window.Element;
  const { animate } = prototype;
  const moved = [];
  prototype.animate = function (keyframes) {
    moved.push([this, keyframes[0]]);
    return { addEventListener() {} };
  };
  try {
    for (const motion of ["on", "off"]) {
      document.documentElement.dataset.motion = motion;
      current.save = "idle";
      current.revision += 1;
      if (motion === "on") await open();
      else await publish(structuredClone(current));
      moved.length = 0;
      current.save = "low_battery";
      current.revision += 1;
      await publish(structuredClone(current));
      const alert = host.querySelector('.eq-memory [role="alert"]');
      const faded = moved.filter(([element]) => element === alert);
      assert.equal(faded.length, motion === "on" ? 1 : 0, motion);
      if (motion === "on") assert.equal(faded[0][1].opacity, 0);
      else assert.equal(moved.length, 0);
    }
  } finally {
    prototype.animate = animate;
    delete document.documentElement.dataset.motion;
  }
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

test("o mouse real é só lido: valores à vista, nenhum pedido enviado", async () => {
  Object.assign(current, { source: "system", adjustable: false });
  await open();
  assert.match(status(), /^Conectado.*82%/);
  assert.doesNotMatch(host.textContent, /Demonstração/);
  assert.equal(level(2).textContent, "031.600 DPI");
  await click(level(2));
  const [slider] = host.querySelectorAll('input[type="range"]');
  assert.equal(slider.disabled, true);
  assert.equal(saveButton().disabled, true);
  assert.deepEqual(sent, []);
});

test("com a janela oculta, o mouse deixa de ser acompanhado até ela voltar", async (t) => {
  let hidden = false;
  t.mock.getter(document, "hidden", () => hidden);
  const turn = async (value) => {
    hidden = value;
    await act(async () =>
      document.dispatchEvent(new window.Event("visibilitychange")),
    );
    await settle();
  };
  await open();
  assert.equal(watching, true);
  await turn(true);
  assert.equal(watching, false);
  assert.match(host.textContent, /800 DPI/);
  await turn(false);
  assert.equal(watching, true);
});

test("sem resposta ou desconectado, nenhum valor anterior aparece", async () => {
  Object.assign(current, { link: null, battery: null, settings: null });
  await open();
  assert.equal(status(), "Sem resposta");
  assert.doesNotMatch(host.textContent, /82%|800 DPI|Dispositivo indisponível/);
  assert.equal(level(0).disabled, true);
  await open({ connection: "disconnected" });
  assert.equal(status(), "Desconectado");
  assert.ok(host.querySelector(".device-header-status .lucide-unlink"));
  assert.match(host.textContent, /Dispositivo indisponível\./);
});

const rows = () =>
  Object.fromEntries(
    [...host.querySelectorAll(".astro-details > .astro-row")].map((row) => [
      row.querySelector("dt").textContent,
      row.querySelector("dd").textContent,
    ]),
  );

test("Configurações mostra a identificação e a bateria, sem P/N nem ajuste do mouse", async () => {
  await open({}, { settings: true });
  assert.deepEqual(rows(), {
    Modelo: device.displayName,
    Conexão: "Receptor USB",
    "ID USB": "046d:c54d",
    "Revisão USB": "14.04",
    "Firmware da aplicação": "MPM 37.03.0007",
    Bootloader: "BL2 38.03.0007",
    "Firmware do receptor": "07.02.B0011",
    Carga: "82%",
    Carregamento: "Em descarga",
    Mouse: "Conectado",
  });
  assert.match(host.textContent, /Notificações de bateria/);
  assert.equal(saveButton(), null);
  assert.deepEqual(sent, []);
});

test("Configurações sem resposta do mouse só afirma o que o receptor informa", async () => {
  Object.assign(current, { link: null, battery: null, settings: null });
  Object.assign(current.identity, { application: null, bootloader: null });
  await open({}, { settings: true });
  const shown = rows();
  assert.equal(shown["ID USB"], "046d:c54d");
  assert.equal(shown["Firmware da aplicação"], "Indisponível");
  assert.equal(shown.Bootloader, "Indisponível");
  assert.equal(shown.Carregamento, "Sem leitura");
  assert.equal(shown.Mouse, "Sem resposta");
});

test("Configurações do mouse desconectado não mostra a última leitura", async () => {
  await open({ connection: "disconnected" }, { settings: true });
  const shown = rows();
  assert.equal(shown.Conexão, "Indisponível");
  assert.equal(shown["ID USB"], "Indisponível");
  assert.equal(shown.Mouse, "Desconectado");
});
