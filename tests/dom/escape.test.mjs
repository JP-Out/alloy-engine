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
const quiet = (element) =>
  element !== null && element.hasAttribute("data-quiet-focus");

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
    assert.equal(quiet(card()), true, "sem o contorno de teclado");
    // A próxima tecla de navegação revela o foco normalmente.
    await press("Shift", card());
    assert.equal(quiet(card()), true, "modificador sozinho não revela");
    await press("Tab", card());
    assert.equal(quiet(card()), false);

    // Mesmo resultado que a seta.
    await openDevice();
    await click(byLabel("Voltar à Home"));
    assert.equal(onDevice(), false);
    assert.equal(cardFocused(), true);
    assert.equal(quiet(card()), false, "a seta não marca o foco");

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
    assert.equal(
      quiet(document.activeElement),
      true,
      "o foco restaurado vem sem contorno",
    );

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

const setValue = Object.getOwnPropertyDescriptor(
  window.HTMLInputElement.prototype,
  "value",
).set;

/** Move o controle como o navegador faz durante um arraste ou uma tecla. */
async function slide(slider, value) {
  await act(async () => {
    setValue.call(slider, String(value));
    slider.dispatchEvent(new window.Event("input", { bubbles: true }));
    slider.dispatchEvent(new window.Event("change", { bubbles: true }));
  });
}

async function pointer(slider, type, pointerId = 1) {
  await act(async () => {
    slider.dispatchEvent(
      new window.PointerEvent(type, { bubbles: true, pointerId }),
    );
    if (type === "pointerdown") slider.focus();
  });
}

async function key(slider, type, name, repeat = false, modifiers = {}) {
  const event = new window.KeyboardEvent(type, {
    key: name,
    repeat,
    ...modifiers,
    bubbles: true,
    cancelable: true,
  });
  await act(async () => {
    slider.dispatchEvent(event);
  });
  return event;
}

const applied = () =>
  calls
    .filter(({ command }) => command === "apply_vata")
    .map(({ args }) => args.intent);

async function brightness() {
  await openDevice();
  const slider = document.querySelector("input[type=range]:not(:disabled)");
  assert.equal(slider !== null, true, "o brilho liberado é editável");
  return slider;
}

test("com um arraste em curso, o primeiro Esc o descarta e mantém a rota", async () => {
  await mount();
  try {
    const slider = await brightness();
    const initial = slider.value;
    await pointer(slider, "pointerdown");
    await slide(slider, 5);
    assert.equal(slider.value, "5", "rascunho em curso");

    // Esc com modificador não é o Esc de descarte nem o de navegação; as
    // solturas de Escape e Shift não confirmam o arraste em curso.
    await key(slider, "keydown", "Shift", false, { shiftKey: true });
    const shifted = await key(slider, "keydown", "Escape", false, {
      shiftKey: true,
    });
    await key(slider, "keyup", "Escape", false, { shiftKey: true });
    await key(slider, "keyup", "Shift");
    await settle();
    assert.equal(shifted.defaultPrevented, false);
    assert.equal(slider.value, "5", "Shift+Esc preserva o ajuste");
    assert.deepEqual(applied(), []);
    assert.equal(heading(), "Iluminação");

    const first = await press("Escape", slider);
    assert.equal(first.defaultPrevented, true);
    assert.equal(heading(), "Iluminação", "a rota é mantida");
    assert.equal(slider.value, initial, "o rascunho foi descartado");

    // Outro ponteiro, teclas alheias e a perda de foco não encerram o arraste
    // cancelado; o restante dele (mover e soltar) não recria nem confirma.
    await act(async () => slider.blur());
    await slide(slider, 3);
    await act(async () => slider.focus());
    await pointer(slider, "pointerdown", 2);
    await pointer(slider, "pointerup", 2);
    await key(slider, "keyup", "Shift");
    await key(slider, "keydown", "Shift");
    await key(slider, "keyup", "Shift");
    await slide(slider, 4);
    assert.equal(slider.value, initial, "o arraste cancelado não volta");
    await pointer(slider, "pointerup");
    await settle();
    assert.deepEqual(applied(), [], "nada foi enviado ao dispositivo");

    // Um arraste novo volta a confirmar normalmente.
    await pointer(slider, "pointerdown", 3);
    await slide(slider, 5);
    await pointer(slider, "pointerup", 3);
    await settle();
    assert.deepEqual(applied(), [{ kind: "brightness", value: 5 }]);

    await press("Escape", slider);
    assert.equal(onDevice(), false);
  } finally {
    await unmount();
  }
});

