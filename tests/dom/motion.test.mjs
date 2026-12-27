// REF-070: o que se move em cada ação e nada com a opção desligada. O
// happy-dom não anima: `animate` só registra o que o Alloy pediu.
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
  inventoryFeed,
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
const box = { x: 10, y: 10, width: 200, height: 100 };

let server;
let App;
let root;
let container;
let calls;
let plugAstro;

class KeyframeEffect {
  constructor(target) {
    this.target = target;
  }
}

before(async () => {
  window.KeyframeEffect = KeyframeEffect;
  window.Element.prototype.getBoundingClientRect = () => ({ ...box });
  window.Element.prototype.animate = function (keyframes, options) {
    const animation = new window.EventTarget();
    animation.effect = new KeyframeEffect(this);
    animation.finish = () =>
      animation.dispatchEvent(new window.Event("finish"));
    calls.push({ element: this, from: keyframes[0], options, animation });
    return animation;
  };
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

beforeEach(() => {
  calls = [];
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  document
    .querySelectorAll("[data-leaving], .settings-dialog-backdrop")
    .forEach((element) => element.remove());
});

async function open(animations) {
  const stored = structuredClone(settings);
  stored.settings.animations = animations;
  let devices = [vata];
  let revision = 0;
  const feed = inventoryFeed(() => ({
    ...inventory,
    revision: devices.length,
    devices,
  }));
  plugAstro = async () => {
    calls = [];
    devices = [astro, vata];
    await feed.publish();
    await settle();
  };
  const responses = {
    get_settings: () => stored,
    list_inventory: () => ({ ...inventory, devices }),
    watch_inventory: feed.watch,
    get_home_view_preference: () => ({ view: "grid", revision: 0 }),
    set_home_view_preference: ({ request }) => ({
      view: request.view,
      revision: ++revision,
    }),
    save_session_route: () => [],
    watch_vata: () => vataState,
    refresh_vata: () => vataState,
  };
  mockIPC((command, payload) => responses[command]?.(payload) ?? null);
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
}

const byLabel = (label) => document.querySelector(`[aria-label="${label}"]`);
async function click(element) {
  calls = [];
  await act(async () => element.click());
  await settle();
}
const moved = (selector) =>
  calls.filter(({ element }) => element.matches(selector));

test("cards rise at start, make room for a new device and glide to the list", async () => {
  await open(true);
  assert.equal(moved(".device-entry").length, 1);
  assert.equal(moved(".device-entry")[0].from.transform, "translateY(16px)");
  assert.equal(moved(".device-card-media")[0].options.delay, 80);

  await plugAstro();
  assert.equal(moved(".device-entry").length, 1, "só o card novo sobe");
  assert.equal(
    moved(".device-entry")[0].element.querySelector("[data-device-id]").dataset
      .deviceId,
    astro.id,
  );
  assert.equal(moved(".device-card-surface").length, 1, "o antigo desliza");

  await click(byLabel("Mostrar lista"));
  assert.equal(moved(".device-entry").length, 0);
  assert.equal(moved(".device-card-surface").length, 2);
});

test("screens advance, switch and step back", async () => {
  await open(true);
  await click(document.querySelector("[data-device-id]"));
  assert.equal(moved(".device-scroll")[0].from.transform, "translateX(24px)");
  assert.equal(moved(".device-sidebar")[0].from.transform, "translateX(-16px)");

  await click(document.querySelector(".device-sidebar button:last-child"));
  assert.equal(moved(".device-scroll").length, 0);
  assert.ok(moved(".vata-page > *").length > 0);

  await click(byLabel("Voltar à Home"));
  assert.equal(moved(".home-scroll")[0].from.transform, "translateX(-24px)");
});

test("a closed dialog leaves an inert copy that disappears by itself", async () => {
  await open(true);
  await click(document.querySelector("header [aria-label='Configurações']"));
  assert.ok(moved(".settings-card").length > 0);
  const button = (text) =>
    [...document.querySelectorAll("button")].find(
      (item) => item.textContent.trim() === text,
    );
  await click(button("Restaurar"));
  assert.ok(document.querySelector("dialog"));
  await click(button("Cancelar"));
  assert.equal(document.querySelector("dialog"), null, "o diálogo sai na hora");
  const copy = document.querySelector("[data-leaving]");
  assert.equal(copy.inert, true);
  assert.equal(copy.querySelector("[id]"), null);
  assert.equal(calls.length, 2, "painel e fundo");
  calls.forEach(({ animation }) => animation.finish());
  assert.equal(
    document.querySelector("[data-leaving], .settings-dialog-backdrop"),
    null,
  );
});

test("a search only moves the blocks it brings in", async () => {
  await open(true);
  await click(document.querySelector("header [aria-label='Configurações']"));
  const search = async (text) => {
    calls = [];
    const field = container.querySelector('[role="searchbox"]');
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value",
      ).set.call(field, text);
      field.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    await settle();
    return calls.map(
      ({ element }) => element.querySelector("h2, p").textContent,
    );
  };
  assert.deepEqual(await search("anima"), [], "os cards já estavam na tela");
  assert.deepEqual(await search("bluetooth"), [
    "Nenhuma configuração encontrada",
  ]);
  assert.deepEqual(await search("layout"), ["Teclados", "Nos aparelhos"]);
  assert.deepEqual(await search("layout p"), []);
  assert.deepEqual(await search(""), [], "limpar devolve a página na hora");
});

test("nothing is animated, measured or copied with animations off", async () => {
  await open(false);
  assert.equal(document.documentElement.dataset.motion, "off");
  const start = calls.length;
  await plugAstro();
  const arrived = calls.length;
  await click(byLabel("Mostrar lista"));
  const listed = calls.length;
  await click(document.querySelector("[data-device-id=vata-1]"));
  const opened = calls.length;
  await click(byLabel("Voltar à Home"));
  assert.deepEqual(
    [start, arrived, listed, opened, calls.length],
    [0, 0, 0, 0, 0],
  );
});
