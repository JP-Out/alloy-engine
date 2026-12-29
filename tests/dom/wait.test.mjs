// REF-086: a leitura não move os painéis, os valores anteriores ficam à vista,
// o aviso automático espera 0,4 s e uma recarga pedida dá sinal na hora.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, test } from "node:test";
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

const astro = {
  ...vata,
  id: "astro-1",
  model: "astro_a50_gen4_pc_xbox",
  displayName: "ASTRO A50",
  headset: "connected",
  transport: "wireless",
};
const dex = {
  ...vata,
  id: "dex-1",
  model: "logitech_superlight2_dex",
  displayName: "DEX",
  headset: "connected",
  transport: "wireless",
};

let server;
let modules;
let root;
let container;
let animated;

before(async () => {
  window.KeyframeEffect = class {
    constructor(target) {
      this.target = target;
    }
  };
  window.Element.prototype.animate = function (keyframes, options) {
    const animation = new window.EventTarget();
    animation.effect = new window.KeyframeEffect(this);
    animation.finish = () => {};
    animated.push({ element: this, from: keyframes[0], options });
    return animation;
  };
  server = await createAppServer();
  const load = (path) => server.ssrLoadModule(path);
  modules = {
    ...(await load("/src/features/home/home.tsx")),
    ...(await load("/src/features/astro/page.tsx")),
    ...(await load("/src/features/vata/page.tsx")),
    ...(await load("/src/features/vata/settings.tsx")),
    ...(await load("/src/features/dex/page.tsx")),
    ...(await load("/src/lib/wait.tsx")),
    ...(await load("/src/lib/contracts.ts")),
  };
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

beforeEach(() => {
  animated = [];
  document.documentElement.dataset.motion = "on";
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
  await pause(modules.SIGNAL_MS);
});

const pause = (ms) =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms));
  });
const notice = () => container.querySelector(".wait-notice");
const page = () => container.firstElementChild;
/** Blocos da página, que não podem mudar durante uma leitura. */
const blocks = () =>
  [...page().children]
    .filter((block) => !block.matches(".wait-notice"))
    .map((block) => `${block.tagName}.${block.className}`);
const values = () =>
  [...container.querySelectorAll(".astro-value, dd, .alloy-select-value")]
    .map((value) => value.textContent)
    .join("|");

async function mount(component, props, ipc = () => null) {
  mockIPC(ipc);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  const render = (next) =>
    act(async () =>
      root.render(createElement(modules[component], { ...props, ...next })),
    );
  await render();
  await settle();
  return render;
}

const deviceProps = (device) => ({
  device,
  heading: { current: null },
  originalName: device.displayName,
  visible: true,
  active: true,
  demo: false,
  settings: false,
  preferencesBusy: false,
  preferencesError: null,
  onPersonalize: async () => true,
  onBattery: async () => true,
  onKeyboard: async () => true,
  onHighlightKeys: async () => true,
});

/** Responde a `command` só quando o teste mandar. */
function held(command, others = {}) {
  const gate = { changes: null, calls: [] };
  gate.ipc = (name, args) => {
    gate.calls.push(name);
    if (name !== command) return others[name]?.(args) ?? null;
    gate.changes = args.changes;
    return new Promise((resolve) => (gate.answer = resolve));
  };
  gate.release = async (value) => {
    await act(async () => gate.answer(value));
    await settle();
  };
  gate.publish = async (value) => {
    await act(async () => gate.changes.onmessage(value));
    await settle();
  };
  return gate;
}

const homeProps = {
  snapshot: inventory,
  loading: false,
  inventoryError: null,
  settings: settings.settings,
  preferences: [],
  customOrder: [],
  reducedMotion: false,
  view: "grid",
  viewBusy: false,
  viewError: null,
  headingRef: { current: null },
  onView() {},
  onRefresh() {},
  onOpen() {},
  onReorder: async () => true,
};

test("Home: a busca automática não empurra os cards e só avisa se demorar", async () => {
  const render = await mount("Home", homeProps);
  const before = blocks();
  await render({ loading: true });
  assert.deepEqual(blocks(), before);
  assert.equal(notice(), null, "nada pisca numa busca rápida");
  await pause(modules.LATE_MS + 50);
  assert.equal(notice().textContent, "Buscando dispositivos…");
  assert.ok(notice().querySelector("svg.eq-saving"), "roda junto do texto");
  assert.ok(notice().closest(".home-summary"), "na linha do resumo");
  assert.deepEqual(blocks(), before);
  await render({ loading: false });
  assert.equal(notice(), null);
});