test("com teclas de ajuste mantidas, o primeiro Esc descarta o rascunho", async () => {
  await mount();
  try {
    const slider = await brightness();
    const initial = slider.value;
    await act(async () => slider.focus());
    await key(slider, "keydown", "ArrowRight");
    await key(slider, "keydown", "ArrowUp");
    await slide(slider, 4);
    assert.equal(slider.value, "4", "rascunho em curso");

    const first = await press("Escape", slider);
    assert.equal(first.defaultPrevented, true);
    assert.equal(slider.value, initial);

    // Soltar uma das setas ou Shift não encerra o gesto: as repetições da
    // seta ainda mantida e a soltura dela não recriam nem confirmam nada.
    await key(slider, "keyup", "ArrowUp");
    await key(slider, "keyup", "Shift");
    const repeat = await key(slider, "keydown", "ArrowRight", true);
    assert.equal(repeat.defaultPrevented, true, "a repetição não ajusta");
    await slide(slider, 5);
    assert.equal(slider.value, initial);
    await key(slider, "keyup", "ArrowRight");
    await settle();
    assert.deepEqual(applied(), []);

    // Uma nova tecla de ajuste inicia outro gesto, que confirma ao soltar.
    await key(slider, "keydown", "ArrowRight");
    await slide(slider, 4);
    await key(slider, "keyup", "ArrowRight");
    await settle();
    assert.deepEqual(applied(), [{ kind: "brightness", value: 4 }]);
    assert.equal(heading(), "Iluminação");
  } finally {
    await unmount();
  }
});

for (const continuous of [false, true]) {
  test(`slider do ASTRO${continuous ? " contínuo" : ""}: o arraste descartado por Esc não grava`, async () => {
    const { SliderControl } = await server.ssrLoadModule(
      "/src/features/astro/controls.tsx",
    );
    const commits = [];
    let cancels = 0;
    container = document.createElement("div");
    document.body.append(container);
    root = createRoot(container);
    await act(async () =>
      root.render(
        createElement(SliderControl, {
          label: "Volume",
          value: 50,
          allowed: true,
          availability: "available",
          continuous,
          interactionRevision: 0,
          onCommit: async (value) => {
            commits.push(value);
            return true;
          },
          onCancel: () => {
            cancels += 1;
          },
        }),
      ),
    );
    try {
      const slider = container.querySelector("input[type=range]");
      await pointer(slider, "pointerdown");
      await slide(slider, 60);
      const before = commits.length;
      const shifted = await key(slider, "keydown", "Escape", false, {
        shiftKey: true,
      });
      assert.equal(shifted.defaultPrevented, false);
      assert.equal(cancels, 0, "Shift+Esc preserva o ajuste");
      assert.equal(slider.value, "60");

      const first = await key(slider, "keydown", "Escape");
      assert.equal(first.defaultPrevented, true, "o controle consome o Esc");
      assert.equal(cancels, 1);

      // O mesmo arraste continua: nada é gravado até soltar o ponteiro que o
      // iniciou, nem com outro ponteiro solto ou Shift no meio.
      await slide(slider, 70);
      await pointer(slider, "pointerdown", 2);
      await pointer(slider, "pointerup", 2);
      await key(slider, "keyup", "Shift");
      await slide(slider, 75);
      await pointer(slider, "pointerup");
      await settle();
      assert.deepEqual(commits.slice(before), []);
      assert.equal(slider.value, "50", "volta ao valor confirmado");

      // Um arraste novo grava normalmente.
      await pointer(slider, "pointerdown", 3);
      await slide(slider, 80);
      await pointer(slider, "pointerup", 3);
      await settle();
      assert.deepEqual(commits.slice(before), [80]);
    } finally {
      await act(async () => root.unmount());
      container.remove();
    }
  });
}

async function mountEqualizer(editor) {
  const { EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  );
  const editors = await server.ssrLoadModule(
    "/src/features/astro/equalizer/editor.tsx",
  );
  const { useSyncExternalStore } = await import("react");
  const preset = {
    id: "custom",
    origin: "custom",
    name: "Teste",
    schemaVersion: 1,
    revision: 3,
    bands: [0, 1, 2, 3, 4].map((i) => ({
      index: i + 1,
      kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
      gainDb: 0,
      frequencyHz: 500,
      bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
    })),
  };
  const edits = [];
  const library = new EqualizerLibrary({
    list: async () => [preset],
    edit: (request) => {
      edits.push(request.bands.map((band) => band.gainDb));
      return new Promise(() => {});
    },
  });
  await library.load();
  library.select(preset.id);
  // A curva calculada vem do backend; aqui, uma resposta vazia simulada.
  mockIPC((command) => (command === "calculate_eq_response" ? [] : null));
  // Mesma ligação da página do equalizador.
  function Harness() {
    const state = useSyncExternalStore(library.subscribe, library.snapshot);
    const current = state.entries.find(
      (entry) => entry.preset.id === preset.id,
    );
    return createElement(editors[editor], {
      bands: current.draft,
      band: state.band,
      select: (band) => library.selectBand(band),
      update: (band, patch) => library.previewBand(preset.id, band, patch),
      finish: () => library.finish(preset.id),
      cancel: () => library.cancelGesture(preset.id),
    });
  }
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(Harness)));
  await settle();
  return {
    edits,
    gain: () => library.get(preset.id).draft[0].gainDb,
    async unmount() {
      await act(async () => root.unmount());
      container.remove();
      clearMocks();
    },
  };
}

