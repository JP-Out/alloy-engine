// REF-043: a tecla pressionada acende na prévia, esmaece e some, com eventos
// locais da janela. Roda em processo próprio (veja o script `test`).
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, mock, test } from "node:test";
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

let server,
  VataLighting,
  VataSettings,
  KeyboardPreview,
  GEOMETRIES,
  VATA_GEOMETRY,
  LocaleContext,
  pressedKeyId;
before(async () => {
  server = await createAppServer();
  const load = (path) => server.ssrLoadModule(path);
  ({ VataLighting } = await load("/src/features/vata/page.tsx"));
  ({ VataSettings } = await load("/src/features/vata/settings.tsx"));
  ({ KeyboardPreview } = await load("/src/features/vata/preview.tsx"));
  ({ pressedKeyId } = await load("/src/features/vata/pressed-keys.ts"));
  ({ KEYBOARD_GEOMETRIES: GEOMETRIES, VATA_KEYBOARD_GEOMETRY: VATA_GEOMETRY } =
    await load("/src/lib/contracts.ts"));
  ({ LocaleContext } = await load("/src/lib/i18n.ts"));
});
after(async () => {
  await server?.close();
  window.close();
});

let host, root;
beforeEach(() => {
  mockIPC(() => null);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  mock.timers.reset();
  host.remove();
  clearMocks();
});

const render = (element, locale = "pt-BR") =>
  act(async () =>
    root.render(
      createElement(LocaleContext.Provider, { value: locale }, element),
    ),
  );
const preview = (geometry, props) =>
  createElement(KeyboardPreview, {
    geometry,
    emission: { kind: "off" },
    layoutName: geometry.id,
    highlight: true,
    ...props,
  });
const geometryOf = (id) => GEOMETRIES.find((geometry) => geometry.id === id);
const clock = () => mock.timers.enable({ apis: ["setTimeout"] });
// Um milissegundo por vez: num salto só, o relógio simulado conta o segundo
// temporizador a partir do fim do salto.
const wait = (ms) =>
  act(async () => {
    for (let elapsed = 0; elapsed < ms; elapsed += 1) mock.timers.tick(1);
  });
async function press(code, { target = document.body, ...init } = {}) {
  const event = new window.KeyboardEvent("keydown", {
    code,
    bubbles: true,
    cancelable: true,
    ...init,
  });
  await act(async () => target.dispatchEvent(event));
  return event;
}
/** Teclas destacadas, como `id:fase`. */
const lit = () =>
  [...host.querySelectorAll(".vata-key-pressed")].map(
    (key) => `${key.dataset.key.slice(4)}:${key.dataset.phase}`,
  );

/** Todos os `code` de um teclado comum (UI Events), na ordem das linhas. */
const CODES = [
  ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("").map((key) => `Key${key}`),
  ...Array.from({ length: 10 }, (_, n) => [`Digit${n}`, `Numpad${n}`]).flat(),
  ...Array.from({ length: 12 }, (_, n) => `F${n + 1}`),
  ..."Escape Backquote Minus Equal Backspace Tab BracketLeft BracketRight Enter CapsLock Semicolon Quote Backslash IntlBackslash Comma Period Slash IntlRo ShiftLeft ShiftRight ControlLeft ControlRight AltLeft AltRight MetaLeft MetaRight ContextMenu Space PrintScreen ScrollLock Pause Insert Home PageUp Delete End PageDown ArrowUp ArrowLeft ArrowDown ArrowRight NumLock NumpadDivide NumpadMultiply NumpadSubtract NumpadAdd NumpadEnter NumpadDecimal NumpadComma".split(
    " ",
  ),
];

test("nos 15 pares e no VATA, cada tecla desenhada tem um único code e só a Fn fica de fora", () => {
  assert.equal(GEOMETRIES.length, 15);
  for (const geometry of [...GEOMETRIES, VATA_GEOMETRY]) {
    const { id, keys } = geometry;
    const reached = CODES.map((code) => pressedKeyId(code, geometry)).filter(
      (key) => keys.some((item) => item.id === key),
    );
    assert.equal(new Set(reached).size, reached.length, `${id}: repetida`);
    assert.deepEqual(
      keys.map((key) => key.id).filter((key) => !reached.includes(key)),
      keys.some((key) => key.id === "key.fn") ? ["key.fn"] : [],
      id,
    );
  }
});