test("recarga pedida: o sinal aparece na hora e fica o mínimo", async () => {
  for (const motion of ["on", "off"]) {
    document.documentElement.dataset.motion = motion;
    if (container?.isConnected) {
      await act(async () => root.unmount());
      container.remove();
    }
    animated = [];
    await mount("Home", homeProps);
    animated = [];
    await act(async () => modules.signalReload());
    assert.equal(notice().textContent, "Buscando dispositivos…", motion);
    assert.equal(
      animated.filter(({ element }) => element === notice()).length,
      motion === "on" ? 1 : 0,
    );
    await pause(modules.SIGNAL_MS - 200);
    assert.ok(notice(), "a resposta já chegou, o sinal continua");
    await pause(300);
    assert.equal(notice(), null);
  }
});

test("Home: uma falha entra e os cards deslizam até o novo lugar", async () => {
  let top = 0;
  const measure = window.Element.prototype.getBoundingClientRect;
  window.Element.prototype.getBoundingClientRect = function () {
    const y = this.matches?.(".home-inventory") ? top : 0;
    return { x: 0, y, top: y, left: 0, width: 100, height: 50 };
  };
  try {
    const render = await mount("Home", homeProps);
    animated = [];
    top = 0;
    const inventoryList = container.querySelector(".home-inventory");
    Object.defineProperty(inventoryList, "getBoundingClientRect", {
      value: () => ({
        y: container.querySelector(".home-message") ? 120 : 0,
      }),
    });
    await render({
      inventoryError: "Não foi possível carregar os dispositivos.",
    });
    const slide = animated.find(({ element }) => element === inventoryList);
    assert.equal(slide.from.transform, "translateY(-120px)");
    const shown = animated.find(({ element }) =>
      element.matches(".home-message"),
    );
    assert.equal(shown.from.opacity, 0);
  } finally {
    window.Element.prototype.getBoundingClientRect = measure;
  }
});

test("A50: na primeira leitura os painéis já estão lá, com —", async () => {
  for (const view of [false, true]) {
    if (container?.isConnected) await act(async () => root.unmount());
    const gate = held("watch_astro");
    await mount(
      "AstroPage",
      { ...deviceProps(astro), settings: view },
      gate.ipc,
    );
    const before = blocks();
    assert.match(values(), /—/);
    assert.doesNotMatch(
      container.querySelector(".astro-grid").textContent,
      /Indisponível|Sem leitura|indisponível/,
      "esperar não é estar indisponível",
    );
    assert.equal(notice(), null);
    await pause(modules.LATE_MS + 50);
    assert.equal(notice().textContent, "Lendo…");
    assert.deepEqual(blocks(), before);
    await gate.release(null);
    assert.equal(notice(), null);
    assert.match(
      container.textContent,
      /Sem leitura|Indisponível nesta sessão/,
      "sem resposta, o motivo aparece",
    );
    if (view)
      assert.ok(
        animated.some(({ element }) => element.matches("dd")),
        "os valores clareiam",
      );
    container.remove();
  }
});

test("A50: o aviso da base bloqueada espera a leitura e entra deslizando", async () => {
  for (const view of [false, true]) {
    if (container?.isConnected) await act(async () => root.unmount());
    const gate = held("watch_astro");
    const device = { ...astro, usbBlocked: true };
    await mount(
      "AstroPage",
      { ...deviceProps(device), settings: view },
      gate.ipc,
    );
    const warning = () => container.querySelector(".astro-blocked");
    assert.equal(warning(), null);
    const grid = container.querySelector(".astro-grid");
    Object.defineProperty(grid, "getBoundingClientRect", {
      value: () => ({ y: warning() ? 34 : 0 }),
    });
    await pause(modules.LATE_MS + 50);
    assert.equal(warning(), null);
    animated = [];
    await gate.release(null);
    assert.match(warning().textContent, /Base bloqueada por segurança/);
    assert.ok(animated.some(({ element }) => element === warning()));
    assert.equal(
      animated.find(({ element }) => element === grid).from.transform,
      "translateY(-34px)",
    );
    container.remove();
  }
});

const reading = { ...vataState, read: { kind: "reading" } };

test("VATA: a primeira leitura não inventa valores", async () => {
  const gate = held("watch_vata");
  const device = { ...vata, id: "vata-nunca-lido" };
  await mount("VataLighting", deviceProps(device), gate.ipc);
  const before = blocks();
  assert.doesNotMatch(values(), /\d/);
  for (const input of container.querySelectorAll("input, .vata-grid button"))
    assert.equal(input.disabled, true);
  assert.equal(container.querySelector("[aria-checked=true]"), null);
  assert.equal(notice(), null);
  await gate.publish({ ...reading, id: device.id });
  assert.deepEqual(blocks(), before);
  assert.doesNotMatch(container.textContent, /desativada/);
  assert.doesNotMatch(
    container.querySelector(".vata-controls").textContent,
    /Sem leitura/,
  );
  await gate.publish({ ...vataState, id: device.id });
  assert.deepEqual(blocks(), before);
  assert.match(values(), /50%/);
  assert.ok(animated.some(({ element }) => element.matches(".astro-value")));
});