test("editor básico do EQ: o arraste descartado por Esc não grava", async () => {
  const eq = await mountEqualizer("BasicEditor");
  try {
    const fader = container.querySelector("input[type=range]");
    await pointer(fader, "pointerdown");
    await slide(fader, 3);
    assert.equal(eq.gain(), 3, "ajuste em curso");

    // Shift+Esc e as solturas de Escape e Shift não descartam nem gravam.
    await key(fader, "keydown", "Shift", false, { shiftKey: true });
    const shifted = await key(fader, "keydown", "Escape", false, {
      shiftKey: true,
    });
    await key(fader, "keyup", "Escape", false, { shiftKey: true });
    await key(fader, "keyup", "Shift");
    await settle();
    assert.equal(shifted.defaultPrevented, false);
    assert.equal(eq.gain(), 3, "Shift+Esc preserva o ajuste");
    assert.deepEqual(eq.edits, [], "nada foi gravado no meio do arraste");

    const first = await key(fader, "keydown", "Escape");
    assert.equal(first.defaultPrevented, true, "o editor consome o Esc");
    assert.equal(eq.gain(), 0, "volta ao valor concluído");

    // O mesmo arraste continua, perde o foco e é solto: nada é recriado nem
    // gravado.
    await slide(fader, 5);
    await act(async () => fader.blur());
    await slide(fader, 4);
    await act(async () => fader.focus());
    await pointer(fader, "pointerdown", 2);
    await pointer(fader, "pointerup", 2);
    await key(fader, "keyup", "Shift");
    await slide(fader, 6);
    await pointer(fader, "pointerup");
    await settle();
    assert.equal(eq.gain(), 0);
    assert.deepEqual(eq.edits, [], "nada foi gravado");

    // Sem ajuste a descartar, o Esc segue para a navegação.
    const idle = await key(fader, "keydown", "Escape");
    assert.equal(idle.defaultPrevented, false);

    // Um arraste novo grava normalmente.
    await pointer(fader, "pointerdown", 3);
    await slide(fader, 4);
    await pointer(fader, "pointerup", 3);
    await settle();
    assert.equal(eq.gain(), 4);
    assert.deepEqual(eq.edits, [[4, 0, 0, 0, 0]]);
  } finally {
    await eq.unmount();
  }
});

test("gráfico do EQ: setas mantidas após Esc não ajustam nem gravam", async () => {
  const eq = await mountEqualizer("AdvancedEditor");
  try {
    const point = container.querySelector(".eq-point");
    assert.equal(point !== null, true, "o ponto da banda 1 aparece");
    await act(async () => point.focus());
    await key(point, "keydown", "ArrowUp");
    await key(point, "keydown", "ArrowRight");
    await key(point, "keydown", "ArrowUp", true);
    assert.equal(eq.gain(), 2, "ajuste em curso");

    const shifted = await key(point, "keydown", "Escape", false, {
      shiftKey: true,
    });
    assert.equal(shifted.defaultPrevented, false);
    assert.equal(eq.gain(), 2, "Shift+Esc preserva o ajuste");

    const first = await key(point, "keydown", "Escape");
    assert.equal(first.defaultPrevented, true);
    assert.equal(eq.gain(), 0, "o ajuste foi descartado");

    // Soltar uma das setas não libera a outra: as repetições e as solturas
    // não ajustam nem gravam.
    await key(point, "keyup", "ArrowRight");
    await key(point, "keydown", "ArrowUp", true);
    await key(point, "keyup", "Shift");
    await key(point, "keydown", "ArrowUp", true);
    await key(point, "keyup", "ArrowUp");
    await settle();
    assert.equal(eq.gain(), 0);
    assert.deepEqual(eq.edits, []);

    // Uma nova seta ajusta e grava ao soltar.
    await key(point, "keydown", "ArrowUp");
    await key(point, "keyup", "ArrowUp");
    await settle();
    assert.equal(eq.gain(), 1);
    assert.deepEqual(eq.edits, [[1, 0, 0, 0, 0]]);
  } finally {
    await eq.unmount();
  }
});

