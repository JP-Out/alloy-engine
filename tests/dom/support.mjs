// Ambiente compartilhado dos testes de integração em DOM simulado: globais do
// happy-dom, fixtures no formato de src/lib/contracts.ts e o Vite em modo SSR.
// Importe-o antes de qualquer módulo que use o DOM; cada arquivo roda em
// processo próprio (veja o script `test`).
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
        motionReversed: false,
        motionSpeed: { kind: "level", value: 3 },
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
      brightness: [1, 2, 3, 4, 5],
      speed: [0, 1, 2, 3, 4, 5],
      direction: false,
      color: false,
      toggle: { lit: true, restore: null },
      locked: false,
    },
    pending: null,
    last: null,
  },
};

export async function createAppServer() {
  return createServer({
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
}

/**
 * Inventário publicado pelo canal, como o backend faz quando um aparelho é
 * ligado, desligado ou reconectado. `watch` responde a `watch_inventory`.
 */
function inventoryFeed(current) {
  let changes;
  return {
    watch(args) {
      changes = args.changes;
      return current();
    },
    publish: () => act(async () => changes.onmessage(current())),
  };
}

export async function settle() {
  for (let index = 0; index < 5; index += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
  }
}

export {
  act,
  clearMocks,
  createElement,
  createRoot,
  document,
  inventory,
  inventoryFeed,
  mockIPC,
  settings,
  vata,
  vataState,
  window,
};
