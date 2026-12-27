// REF-018 e REF-071: o Balanço Chat/Game na tela Controles. Bloqueado com motivo quando o
// backend não publica posição; com posição, cada gesto vira uma intenção para as
// duas saídas exibidas, e "Centralizar" pede o centro.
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
const route = (role, instance, referencePercent) => ({
  role,
  instance,
  revision: 1,
  channels: [referencePercent / 100, referencePercent / 100],
  referencePercent,
  muted: false,
  access,
  muteAccess: access,
});
const both = [route("game_playback", 4, 80), route("chat_playback", 7, 60)];

let server;
let AstroPage;
let CONTRACT_VERSION;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ CONTRACT_VERSION } = await server.ssrLoadModule("/src/lib/contracts.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function controls(
  balance,
  { routes = both, reset = false, headset = null } = {},
  run,
) {
  const intents = [];
  const setting = { active: 0, saved: 0 };
  const first = {
    contractVersion: CONTRACT_VERSION,
    source: "system",
    id: device.id,
    generation: device.generation,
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
    sidetone: setting,
    noiseGate: { active: "home", saved: "home" },
    alerts: setting,
    routes,
    balance,
    headsetBalance: headset,
    balanceResetExternal: reset,
    audioAvailability: "available",
    meterAvailable: false,
    defaultPlayback: null,
    sidetoneAccess: access,
    noiseGateAccess: access,
    alertsAccess: access,
    firmwareUnvalidated: false,
    settingsSave: null,
    physicalSafety: { state: "not_required" },
  };
  let changes;
  const publish = (change) =>
    act(async () =>
      changes.onmessage({ ...first, ...change, revision: first.revision + 1 }),
    );
  mockIPC((command, args) => {
    if (command === "watch_astro") {
      changes = args.changes;
      return first;
    }
    if (command !== "apply_astro") return null;
    intents.push(args.request.intent);
    return new Promise(() => {});
  });
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(AstroPage, {
        settings: false,
        visible: true,
        device,
        originalName: "ASTRO",
        heading: { current: null },
        preferencesBusy: false,
        preferencesError: null,
        onRename: async () => true,
        onBattery: async () => true,
        onOpenEqualizer: () => {},
      }),
    ),
  );
  await settle();
  const label = [...container.querySelectorAll("label")].find(
    (item) => item.textContent === "Balanço Chat/Game",
  );
  const slider = document.getElementById(label.htmlFor);
  const block = slider.closest(".astro-slider");
  try {
    await run({
      intents,
      slider,
      held: "held" in block.querySelector(".astro-slider-track").dataset,
      publish,
      value: block.querySelector("output").textContent,
      reason: block.querySelector(".astro-capability")?.textContent ?? null,
      ends: [...block.querySelectorAll(".astro-scale span")].map(
        (item) => item.textContent,
      ),
      fill: block.querySelector(".astro-slider-track").style,
      center: [...container.querySelectorAll("button")].find(
        (item) => item.textContent === "Centralizar",
      ),
      text: container.textContent,
    });
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

test("without a published position the balance is closed and says why", async () => {
  await controls(null, {}, ({ slider, value, reason, center, intents }) => {
    assert.equal(slider.disabled, true);
    assert.equal(value, "—");
    assert.equal(reason, "Operação em validação.");
    assert.equal(center, undefined);
    assert.deepEqual(intents, []);
  });
  // Falta uma das saídas: não é validação pendente.
  await controls(null, { routes: [both[0]] }, ({ slider, reason }) => {
    assert.equal(slider.disabled, true);
    assert.equal(reason, "Indisponível nesta sessão.");
  });
});

// Chat à esquerda, Game à direita. No backend, 100 é só Chat e −100, só Game.
for (const [side, handle, position] of [
  ["left", "-100", 100],
  ["right", "100", -100],
])
  test(`with a position, the ${side} end asks for it on the two routes shown`, async () => {
    await controls(
      0,
      {},
      async ({ slider, value, reason, center, ends, intents, text }) => {
        assert.equal(slider.disabled, false);
        assert.equal(slider.value, "0");
        assert.equal(value, "50 / 50");
        assert.deepEqual(ends, ["Chat", "Equilíbrio", "Game"]);
        assert.equal(reason, null);
        assert.ok(!text.includes("Experimental"));
        assert.equal(center, undefined);
        await act(async () => {
          Object.getOwnPropertyDescriptor(
            window.HTMLInputElement.prototype,
            "value",
          ).set.call(slider, handle);
          slider.dispatchEvent(new window.Event("input", { bubbles: true }));
        });
        await settle();
        assert.deepEqual(intents, [
          { kind: "balance", gameInstance: 4, chatInstance: 7, position },
        ]);
      },
    );
  });

test("the handle, the fill and the spoken value lean to the louder side", async () => {
  // 25 no backend abaixa o Game: a alça vai para o Chat, à esquerda.
  await controls(25, {}, ({ slider, value, fill }) => {
    assert.equal(slider.value, "-25");
    assert.equal(value, "62,5 / 37,5");
    assert.equal(slider.getAttribute("aria-valuetext"), value);
    assert.equal(fill.getPropertyValue("--position"), "37.5%");
  });
});

test("away from the centre, Centralizar asks for it back", async () => {
  await controls(-25, {}, async ({ value, center, intents }) => {
    assert.equal(value, "37,5 / 62,5");
    await act(async () => center.click());
    await settle();
    assert.deepEqual(intents, [
      { kind: "balance", gameInstance: 4, chatInstance: 7, position: 0 },
    ]);
  });
});

test("a volume changed elsewhere is explained", async () => {
  const notice = "Ajuste externo de volume desativou o balanço.";
  await controls(0, { reset: true }, ({ text }) =>
    assert.ok(text.includes(notice)),
  );
  await controls(0, {}, ({ text }) => assert.ok(!text.includes(notice)));
});

// REF-088: a barra mostra onde os botões do headset deixaram o balanço.
test("at the centre, the bar says whether it follows the headset", async () => {
  await controls(0, { headset: 0 }, ({ slider, center, text }) => {
    assert.equal(slider.disabled, false);
    assert.equal(center, undefined);
    assert.ok(text.includes("Acompanha os botões do headset"));
    assert.ok(!text.includes("Balanço do sistema"));
  });
  await controls(0, {}, ({ text }) =>
    assert.ok(text.includes("Balanço do sistema")),
  );
});

test("moved by the headset, the bar can still be brought to the centre", async () => {
  await controls(50, { headset: 50 }, async (view) => {
    assert.equal(view.value, "75 / 25");
    assert.equal(view.slider.disabled, false);
    await act(async () => view.center.click());
    await settle();
    assert.equal(view.intents[0].position, 0);
  });
});

for (const [headset, value, silent] of [
  [100, "100 / 0", "Game"],
  [-100, "0 / 100", "Chat"],
])
  test(`with ${silent} silent on the headset, the bar is held and says what to press`, async () => {
    await controls(headset, { headset }, (view) => {
      assert.equal(view.value, value);
      assert.equal(view.slider.disabled, true);
      assert.equal(view.held, true);
      assert.equal(view.reason, null);
      assert.equal(view.center, undefined);
      assert.ok(
        view.text.includes(
          `O ${silent} está mudo no headset. Aperte ${silent} no headset para trazê-lo de volta.`,
        ),
      );
    });
  });

test("the bar glides when the headset moves it, not when it is dragged", async () => {
  const calls = [];
  const element = window.Element.prototype;
  const { animate } = element;
  element.animate = function (keyframes) {
    calls.push(keyframes[0].transform ?? keyframes[0].opacity);
    return new window.EventTarget();
  };
  window.KeyframeEffect ??= class {};
  const width = Object.getOwnPropertyDescriptor(
    window.HTMLElement.prototype,
    "clientWidth",
  );
  Object.defineProperty(window.HTMLElement.prototype, "clientWidth", {
    configurable: true,
    value: 400,
  });
  const { dataset } = document.documentElement;
  try {
    for (const mode of ["on", "off"])
      await controls(0, { headset: 0 }, async ({ publish, slider }) => {
        dataset.motion = mode;
        calls.length = 0;
        // O balanço vai para o Chat: a barra vem do centro, 100 px à direita.
        await publish({ balance: 50, headsetBalance: 50 });
        assert.equal(slider.value, "-50");
        assert.deepEqual(
          calls,
          mode === "on" ? [...Array(3).fill("translateX(100px)"), 0] : [],
        );
        // Arrastada, a barra já está onde o cursor a deixou.
        calls.length = 0;
        await act(async () => {
          Object.getOwnPropertyDescriptor(
            window.HTMLInputElement.prototype,
            "value",
          ).set.call(slider, "-20");
          slider.dispatchEvent(new window.Event("input", { bubbles: true }));
        });
        await settle();
        assert.deepEqual(calls, []);
      });
  } finally {
    element.animate = animate;
    if (width)
      Object.defineProperty(window.HTMLElement.prototype, "clientWidth", width);
    else delete window.HTMLElement.prototype.clientWidth;
    delete dataset.motion;
  }
});