test("o code segue a posição física de cada layout, não a legenda americana", () => {
  const at = (layout, codes) =>
    codes.map((code) => pressedKeyId(code, { id: layout, layout }));
  const around = [
    "Backquote",
    "BracketLeft",
    "BracketRight",
    "Semicolon",
    "Quote",
    "Backslash",
    "IntlBackslash",
    "Slash",
    "IntlRo",
    "NumpadDecimal",
    "NumpadComma",
  ];
  assert.deepEqual(at("abnt2", around), [
    "key.quote",
    "key.acute",
    "key.bracket_open",
    "key.c_cedilla",
    "key.tilde",
    "key.bracket_close",
    "key.backslash",
    "key.semicolon",
    "key.slash_abnt2",
    "key.num_comma",
    "key.num_period",
  ]);
  assert.deepEqual(at("ansi", around), [
    "key.grave",
    "key.bracket_open",
    "key.bracket_close",
    "key.semicolon",
    "key.apostrophe",
    "key.backslash",
    null,
    "key.slash",
    null,
    "key.num_period",
    null,
  ]);
  assert.deepEqual(at("iso", around), [
    "key.grave",
    "key.bracket_open",
    "key.bracket_close",
    "key.semicolon",
    "key.apostrophe",
    "key.hash",
    "key.backslash",
    "key.slash",
    null,
    "key.num_period",
    null,
  ]);
  // O WebKitGTK envia os nomes antigos do Super.
  assert.deepEqual(at("abnt2", ["OSLeft", "OSRight"]), [
    "key.super_left",
    "key.super_right",
  ]);
  for (const code of ["", "Unidentified", "AudioVolumeUp", "constructor"]) {
    assert.equal(pressedKeyId(code, VATA_GEOMETRY), null, code);
  }
});

test("acende por 2,0 s, esmaece por 600 ms e some, nos 15 pares", async () => {
  clock();
  for (const geometry of GEOMETRIES) {
    await render(preview(geometry));
    await press("Enter");
    assert.deepEqual(lit(), ["enter:lit"], geometry.id);
    const outline = host.querySelector(".vata-key-pressed").getAttribute("d");
    assert.ok(
      [...host.querySelectorAll(".vata-key-cap")].some(
        (cap) => cap.getAttribute("d") === outline,
      ),
      "o destaque cobre a tecla desenhada",
    );
    await wait(1999);
    assert.deepEqual(lit(), ["enter:lit"]);
    await wait(1);
    assert.deepEqual(lit(), ["enter:fading"]);
    await wait(599);
    assert.deepEqual(lit(), ["enter:fading"]);
    await wait(1);
    assert.deepEqual(lit(), []);
  }
});

test("pressionar de novo recomeça a contagem, sem afetar as outras teclas", async () => {
  clock();
  await render(preview(geometryOf("abnt2-full-size")));
  await press("KeyA");
  await wait(1000);
  await press("Semicolon");
  await wait(1300);
  assert.deepEqual(lit(), ["letra_a:fading", "c_cedilla:lit"]);
  await press("KeyA");
  assert.deepEqual(lit(), ["letra_a:lit", "c_cedilla:lit"]);
  await wait(1300);
  assert.deepEqual(lit(), ["letra_a:lit"]);
  // Tecla mantida: a repetição do sistema a conserva acesa.
  await press("KeyA", { repeat: true });
  await wait(1900);
  assert.deepEqual(lit(), ["letra_a:lit"]);
  await wait(700);
  assert.deepEqual(lit(), []);
});

test("uma tecla sem par no desenho não acende nada", async () => {
  clock();
  await render(preview(geometryOf("abnt2-65")));
  for (const code of ["F5", "IntlRo", "Numpad1", "Backquote", "MediaStop"]) {
    await press(code);
  }
  assert.deepEqual(lit(), []);
  await press("Escape");
  assert.deepEqual(lit(), ["escape:lit"]);
});

test("não consome o evento, vê teclas retidas por um controle e ignora campos de texto", async () => {
  clock();
  await render(preview(geometryOf("abnt2-full-size")));
  for (const code of ["Escape", "Tab", "KeyR", "Space"]) {
    const event = await press(code, { ctrlKey: code === "KeyR" });
    assert.equal(event.defaultPrevented, false, code);
  }
  assert.deepEqual(lit(), [
    "escape:lit",
    "tab:lit",
    "letra_r:lit",
    "space:lit",
  ]);
  await wait(2600);

  const field = (tag, type) => {
    const element = document.createElement(tag);
    if (type) element.type = type;
    element.addEventListener("keydown", (event) => event.stopPropagation());
    host.append(element);
    return element;
  };
  for (const target of [
    field("input"),
    field("input", "password"),
    field("input", "number"),
    field("textarea"),
  ]) {
    await press("KeyA", { target });
    assert.deepEqual(lit(), [], target.outerHTML);
  }
  await press("ArrowRight", { target: field("input", "range") });
  assert.deepEqual(lit(), ["arrow_right:lit"]);
});

