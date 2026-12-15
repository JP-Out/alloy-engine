// REF-004: Esc no App real (DOM do happy-dom, IPC do Tauri simulado).
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { Window } from "happy-dom";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));

const window = new Window({ url: "http://localhost/" });
const { document } = window;
const overridden = new Set([
  "Event",
  "EventTarget",
  "CustomEvent",
  "MessageEvent",
  "navigator",
]);
for (const key of Object.getOwnPropertyNames(window)) {
  if (key in globalThis && !overridden.has(key)) continue;
  Object.defineProperty(globalThis, key, {
    configurable: true,
    get: () => window[key],
  });
}
Object.defineProperty(globalThis, "window", { value: window });
globalThis.IS_REACT_ACT_ENVIRONMENT = true;
window.matchMedia = (query) => ({
  matches: false,
  media: query,
  addEventListener() {},
  removeEventListener() {},
  addListener() {},
  removeListener() {},
});

const { act, createElement } = await import("react");
const { createRoot } = await import("react-dom/client");
const { mockIPC, clearMocks } = await import("@tauri-apps/api/mocks");
const { createServer } = await import("vite");
const { default: react } = await import("@vitejs/plugin-react");

const vata = {
  id: "vata-1",
  model: "redragon_vata_pro_abnt2",
  displayName: "Redragon VATA PRO",
  connection: "connected",
  headset: null,
  recognition: "recognized",
  access: "permitted_by_metadata",
  persistentIdentity: true,
  transport: "usb",
  generation: 1,
  hidGeneration: 1,
  revision: 1,
  capabilities: [],
};

const inventory = {
  contractVersion: 3,
  source: "system",
  scenario: null,
  discovery: "available",
  revision: 1,
  devices: [vata],
};

const settings = {
  settings: {
    theme: "dark",
    language: "portuguese",
    autostart: false,
    startMinimized: false,
    closeAction: "quit",
    restoreView: false,
    defaultHomeView: "grid",
    animations: false,
    windowControls: "automatic",
    detectDevices: true,
    showDisconnected: true,
    showUnsupported: true,
    deviceOrder: "name_asc",
    detectKeyboard: true,
    keyboardLayout: "abnt2",
    keyboardFormat: "full_size",
    animateRgb: false,
    previewRate: "balanced",
    alertBattery: false,
    batteryThreshold: 20,
    alertConnection: false,
    alertCommunication: false,
  },
  revision: 1,
  devices: [],
  customOrder: [],
  sessionRoute: null,
};

const vataState = {
  id: vata.id,
  generation: 1,
  revision: 1,
  identity: {
    verdict: "compatible",
    usbId: "0c45:5004",
    revision: "1.05",
    interface: 1,
    collection: "ff1c:0092",
    fingerprintMatches: true,
    port: null,
  },
  read: {
    kind: "confirmed",
    snapshot: {
      hidGeneration: 1,
      revision: 7,
      origin: "device",
      reading: {
        activeSlot: 0,
        effect: { kind: "known", id: 4 },
        brightness: { value: { kind: "level", value: 3 }, read: "confirmed" },
        speed: { value: { kind: "level", value: 3 }, read: "confirmed" },
        direction: null,
        color: null,
        lit: "on",
        rawInfo: "",
        rawRecords: [],
      },
    },
  },
  write: {
    enabled: true,
    access: {
      effects: [4],
      brightness: [0, 1, 2, 3, 4, 5],
      speed: [0, 1, 2, 3, 4],
      color: false,
      toggle: { lit: true, restore: null },
      locked: false,
    },
    pending: null,
    last: null,
  },
};

const calls = [];
const responses = {
  get_settings: () => settings,
  list_inventory: () => inventory,
  refresh_inventory: () => inventory,
  watch_inventory: () => inventory,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
  watch_vata: () => vataState,
};

let server;
let App;
let root;
let container;

