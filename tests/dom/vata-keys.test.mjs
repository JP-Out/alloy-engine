// Cor por tecla do Customizável (REF-082): escolha na prévia e gravação única.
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
  vata,
  vataState,
  window,
} from "./support.mjs";

let server, VataLighting, geometry, sample, keys, resetKeysDrafts;
before(async () => {
  server = await createAppServer();
  ({ VataLighting } = await server.ssrLoadModule(
    "/src/features/vata/page.tsx",
  ));
  ({ VATA_KEYBOARD_GEOMETRY: geometry, VATA_SAMPLE_KEYS: sample } =
    await server.ssrLoadModule("/src/lib/contracts.ts"));
  keys = await server.ssrLoadModule("/src/features/vata/keys.ts");
  ({ resetKeysDrafts } = await server.ssrLoadModule(
    "/src/features/vata/keys-store.ts",
  ));
});
after(async () => {
  await server?.close();
  window.close();
});

const custom = (colors = sample) => {
  const state = structuredClone(vataState);
  const { reading } = state.read.snapshot;
  reading.effect.id = 20;
  reading.speed = null;
  reading.keys = colors;
  state.write.access = {
    ...state.write.access,
    effects: [4, 20],
    speed: [],
    palette: false,
    keys: true,
  };
  state.write.originalKeys = null;
  return state;
};

let host, root, push, applied, demo, captured;
beforeEach(() => {
  applied = [];
  captured = [];
  demo = false;
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  act(() => resetKeysDrafts());
  clearMocks();
});

const render = () =>
  act(async () =>
    root.render(
      createElement(VataLighting, {
        device: vata,
        heading: { current: null },
        demo,
        active: true,
      }),
    ),
  );

