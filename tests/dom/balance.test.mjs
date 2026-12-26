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

async function controls(balance, { routes = both, reset = false } = {}, run) {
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
  mockIPC((command, args) => {
    if (command === "watch_astro") return first;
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
    assert.equal(fill.getPropertyValue("--fill-start"), "37.5%");
    assert.equal(fill.getPropertyValue("--fill-width"), "12.5%");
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