const MODE_KEY = "alloy-engine:vata-effect";
const fields = () => [
  ...container.querySelectorAll(".vata-grid > *, .vata-key-bar"),
];

/** Resposta confirmada com os campos que o efeito tem no catálogo. */
function answerFor(effect, id) {
  const state = structuredClone({ ...vataState, id });
  const { reading } = state.read.snapshot;
  const has = (kind) => effect.fields.some((field) => field.kind === kind);
  reading.effect.id = effect.id;
  if (!has("speed")) reading.speed = null;
  if (has("direction"))
    reading.direction = {
      value: { raw: 255, choice: "first" },
      read: "confirmed",
    };
  if (has("color"))
    reading.color = {
      value: { r: 255, g: 80, b: 0, flag: false },
      read: "confirmed",
    };
  if (has("palette"))
    reading.palette = { value: { raw: 1, position: 1 }, read: "confirmed" };
  if (effect.perKeyEditor) {
    reading.keys = modules.VATA_SAMPLE_KEYS;
    state.write.access.keys = true;
  }
  return state;
}

test("VATA: na primeira visita, nenhum controle sai do lugar (REF-093)", async () => {
  for (const effect of modules.VATA_EFFECTS)
    for (const remembered of [false, true]) {
      if (container?.isConnected) {
        await act(async () => root.unmount());
        container.remove();
      }
      const where = `${effect.name}, ${remembered ? "já lido" : "nunca lido"}`;
      window.localStorage.clear();
      if (remembered) window.localStorage.setItem(MODE_KEY, String(effect.id));
      const id = `vata-${effect.id}-${remembered}`;
      const gate = held("watch_vata");
      await mount("VataLighting", deviceProps({ ...vata, id }), gate.ipc);
      const before = fields();
      assert.doesNotMatch(values(), /\d/, where);
      assert.doesNotMatch(
        container.querySelector(".vata-controls").textContent,
        new RegExp(effect.name),
        "o efeito guardado não é mostrado como se fosse o atual",
      );
      const wide = () => !!container.querySelector("[data-full-size]");
      assert.equal(wide(), remembered && effect.perKeyEditor, where);
      await gate.release(answerFor(effect, id));
      const now = fields();
      assert.equal(wide(), effect.perKeyEditor, where);
      if (remembered) assert.equal(now.length, before.length, where);
      else assert.equal(before.length, 2, "efeito e brilho");
      before.forEach((field, index) =>
        assert.equal(field, now[index], `${where}, controle ${index}`),
      );
      assert.equal(window.localStorage.getItem(MODE_KEY), String(effect.id));
    }
});

test("VATA: efeito guardado inválido não conta como lido", async () => {
  for (const stored of ["", "19", "abc", "4.5"]) {
    if (container?.isConnected) {
      await act(async () => root.unmount());
      container.remove();
    }
    window.localStorage.setItem(MODE_KEY, stored);
    const gate = held("watch_vata");
    const device = { ...vata, id: `vata-invalido-${stored}` };
    await mount("VataLighting", deviceProps(device), gate.ipc);
    assert.equal(fields().length, 2, stored);
  }
});

test("VATA: a releitura mantém os valores e não envia nada", async () => {
  const gate = held("watch_vata");
  await mount("VataLighting", deviceProps(vata), gate.ipc);
  await gate.release(vataState);
  const [before, shown] = [blocks(), values()];
  const light = () => container.querySelector("[role=switch]");
  assert.equal(light().disabled, false);
  animated = [];

  await act(async () => window.dispatchEvent(new window.Event("focus")));
  await gate.publish(reading);
  assert.ok(gate.calls.includes("refresh_vata"));
  assert.deepEqual(blocks(), before);
  assert.equal(values(), shown);
  assert.equal(notice(), null, "voltar à janela não pisca");
  assert.equal(light().disabled, true);
  assert.equal(container.querySelector("input[type=range]").disabled, true);
  await act(async () => light().click());
  assert.ok(!gate.calls.includes("apply_vata"), "valor antigo não é enviado");

  await gate.publish(vataState);
  assert.equal(light().disabled, false);
  assert.equal(animated.length, 0, "nada mudou, nada se move");
});