async function open(state = custom()) {
  mockIPC((cmd, args) => {
    if (cmd === "watch_vata") {
      push = (next) => act(async () => args.changes.onmessage(next));
      return state;
    }
    if (cmd === "apply_vata") applied.push(args.intent);
    return null;
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await render();
  await settle();
}

const preview = () => host.querySelector(".vata-preview svg");
const chosen = () =>
  [...host.querySelectorAll(".vata-key-chosen")].map((ring) =>
    ring.getAttribute("data-key"),
  );
const button = (name) =>
  [...document.querySelectorAll("button")].find(
    (candidate) =>
      candidate.textContent === name ||
      candidate.getAttribute("aria-label") === name,
  );
const press = (name) =>
  act(async () => {
    assert.ok(button(name), name);
    assert.ok(!button(name).disabled, name);
    button(name).click();
  });
const center = (id) => {
  const rect = geometry.keys.find((key) => key.id === id).rects[0];
  return [
    rect.x + rect.w / 2 + geometry.paddingX,
    rect.y + rect.h / 2 + geometry.paddingY,
  ];
};
const pointer = (kind, [clientX, clientY], more = {}) =>
  act(async () => {
    const svg = preview();
    svg.setPointerCapture = (id) => captured.push(id);
    svg.dispatchEvent(
      new window.PointerEvent(kind, {
        bubbles: true,
        pointerId: 1,
        button: 0,
        buttons: kind === "pointerup" ? 0 : 1,
        clientX,
        clientY,
        ...more,
      }),
    );
  });
const click = async (id, more) => {
  await pointer("pointerdown", center(id), more);
  await pointer("pointerup", center(id), more);
};
const key = async (name, target = document.body, more = {}) => {
  const event = new window.KeyboardEvent("keydown", {
    key: name,
    bubbles: true,
    cancelable: true,
    ...more,
  });
  await act(async () => target.dispatchEvent(event));
  return event;
};
const bar = () => host.querySelector(".vata-key-bar");
const orange = () =>
  keys.paintKeys(
    sample,
    new Set(["w", "a", "s", "d"].map((letter) => `key.letra_${letter}`)),
    keys.keyColor(sample, "key.escape"),
  );

test("clique escolhe uma, Ctrl soma e tira, arraste escolhe várias, Esc limpa", async () => {
  await open();
  assert.equal(preview().getAttribute("role"), "group");
  assert.ok(button("Selecione teclas").disabled);
  assert.equal(button("Gravar no teclado"), undefined);

  await click("key.letra_w");
  assert.deepEqual(chosen(), ["key.letra_w"]);
  await click("key.letra_a", { ctrlKey: true });
  assert.deepEqual(chosen(), ["key.letra_w", "key.letra_a"]);
  await click("key.letra_w", { ctrlKey: true });
  assert.deepEqual(chosen(), ["key.letra_a"]);

  await pointer(
    "pointerdown",
    center("key.letra_u").map((at) => at - 4),
  );
  await pointer(
    "pointermove",
    center("key.letra_o").map((at) => at + 4),
  );
  assert.ok(host.querySelector(".vata-key-area"));
  await pointer("pointerup", center("key.letra_o"));
  assert.equal(host.querySelector(".vata-key-area"), null);
  assert.deepEqual(chosen(), ["key.letra_u", "key.letra_i", "key.letra_o"]);
  assert.match(host.textContent, /3 teclas/);

  // O primeiro Esc limpa a escolha; só o seguinte volta de tela.
  assert.equal((await key("Escape")).defaultPrevented, true);
  assert.deepEqual(chosen(), []);
  assert.equal((await key("Escape")).defaultPrevented, false);
  assert.deepEqual(applied, []);
});

test("uma soltura fora da prévia não deixa o arraste preso", async () => {
  await open();
  await pointer("pointerdown", [2, 2]);
  assert.deepEqual(captured, [1]);
  // Mesmo que a soltura se perca, voltar sem o botão apertado não escolhe nada.
  await pointer("pointermove", [400, 200], { buttons: 0 });
  await pointer("pointermove", [500, 220]);
  assert.deepEqual(chosen(), []);
  assert.equal(host.querySelector(".vata-key-area"), null);
});

test("o Esc numa amostra leva o foco à prévia", async () => {
  await open();
  await press("WASD");
  await act(async () => button("#FF2D55").focus());
  await key("Escape", button("#FF2D55"));
  assert.deepEqual(chosen(), []);
  assert.equal(document.activeElement, preview());
});

test("pelo teclado: setas andam e espaço escolhe", async () => {
  await open();
  await key("ArrowDown", preview());
  await key("ArrowRight", preview());
  assert.match(preview().getAttribute("aria-activedescendant"), /-key\.f1$/);
  assert.equal((await key(" ", preview())).defaultPrevented, true);
  assert.deepEqual(chosen(), ["key.f1"]);
  const f1 = document.getElementById(
    preview().getAttribute("aria-activedescendant"),
  );
  assert.equal(f1.getAttribute("aria-checked"), "true");
  assert.equal(f1.getAttribute("aria-label"), "F1");
});

test("as cores ficam só na prévia até uma única gravação", async () => {
  await open();
  await press("WASD");
  assert.equal(button("WASD").getAttribute("aria-pressed"), "true");
  assert.match(host.textContent, /4 teclas/);
  await press("#FF2D55");
  assert.match(bar().textContent, /4 por gravar/);
  assert.deepEqual(applied, []);

  await press("Desfazer");
  assert.equal(button("Gravar no teclado"), undefined);
  await press("#FF2D55");
  await press("Descartar");
  assert.equal(button("Gravar no teclado"), undefined);

  await press("#FF2D55");
  await key("z", document.body, { ctrlKey: true });
  assert.equal(button("Gravar no teclado"), undefined);

  await press("#FF2D55");
  await press("Gravar no teclado");
  assert.deepEqual(applied, [{ kind: "keys", colors: orange() }]);

  const saving = custom();
  saving.write.access = null;
  saving.write.pending = applied[0];
  await push(saving);
  assert.match(bar().textContent, /Gravando no teclado…/);
  assert.doesNotMatch(host.textContent, /Aplicando…/);
  for (const name of ["Todas", "Desfazer", "Descartar", "Gravar no teclado"])
    assert.ok(button(name).disabled, name);
  await click("key.letra_q");
  assert.equal(chosen().length, 4);
  // Parada, mas ainda a mesma prévia: não perde o foco nem encolhe.
  assert.equal(preview().getAttribute("role"), "group");
  assert.equal(preview().getAttribute("aria-disabled"), "true");

  const saved = custom(orange());
  saved.write.last = { kind: "confirmed", intent: applied[0] };
  await push(saved);
  assert.match(bar().textContent, /Cores gravadas/);
  assert.equal(button("Descartar"), undefined);
});

test("uma releitura não perde a escolha nem as cores por gravar", async () => {
  await open();
  await press("WASD");
  await press("#FF2D55");
  const rereading = custom();
  rereading.read = { kind: "reading" };
  const painted = preview().innerHTML;
  await push(rereading);
  assert.equal(chosen().length, 4);
  // REF-086: tudo continua à vista e editável; só a gravação espera.
  assert.equal(preview().innerHTML, painted);
  assert.match(bar().textContent, /4 por gravar/);
  assert.equal(
    button("Gravar no teclado").getAttribute("aria-disabled"),
    "true",
  );
  await press("Gravar no teclado");
  await press("Todas");
  await press("WASD");
  assert.equal(button("Gravar no teclado").disabled, false);
  assert.deepEqual(applied, []);
  await push(custom());
  assert.equal(chosen().length, 4);
  assert.match(bar().textContent, /4 por gravar/);
  await press("Gravar no teclado");
  assert.deepEqual(applied, [{ kind: "keys", colors: orange() }]);
});

test("na primeira leitura, a cor por tecla espera com — e sem cor alguma", async () => {
  await open();
  const shape = host.querySelector(".vata-grid").children.length;
  await act(async () => root.unmount());
  host.remove();
  const waiting = custom();
  waiting.read = { kind: "reading" };
  waiting.write.access = null;
  await open(waiting);
  assert.equal(host.querySelector(".vata-grid").children.length, shape);
  assert.equal(host.querySelector(".vata-hex").textContent, "—");
  assert.equal(host.querySelector(".vata-used-color"), null);
  assert.doesNotMatch(host.textContent, /Indisponível|Selecione teclas/);
  assert.equal(preview().getAttribute("role"), "img");
  for (const control of bar().querySelectorAll("button"))
    assert.ok(control.disabled);
  await push(custom());
  assert.match(host.textContent, /Selecione teclas/);
  assert.equal(button("WASD").disabled, false);
});

test("sem confirmação, a escolha volta depois de reconectar", async () => {
  await open();
  await press("WASD");
  await press("#FF2D55");
  const failed = custom();
  failed.read = { kind: "quarantined" };
  failed.write.access = null;
  failed.write.last = {
    kind: "unconfirmed",
    intent: { kind: "keys", colors: orange() },
    fault: "readback",
  };
  await push(failed);
  assert.equal(bar(), null);
  assert.match(host.textContent, /Reconecte o teclado/);
  await push(custom());
  assert.match(bar().textContent, /O teclado não confirmou\./);
  await press("Tentar de novo");
  assert.deepEqual(applied, [{ kind: "keys", colors: orange() }]);
});

test("o menu apaga as escolhidas e traz as cores originais", async () => {
  const state = custom(orange());
  state.write.originalKeys = sample;
  await open(state);
  await press("Opções das cores");
  assert.ok(button("Apagar teclas selecionadas").disabled);
  await press("Restaurar cores originais");
  assert.match(bar().textContent, /4 por gravar/);
  await press("Gravar no teclado");
  assert.deepEqual(applied, [{ kind: "keys", colors: sample }]);

  await click("key.space");
  await press("Opções das cores");
  await press("Apagar teclas selecionadas");
  assert.match(bar().textContent, /5 por gravar/);
  assert.match(host.textContent, /Sem luz/);
  const space = host.querySelector('[id$="key.space"]');
  assert.equal(space.getAttribute("data-lit"), "false");
  assert.equal(space.getAttribute("aria-label"), "Espaço");
});

test("cores diferentes aparecem como Várias e a mesma cor pode ser aplicada", async () => {
  await open();
  await press("Todas");
  await press("Várias");
  const dialog = document.querySelector("dialog");
  assert.match(dialog.textContent, /Cor de 106 teclas/);
  await press("Aplicar cor");
  const first = keys.keyColor(sample, "key.escape");
  assert.match(host.textContent, new RegExp(`#${first}`, "i"));
  assert.equal(host.querySelectorAll(".vata-used-color").length, 1);
});

test("sem as cores lidas ou sem gravação, nada é editável", async () => {
  await open(custom(null));
  assert.match(host.textContent, /Iluminação por tecla/);
  assert.equal(bar(), null);
  assert.equal(preview().getAttribute("role"), "img");
  const readOnly = custom();
  readOnly.write = { ...readOnly.write, enabled: false, access: null };
  await push(readOnly);
  assert.equal(bar(), null);
  assert.equal(preview().getAttribute("role"), "img");
  assert.ok(button("Selecione teclas").disabled);
  assert.equal(host.querySelector("figure").dataset.emission, "keys");
});

test("na demonstração, gravar não envia nada ao teclado", async () => {
  demo = true;
  await open();
  await press("Spectrum");
  await act(async () =>
    [...host.querySelectorAll('[role="option"]')]
      .find((option) => option.textContent === "Customizável")
      .click(),
  );
  await press("Setas");
  await press("#008CFF");
  assert.match(bar().textContent, /4 por gravar/);
  await press("Gravar no teclado");
  assert.equal(button("Gravar no teclado"), undefined);
  await act(async () => host.querySelector('[role="switch"]').click());
  assert.ok(button("Setas").disabled);
  assert.doesNotMatch(host.textContent, /Iluminação por tecla/);
  assert.deepEqual(applied, []);
});
