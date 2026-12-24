// REF-018: o Balanço Game/Chat na tela Controles. Bloqueado com motivo quando o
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
    (item) => item.textContent === "Balanço Game/Chat",
  );
  const slider = document.getElementById(label.htmlFor);
  const block = slider.closest(".astro-slider");
  try {
    await run({
      intents,
      slider,
      value: block.querySelector("output").textContent,
      reason: block.querySelector(".astro-capability")?.textContent ?? null,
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

test("with a position, a gesture asks for it on the two routes shown", async () => {
  await controls(
    0,
    {},
    async ({ slider, value, reason, center, intents, text }) => {
      assert.equal(slider.disabled, false);
      assert.equal(value, "50 / 50");
      assert.equal(reason, null);
      assert.ok(!text.includes("Experimental"));
      assert.equal(center, undefined);
      await act(async () => {
        Object.getOwnPropertyDescriptor(
          window.HTMLInputElement.prototype,
          "value",
        ).set.call(slider, "100");
        slider.dispatchEvent(new window.Event("input", { bubbles: true }));
      });
      await settle();
      assert.deepEqual(intents, [
        { kind: "balance", gameInstance: 4, chatInstance: 7, position: 100 },
      ]);
    },
  );
});

test("away from the centre, Centralizar asks for it back", async () => {
  await controls(-25, {}, async ({ value, center, intents }) => {
    assert.equal(value, "62,5 / 37,5");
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