test("títulos focados por código e o foco restaurado por Esc não têm contorno", async () => {
  const { readFile } = await import("node:fs/promises");
  const css = await readFile(
    new URL("../../src/styles/alloy.css", import.meta.url),
    "utf8",
  );
  assert.match(css, /h1\[tabindex="-1"\]:focus\s*\{\s*outline: 0;/);
  assert.match(
    css,
    /\[data-quiet-focus\]\[data-quiet-focus\]:focus-visible\s*\{\s*outline: 0;/,
  );
});

// REF-008: o ponteiro deixa o foco num controle; Esc não deve revelá-lo.
async function tap(element) {
  await act(async () => {
    element.dispatchEvent(
      new window.PointerEvent("pointerdown", { bubbles: true }),
    );
    element.focus();
  });
}

test("Esc após um clique não revela o foco; a navegação por teclado revela", async () => {
  await mount();
  try {
    await tap(card());
    const idle = await press("Escape");
    assert.equal(idle.defaultPrevented, false, "na Home, Esc segue livre");
    assert.equal(cardFocused(), true, "o foco continua no controle");
    assert.equal(quiet(card()), true, "sem o contorno de teclado");
    await press("Shift");
    assert.equal(quiet(card()), true, "modificador sozinho não revela");
    await press("Tab");
    assert.equal(quiet(card()), false, "Tab revela o foco");

    // Foco obtido pelo teclado mantém o contorno ao pressionar Esc.
    await act(async () => card().blur());
    await act(async () => card().focus());
    await press("Escape");
    assert.equal(quiet(card()), false, "foco do teclado preservado");

    // Campos de texto já mostram o foco ao clique; Esc não o esconde.
    const field = document.createElement("input");
    document.body.append(field);
    try {
      await tap(field);
      await press("Escape");
      assert.equal(quiet(field), false, "campo de texto inalterado");
    } finally {
      field.remove();
    }
  } finally {
    await unmount();
  }
});

test("a lista aberta pelo ponteiro e fechada por Esc devolve o foco sem contorno", async () => {
  await mount();
  try {
    await openDevice();
    const picker = document.querySelector(".vata-picker");
    await tap(picker);
    await click(picker);
    assert.equal(shows("[role=listbox]"), true, "lista aberta");
    await press("Escape", document.querySelector("[role=listbox]"));
    assert.equal(shows("[role=listbox]"), false);
    assert.equal(document.activeElement === picker, true, "foco restaurado");
    assert.equal(quiet(picker), true, "sem o contorno de teclado");

    // Aberta pelo teclado, a restauração mantém o contorno.
    await press("ArrowDown", picker);
    assert.equal(shows("[role=listbox]"), true, "lista aberta pelo teclado");
    await press("Escape", document.querySelector("[role=listbox]"));
    assert.equal(shows("[role=listbox]"), false);
    assert.equal(document.activeElement === picker, true);
    assert.equal(quiet(picker), false, "foco do teclado preservado");
  } finally {
    await unmount();
  }
});

test("o modal abre sem focar o X: foca o campo marcado ou o próprio diálogo", async () => {
  const { SettingsDialog } = await server.ssrLoadModule(
    "/src/features/settings/controls.tsx",
  );
  const opener = document.createElement("button");
  const host = document.createElement("div");
  document.body.append(opener, host);
  const dialogRoot = createRoot(host);
  const render = (named) =>
    act(async () => {
      dialogRoot.render(
        createElement(
          SettingsDialog,
          { label: "Renomear preset", onClose() {} },
          createElement("button", { id: "dismiss", type: "button" }, "X"),
          named &&
            createElement("input", { id: "name", "data-autofocus": true }),
          createElement("button", { type: "button" }, "OK"),
        ),
      );
    });
  const active = () =>
    document.activeElement?.id || document.activeElement?.tagName;
  try {
    opener.focus();
    await render(false);
    assert.equal(active(), "DIALOG", "sem campo, o foco fica no diálogo");
    await act(async () => dialogRoot.render(null));
    await settle();
    assert.equal(document.activeElement === opener, true, "foco restaurado");

    opener.focus();
    await render(true);
    assert.equal(active(), "name", "o campo marcado recebe o foco");
    await act(async () => dialogRoot.render(null));
    await settle();
    assert.equal(document.activeElement === opener, true, "foco restaurado");
  } finally {
    await act(async () => dialogRoot.unmount());
    opener.remove();
    host.remove();
  }
});
