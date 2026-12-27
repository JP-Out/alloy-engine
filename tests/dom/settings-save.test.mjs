// REF-058: os ajustes do headset são gravados sozinhos pelo backend. As telas
// mostram o estado, pedem o botão só nos dois casos da prancha e não perdem o
// que o usuário faz nos volumes do sistema enquanto a gravação corre.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import {
  act,
  clearMocks,
  createAppServer,
  createElement,
  createRoot,
  document,
  mockIPC,
  settle,
  vata,
  window,
} from "./support.mjs";

const device = {
  ...vata,
  id: "astro-1",
  model: "astro_a50_gen4_pc_xbox",
  headset: "connected",
  transport: "wireless",
};
const access = { availability: "available", canWrite: true };
const sidetone = { setting: "sidetone", active: 35, saved: 0 };
const alerts = { setting: "alerts", active: 60, saved: 40 };
const locks = new Set(["saving", "unconfirmed"]);

let server;
let AstroPage;
let LocaleContext;
let CONTRACT_VERSION;

before(async () => {
  document.documentElement.lang = "pt-BR";
  window.HTMLDialogElement.prototype.showModal ??= function () {
    this.open = true;
  };
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
  ({ CONTRACT_VERSION } = await server.ssrLoadModule("/src/lib/contracts.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

function snapshot(state, { settings = [sidetone], slots = [], ...rest } = {}) {
  const value = (setting, saved) => {
    const item = settings.find((other) => other.setting === setting);
    if (!item || state === "reverted") return { active: saved, saved };
    return state === "saved"
      ? { active: item.active, saved: item.active }
      : { active: item.active, saved: item.saved };
  };
  const native = { ...access, canWrite: !locks.has(state) };
  return {
    contractVersion: CONTRACT_VERSION,
    source: "system",
    id: device.id,
    generation: 1,
    hidGeneration: 1,
    revision: 1,
    confirmedOperationId: null,
    headset: "on",
    usbPort: null,
    usbId: null,
    battery: null,
    baseFirmware: null,
    headsetFirmware: null,
    hidAccess: access,
    sidetone: value("sidetone", 0),
    noiseGate: { active: "home", saved: "home" },
    alerts: value("alerts", 40),
    routes: [
      {
        role: "game_playback",
        instance: 1,
        revision: 1,
        channels: [0.7, 0.7],
        referencePercent: 70,
        muted: false,
        access,
        muteAccess: access,
      },
    ],
    balance: null,
    balanceResetExternal: false,
    audioAvailability: "available",
    meterAvailable: false,
    defaultPlayback: null,
    sidetoneAccess: native,
    noiseGateAccess: native,
    alertsAccess: native,
    firmwareUnvalidated: false,
    settingsSave: state && { state, settings, slots },
    physicalSafety: { state: "not_required" },
    ...rest,
  };
}

async function open(
  first,
  run,
  { settings = false, locale = "pt-BR", fields = {} } = {},
) {
  const calls = [];
  const opened = [];
  let changes;
  mockIPC((command, args) => {
    if (command === "watch_astro") {
      changes = args.changes;
      return first;
    }
    calls.push([command, args]);
    // Sem resposta, para o rascunho continuar à vista durante o gesto.
    return command === "apply_astro" ? new Promise(() => {}) : null;
  });
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(
        LocaleContext.Provider,
        { value: locale },
        createElement(AstroPage, {
          settings,
          visible: true,
          device: { ...device, ...fields },
          originalName: "ASTRO",
          heading: { current: null },
          preferencesBusy: false,
          preferencesError: null,
          onPersonalize: async () => true,
          onBattery: async () => true,
          onOpenEqualizer: () => opened.push("equalizer"),
        }),
      ),
    ),
  );
  await settle();
  let revision = 1;
  const view = {
    container,
    opened,
    calls: (command) =>
      calls.filter(([name]) => name === command).map(([, args]) => args),
    label: () => container.querySelector(".astro-save-state").textContent,
    text: () => container.querySelector(".astro-save-detail p").textContent,
    button: () => container.querySelector(".astro-save-detail button"),
    slider: (name) => {
      const label = [...container.querySelectorAll("label")].find(
        (item) => item.textContent === name,
      );
      return document.getElementById(label.htmlFor);
    },
    receive: async (next) => {
      revision += 1;
      await act(async () => changes.onmessage({ ...next, revision }));
      await settle();
    },
  };
  try {
    return await run(view);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

const click = (element) =>
  act(async () => {
    element.click();
  });
const press = (element, type) =>
  act(async () => {
    element.dispatchEvent(
      new window.PointerEvent(type, { bubbles: true, button: 0 }),
    );
  });

test("each state has the label, the text and the button of the board", async () => {
  for (const [state, extra, label, text, button] of [
    [null, {}, "", "", null],
    ["waiting", {}, "Não gravado", "", null],
    ["saving", {}, "Gravando…", "", null],
    ["saved", {}, "Gravado", "", null],
    [
      "slots_pending",
      { slots: [1] },
      "Não gravado",
      "Grave ou restaure o slot 01 para gravar este ajuste.",
      "Abrir Equalizador",
    ],
    [
      "slots_pending",
      { slots: [1, 3] },
      "Não gravado",
      "Grave ou restaure os slots alterados para gravar este ajuste.",
      "Abrir Equalizador",
    ],
    [
      "preview_pending",
      { slots: [2] },
      "Não gravado",
      "A prévia de um preset foi interrompida. Restaure o slot 02 para gravar este ajuste.",
      "Abrir Equalizador",
    ],
    [
      "failed",
      {},
      "Não gravado",
      "O ajuste não foi gravado. Ele vale agora, mas pode se perder se a base for desconectada.",
      "Tentar novamente",
    ],
    [
      "unconfirmed",
      {},
      "Gravação não confirmada",
      "Reconecte a base para conferir o que ficou gravado.",
      null,
    ],
    ["reverted", {}, "", "Retorno de voz não foi gravado e voltou a 0%.", null],
    [
      "reverted",
      { settings: [{ setting: "noise_gate", active: 1, saved: 2 }] },
      "",
      "Noise Gate não foi gravado e voltou a Casa.",
      null,
    ],
    ["found", {}, "Não gravado", "", "Gravar no headset"],
    [
      "firmware_unvalidated",
      {},
      "Não gravado",
      "Gravação não validada para este firmware. O ajuste vale agora, mas pode se perder se a base for desconectada.",
      null,
    ],
    [
      "disabled",
      {},
      "Não gravado",
      "Gravação desabilitada nesta execução. O ajuste vale agora, mas pode se perder se a base for desconectada.",
      null,
    ],
  ])
    await open(snapshot(state, extra), (view) => {
      assert.equal(view.label(), label, state);
      assert.equal(view.text(), text, state);
      assert.equal(view.button()?.textContent ?? null, button, state);
      // Travado durante a gravação, sem o texto de operação indisponível.
      const locked = locks.has(state);
      assert.equal(view.slider("Retorno de voz").disabled, locked);
      assert.equal(view.slider("Volume Game").disabled, false);
      assert.doesNotMatch(view.container.textContent, /em validação/);
      // Mostrar não grava nada.
      assert.deepEqual(view.calls("save_astro_settings"), []);
    });
});

test("the button saves exactly the list, after showing what is out of the screen", async () => {
  await open(snapshot("found"), async (view) => {
    await click(view.button());
    assert.equal(document.querySelector("dialog"), null);
    assert.deepEqual(view.calls("save_astro_settings"), [
      { id: "astro-1", generation: 1, hidGeneration: 1, accepted: [sidetone] },
    ]);
  });
  const both = { settings: [sidetone, alerts] };
  await open(snapshot("found", both), async (view) => {
    await click(view.button());
    const dialog = document.querySelector("dialog");
    assert.match(
      dialog.textContent,
      /O headset grava tudo de uma vez\. Estas alterações estão pendentes:/,
    );
    assert.doesNotMatch(dialog.textContent, /slot/i);
    assert.match(dialog.textContent, /Volume dos alertas.*agora 60%/);
    assert.deepEqual(view.calls("save_astro_settings"), []);
    // A pendência resolvida por outro caminho encerra a pergunta.
    await view.receive(snapshot("slots_pending", { ...both, slots: [1] }));
    assert.equal(document.querySelector("dialog"), null);
    await view.receive(snapshot("found", both));
    assert.equal(document.querySelector("dialog"), null);
    await click(view.button());
    await click(
      [...document.querySelectorAll("dialog button")].find(
        (item) => item.textContent === "Gravar tudo",
      ),
    );
    assert.deepEqual(
      view.calls("save_astro_settings").map(({ accepted }) => accepted),
      [[sidetone, alerts]],
    );
  });
});

test("each screen shows the save of its own settings and links to the Equalizer", async () => {
  const pending = snapshot("slots_pending", { settings: [alerts], slots: [1] });
  await open(pending, (view) => assert.equal(view.label(), ""));
  await open(
    pending,
    async (view) => {
      assert.equal(view.label(), "Não gravado");
      await click(view.button());
      assert.deepEqual(view.opened, ["equalizer"]);
    },
    { settings: true },
  );
  // Travar os ajustes precisa de explicação também na outra tela.
  await open(
    snapshot("saving"),
    (view) => {
      assert.equal(view.label(), "Gravando…");
      assert.equal(view.slider("Volume dos alertas").disabled, true);
    },
    { settings: true },
  );
});

test("an unconfirmed save keeps the value on screen without a reading", () =>
  open(
    snapshot("unconfirmed", {
      settings: [{ ...sidetone, active: 0, saved: 35 }],
      sidetone: null,
      sidetoneAccess: {
        availability: "communication_failure",
        canWrite: false,
      },
    }),
    (view) =>
      assert.equal(
        view.slider("Retorno de voz").getAttribute("aria-valuetext"),
        "0%",
      ),
  ));

test("a save never ends a gesture in a system volume, only in a headset setting", async () => {
  const drag = async (view, name, value) => {
    const slider = view.slider(name);
    await press(slider, "pointerdown");
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value",
      ).set.call(slider, String(value));
      slider.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    return () => slider.getAttribute("aria-valuetext");
  };
  await open(snapshot("waiting"), async (view) => {
    const shown = await drag(view, "Volume Game", 50);
    assert.equal(shown(), "50%");
    for (const state of ["saving", "saved", null]) {
      await view.receive(snapshot(state));
      assert.equal(shown(), "50%", state);
    }
    // Uma leitura diferente continua encerrando o gesto.
    await view.receive(snapshot(null, { headset: "docked" }));
    assert.equal(shown(), "70%");
  });
  await open(snapshot("waiting"), async (view) => {
    const shown = await drag(view, "Retorno de voz", 80);
    assert.equal(shown(), "80%");
    await view.receive(snapshot("saving"));
    assert.equal(shown(), "35%");
    await view.receive(snapshot("saved"));
    assert.equal(shown(), "35%");
  });
});

test("a gesture in a headset setting holds the wait until it ends", (context) => {
  const timers = new Map();
  context.mock.method(window, "setInterval", (task, delay) => {
    timers.set(timers.size + 1, { task, delay });
    return timers.size;
  });
  context.mock.method(window, "clearInterval", (id) => timers.delete(id));
  return open(snapshot("waiting"), async (view) => {
    const postponed = () => view.calls("postpone_astro_save").length;
    const slider = view.slider("Retorno de voz");
    await press(slider, "pointerdown");
    assert.equal(postponed(), 1);
    const [{ task, delay }] = timers.values();
    assert.ok(delay < 5_000, "antes do fim da espera");
    task();
    assert.equal(postponed(), 2);
    await press(slider, "pointerup");
    assert.equal(timers.size, 0);
    // Os volumes do sistema não têm relação com a gravação.
    await press(view.slider("Volume Game"), "pointerdown");
    assert.equal(postponed(), 2);
  });
});

test("REF-064: enquanto a base inicia, só os ajustes do headset esperam", () => {
  const waiting = { availability: "temporarily_unavailable", canWrite: false };
  const connecting = snapshot(null, {
    headset: "unknown",
    connecting: true,
    sidetone: null,
    noiseGate: null,
    alerts: null,
    sidetoneAccess: waiting,
    noiseGateAccess: waiting,
    alertsAccess: waiting,
  });
  const header = (view) =>
    view.container.querySelector(".device-header-status");
  return open(connecting, async (view) => {
    assert.equal(view.label(), "Conectando…");
    assert.equal(header(view).textContent, "Conectando…");
    assert.ok(header(view).querySelector(".eq-saving"));
    const sidetone = view.slider("Retorno de voz");
    assert.equal(sidetone.disabled, true);
    assert.equal(sidetone.getAttribute("aria-valuetext"), "—");
    assert.equal(view.slider("Volume Game").disabled, false);
    // Só as rotas de áudio que faltam nesta leitura estão indisponíveis.
    const unavailable = () =>
      view.container.textContent.match(/Indisponível nesta sessão/g).length;
    assert.equal(unavailable(), 3);
    assert.doesNotMatch(view.container.textContent, /Sem resposta/);
    // O headset desligado encerra a espera.
    await view.receive({ ...connecting, connecting: false, headset: "off" });
    assert.equal(view.label(), "");
    assert.equal(header(view).textContent, "Desligado");
    assert.equal(unavailable(), 5);
  }).then(() =>
    open(
      connecting,
      (view) => {
        assert.equal(view.label(), "Conectando…");
        const rows = Object.fromEntries(
          [...view.container.querySelectorAll(".astro-row")]
            .filter((row) => row.querySelector("dt"))
            .map((row) => [
              row.querySelector("dt").textContent,
              row.querySelector("dd").textContent,
            ]),
        );
        assert.equal(rows["Firmware do headset"], "—");
        assert.equal(rows["Firmware da base"], "—");
        assert.equal(rows["Conexão"], "Sem fio");
        assert.equal(rows.Carga, "Sem leitura");
        assert.equal(rows.Base, "Conectada");
        assert.equal(rows.Headset, "Conectando…");
        assert.equal(view.slider("Volume dos alertas").disabled, true);
      },
      { settings: true },
    ),
  );
});

test("the texts exist in English", () =>
  open(
    snapshot("slots_pending", { slots: [1] }),
    (view) => {
      assert.equal(view.label(), "Not saved");
      assert.equal(
        view.text(),
        "Save or restore slot 01 to save this setting.",
      );
      assert.equal(view.button().textContent, "Open Equalizer");
    },
    { locale: "en" },
  ));

test("REF-068: com a base bloqueada, a tela diz como liberar", async () => {
  const closed = { availability: "communication_failure", canWrite: false };
  const blocked = snapshot(null, {
    headset: "unknown",
    sidetone: null,
    noiseGate: null,
    alerts: null,
    sidetoneAccess: closed,
    noiseGateAccess: closed,
    alertsAccess: closed,
  });
  const count = (view, text) =>
    view.container.textContent.split(text).length - 1;
  const notice =
    "Base bloqueada por segurança. Reconecte o cabo USB da base para liberar.";
  const alert = (view) => view.container.querySelector(".astro-blocked");
  const fields = { usbBlocked: true };
  await open(
    blocked,
    async (view) => {
      assert.equal(alert(view).textContent, notice);
      assert.equal(alert(view).getAttribute("role"), "alert");
      assert.equal(count(view, "Operação bloqueada por segurança."), 2);
      assert.equal(count(view, "Falha ao ler o dispositivo."), 0);
      // O áudio do sistema não depende da base, nem herda o motivo dela.
      assert.equal(view.slider("Volume Game").disabled, false);
      assert.equal(count(view, "Indisponível nesta sessão."), 3);
    },
    { fields },
  );
  await open(
    blocked,
    async (view) => {
      assert.equal(alert(view).textContent, notice);
      assert.equal(count(view, "Operação bloqueada por segurança."), 1);
    },
    { fields, settings: true },
  );
  await open(
    blocked,
    async (view) =>
      assert.equal(
        alert(view).textContent,
        "Base blocked for safety. Reconnect its USB cable to unblock it.",
      ),
    { fields, locale: "en" },
  );
  // Sem o bloqueio, ou já sem a base, o aviso não aparece.
  for (const fields of [{}, { usbBlocked: true, connection: "disconnected" }])
    await open(blocked, async (view) => assert.equal(alert(view), null), {
      fields,
    });
});