test("VATA: a releitura só marca o que ela mesma travou", async () => {
  const variants = {
    tudo: {},
    "sem efeito nem cor": { effects: null, color: false },
    "sem direção nem paleta": { direction: false, palette: false },
    "sem níveis": { brightness: [], speed: [] },
    "sem ligar": { toggle: null },
    "por tecla": { effects: [4, 20], speed: [], palette: false, keys: true },
  };
  const seen = new Set();
  for (const [name, access] of Object.entries(variants)) {
    for (const id of name === "por tecla" ? [20] : [4, 15]) {
      if (container?.isConnected) {
        await act(async () => root.unmount());
        container.remove();
      }
      const state = structuredClone(vataState);
      state.read.snapshot.reading.effect.id = id;
      if (id === 20) {
        state.read.snapshot.reading.speed = null;
        state.read.snapshot.reading.keys = modules.VATA_SAMPLE_KEYS;
      }
      state.write.access = { ...state.write.access, ...access };
      const gate = held("watch_vata");
      await mount("VataLighting", deviceProps(vata), gate.ipc);
      await gate.release(state);
      const controls = () => [
        ...container.querySelectorAll(
          ".vata-controls :is(button, input:not([type=hidden]))",
        ),
      ];
      const before = controls().map((control) => control.disabled);
      await gate.publish({ ...state, read: { kind: "reading" } });
      assert.equal(controls().length, before.length);
      controls().forEach((control, index) => {
        seen.add(before[index]);
        const where = `${name}, efeito ${id}, controle ${index}`;
        assert.equal(
          !!control.closest("[data-rereading]"),
          !before[index] && control.disabled,
          where,
        );
        if (before[index]) assert.equal(control.disabled, true, where);
      });
    }
  }
  assert.equal(seen.size, 2, "há controles livres e já desabilitados");
});

test("VATA: falha na releitura tira os valores; Ler novamente dá sinal", async () => {
  const gate = held("watch_vata");
  await mount("VataLighting", deviceProps(vata), gate.ipc);
  await gate.release(vataState);
  await gate.publish(reading);
  await gate.publish({
    ...vataState,
    read: { kind: "idle" },
  });
  assert.doesNotMatch(values(), /50%/);
  assert.match(container.textContent, /Sem leitura/);
  const retry = [...container.querySelectorAll("button")].find(
    (button) => button.textContent === "Ler novamente",
  );
  await act(async () => retry.click());
  assert.equal(notice().textContent, "Lendo…");
  assert.ok(gate.calls.includes("refresh_vata"));
});

test("VATA: sem resposta do aplicativo, a espera termina", async () => {
  await mount("VataLighting", deviceProps(vata), (name) => {
    if (name === "watch_vata") throw new Error("ipc");
    return null;
  });
  await pause(modules.LATE_MS + 50);
  assert.equal(notice(), null);
  assert.match(container.textContent, /Sem leitura/);
});

test("DEX: Controles e Configurações esperam com — e sem pular", async () => {
  for (const view of [false, true]) {
    const gate = held("watch_dex");
    await mount("DexPage", { ...deviceProps(dex), settings: view }, gate.ipc);
    const before = blocks();
    assert.doesNotMatch(container.innerHTML, /Indisponível|Sem leitura/);
    if (!view) {
      const texts = (selector) =>
        [...container.querySelectorAll(selector)].map((e) => e.textContent);
      assert.deepEqual(texts(".eq-slot-name"), Array(5).fill("—"));
      assert.deepEqual(texts(".astro-scale > span"), ["—", "—"]);
    }
    assert.equal(notice(), null);
    await pause(modules.LATE_MS + 50);
    assert.equal(notice().textContent, "Lendo…");
    await gate.release(null);
    assert.equal(notice(), null);
    assert.deepEqual(blocks(), before);
    assert.match(container.innerHTML, /Indisponível|Sem leitura/);
    if (!view) {
      await act(async () => root.unmount());
      container.remove();
    }
  }
});

test("com as animações desligadas nada anima, nem é medido", async () => {
  document.documentElement.dataset.motion = "off";
  const gate = held("watch_vata");
  await mount("VataLighting", deviceProps(vata), gate.ipc);
  const measure = window.Element.prototype.getBoundingClientRect;
  let measured = 0;
  window.Element.prototype.getBoundingClientRect = function () {
    measured += 1;
    return measure.call(this);
  };
  try {
    await gate.release(vataState);
    await gate.publish({ ...vataState, read: { kind: "idle" } });
    assert.equal(measured, 0);
    assert.equal(animated.length, 0);
  } finally {
    window.Element.prototype.getBoundingClientRect = measure;
  }
});