before(async () => {
  server = await createServer({
    root: ROOT,
    configFile: false,
    logLevel: "error",
    appType: "custom",
    server: { middlewareMode: true, hmr: false, ws: false },
    optimizeDeps: { noDiscovery: true, include: [] },
    plugins: [
      {
        // Estilos não participam do comportamento testado.
        name: "alloy-test-styles",
        enforce: "pre",
        resolveId: (id) => (id.endsWith(".css") ? "\0alloy-style" : null),
        load: (id) => (id === "\0alloy-style" ? "export default {};" : null),
      },
      react(),
    ],
  });
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function settle() {
  for (let index = 0; index < 5; index += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
  }
}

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

async function press(key, target = document.activeElement ?? document.body) {
  const event = new window.KeyboardEvent("keydown", {
    key,
    bubbles: true,
    cancelable: true,
  });
  await act(async () => {
    target.dispatchEvent(event);
  });
  await settle();
  return event;
}

async function click(element) {
  await act(async () => {
    element.click();
  });
  await settle();
}

// As asserções comparam só valores primitivos: um nó do DOM numa falha seria
// inspecionado por inteiro pelo relatório do node:test.
const heading = () => document.querySelector("h1")?.textContent ?? null;
const card = () => document.querySelector(`[data-device-id="${vata.id}"]`);
const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
const shows = (selector) => document.querySelector(selector) !== null;
const onDevice = () => shows(".device-layout");
const cardFocused = () => card() !== null && document.activeElement === card();

async function openDevice() {
  assert.equal(card() !== null, true, "o cartão do periférico aparece na Home");
  await click(card());
  assert.equal(heading(), "Iluminação");
}

test("Esc na tela do periférico equivale à seta Voltar à Home", async () => {
  await mount();
  try {
    await openDevice();
    const event = await press("Escape");
    assert.equal(event.defaultPrevented, true);
    assert.equal(onDevice(), false, "a Home voltou");
    assert.equal(cardFocused(), true, "o foco volta ao cartão");

    // Mesmo resultado que a seta.
    await openDevice();
    await click(byLabel("Voltar à Home"));
    assert.equal(onDevice(), false);
    assert.equal(cardFocused(), true);

    // Na Home, Esc não tem nível anterior e não é consumido.
    const idle = await press("Escape");
    assert.equal(idle.defaultPrevented, false);
    assert.equal(card() !== null, true);
  } finally {
    await unmount();
  }
});

test("Esc nas Configurações equivale à seta e volta à tela anterior", async () => {
  await mount();
  try {
    await openDevice();
    await click(byLabel("Configurações"));
    assert.equal(shows(".settings-page"), true);
    await press("Escape");
    assert.equal(shows(".settings-page"), false);
    assert.equal(heading(), "Iluminação", "volta ao periférico, como a seta");

    await click(byLabel("Configurações"));
    await click(document.querySelector(".settings-page button[aria-label]"));
    assert.equal(shows(".settings-page"), false);
    assert.equal(heading(), "Iluminação");
  } finally {
    await unmount();
  }
});

test("com a lista de efeitos aberta, o primeiro Esc a fecha e mantém a rota", async () => {
  await mount();
  try {
    await openDevice();
    const picker = document.querySelector(".vata-picker");
    await click(picker);
    assert.equal(shows("[role=listbox]"), true, "lista aberta");
    const first = await press(
      "Escape",
      document.querySelector("[role=listbox]"),
    );
    assert.equal(first.defaultPrevented, true);
    assert.equal(shows("[role=listbox]"), false);
    assert.equal(heading(), "Iluminação", "a rota é mantida");
    await press("Escape");
    assert.equal(onDevice(), false);
  } finally {
    await unmount();
  }
});

test("com um ajuste em curso, o primeiro Esc o descarta e mantém a rota", async () => {
  await mount();
  try {
    await openDevice();
    const slider = document.querySelector("input[type=range]:not(:disabled)");
    assert.equal(slider !== null, true, "o brilho liberado é editável");
    const initial = slider.value;
    await act(async () => {
      slider.dispatchEvent(
        new window.PointerEvent("pointerdown", { bubbles: true }),
      );
      slider.focus();
    });
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    ).set;
    await act(async () => {
      setter.call(slider, "5");
      slider.dispatchEvent(new window.Event("input", { bubbles: true }));
      slider.dispatchEvent(new window.Event("change", { bubbles: true }));
    });
    assert.equal(slider.value, "5", "rascunho em curso");

    const first = await press("Escape", slider);
    assert.equal(first.defaultPrevented, true);
    assert.equal(heading(), "Iluminação", "a rota é mantida");
    assert.equal(slider.value, initial, "o rascunho foi descartado");

    // O restante do mesmo gesto (mover e soltar) não recria nem confirma o
    // ajuste descartado.
    await act(async () => {
      setter.call(slider, "4");
      slider.dispatchEvent(new window.Event("input", { bubbles: true }));
      slider.dispatchEvent(new window.Event("change", { bubbles: true }));
    });
    assert.equal(
      slider.value,
      initial,
      "o gesto cancelado não recria o rascunho",
    );
    await act(async () => {
      slider.dispatchEvent(
        new window.PointerEvent("pointerup", { bubbles: true }),
      );
    });
    await settle();
    assert.equal(
      calls.some(({ command }) => command === "apply_vata"),
      false,
      "nada foi enviado ao dispositivo",
    );

    await press("Escape", slider);
    assert.equal(onDevice(), false);
  } finally {
    await unmount();
  }
});