test("desligar tira o destaque e os ouvintes; ligar de novo começa limpo", async () => {
  clock();
  const geometry = geometryOf("abnt2-full-size");
  const listeners = mock.method(window, "addEventListener");
  await render(preview(geometry, { highlight: false }));
  assert.equal(
    listeners.mock.calls.filter(({ arguments: [type] }) => type === "keydown")
      .length,
    0,
    "desligado, nem escuta o teclado",
  );
  await press("KeyA");
  assert.deepEqual(lit(), []);
  await render(preview(geometry));
  await press("KeyA");
  assert.deepEqual(lit(), ["letra_a:lit"]);
  await render(preview(geometry, { highlight: false }));
  assert.deepEqual(lit(), []);
  await press("KeyB");
  await render(preview(geometry));
  assert.deepEqual(lit(), []);
  // Trocar o desenho com uma tecla acesa também recomeça.
  await press("Semicolon");
  await render(preview(geometryOf("ansi-tkl")));
  assert.deepEqual(lit(), []);
  listeners.mock.restore();
});

test("na Iluminação do VATA, o ponto e o zero largo do bloco numérico acendem", async () => {
  await render(
    createElement(VataLighting, {
      device: vata,
      heading: { current: null },
      demo: false,
      active: true,
      preferences: {
        id: vata.id,
        scope: "model",
        customName: null,
        lastAccess: null,
        battery: { mode: "global" },
        keyboard: { mode: "global" },
        highlightKeys: true,
      },
    }),
  );
  await settle();
  // `NumpadComma` é a posição que só o ABNT2 genérico tem.
  await press("NumpadComma");
  assert.deepEqual(lit(), []);
  await press("NumpadDecimal");
  await press("Numpad0");
  assert.deepEqual(lit().sort(), ["num_0:lit", "num_period:lit"]);
});

test("na Iluminação, depende da preferência, da conexão e da tela visível", async () => {
  const preferences = {
    id: vata.id,
    scope: "model",
    customName: null,
    lastAccess: null,
    battery: { mode: "global" },
    keyboard: { mode: "custom", layout: "iso", format: "tkl" },
    highlightKeys: true,
  };
  const page = (props) =>
    createElement(VataLighting, {
      device: vata,
      heading: { current: null },
      demo: false,
      active: true,
      preferences,
      ...props,
    });
  for (const [props, expected] of [
    [{}, ["hash:lit"]],
    [{ active: false }, []],
    [{ device: { ...vata, connection: "disconnected" } }, []],
    [{ preferences: { ...preferences, highlightKeys: false } }, []],
    [{ preferences: undefined }, []],
  ]) {
    await render(page(props));
    await settle();
    await press("Backslash");
    assert.deepEqual(lit(), expected, JSON.stringify(props));
  }
});

for (const [locale, label] of [
  ["pt-BR", "Destacar teclas pressionadas"],
  ["en", "Highlight pressed keys"],
]) {
  test(`a opção fica nas Preferências do teclado, desligada por padrão (${locale})`, async () => {
    const sent = [];
    const settings = (props) =>
      createElement(VataSettings, {
        device: vata,
        heading: { current: null },
        originalName: vata.displayName,
        preferencesBusy: false,
        preferencesError: null,
        onPersonalize: async () => true,
        onKeyboard: async () => true,
        onHighlightKeys: async (enabled) => sent.push(enabled),
        ...props,
      });
    const toggle = () => host.querySelector('[role="switch"]');
    await render(settings(), locale);
    await settle();
    assert.equal(
      host.querySelector(`label[for="${toggle().id}"]`).textContent,
      label,
    );
    assert.equal(toggle().getAttribute("aria-checked"), "false");
    await act(async () => toggle().click());
    await render(
      settings({
        preferences: {
          id: vata.id,
          scope: "unit",
          customName: null,
          lastAccess: null,
          battery: { mode: "global" },
          keyboard: { mode: "global" },
          highlightKeys: true,
        },
      }),
      locale,
    );
    assert.equal(toggle().getAttribute("aria-checked"), "true");
    await act(async () => toggle().click());
    assert.deepEqual(sent, [true, false]);
    await render(settings({ preferencesBusy: true }), locale);
    await act(async () => toggle().click());
    assert.equal(sent.length, 2, "ocupado, não envia");
    await render(
      settings({ device: { ...vata, persistentIdentity: false } }),
      locale,
    );
    assert.equal(toggle().disabled, true, "sem dono da preferência");
  });
}
