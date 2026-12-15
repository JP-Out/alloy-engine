import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { escapeReturns } from "../src/features/navigation/escape.ts";
import {
  HISTORY_LIMIT,
  pushScreen,
  returnTo,
  startHistory,
  stepHistory,
} from "../src/features/navigation/history.ts";

function element({ tagName = "BUTTON", type, layer = false, editable } = {}) {
  return {
    tagName,
    type,
    isContentEditable: editable ?? false,
    closest: (selector) => (layer && selector.includes("dialog") ? {} : null),
  };
}

function escape(overrides = {}) {
  return {
    key: "Escape",
    defaultPrevented: false,
    repeat: false,
    isComposing: false,
    altKey: false,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
    target: element(),
    ...overrides,
  };
}

const noDialog = { querySelector: () => null };

test("Escape on a first-level view returns like the back arrow", () => {
  assert.equal(escapeReturns(escape(), noDialog), true);
  assert.equal(escapeReturns(escape({ target: null }), noDialog), true);
  for (const target of [
    element({ tagName: "H1" }),
    element({ tagName: "INPUT", type: "range" }),
    element({ tagName: "INPUT", type: "checkbox" }),
    element({ tagName: "SELECT" }),
  ]) {
    assert.equal(escapeReturns(escape({ target }), noDialog), true);
  }
});

test("Escape yields to open menus, dialogs, text fields and handled keys", () => {
  assert.equal(escapeReturns(escape({ key: "Enter" }), noDialog), false);
  assert.equal(
    escapeReturns(escape({ defaultPrevented: true }), noDialog),
    false,
  );
  assert.equal(escapeReturns(escape({ repeat: true }), noDialog), false);
  assert.equal(escapeReturns(escape({ isComposing: true }), noDialog), false);
  for (const modifier of ["altKey", "ctrlKey", "metaKey", "shiftKey"]) {
    assert.equal(escapeReturns(escape({ [modifier]: true }), noDialog), false);
  }
  assert.equal(
    escapeReturns(escape({ target: element({ layer: true }) }), noDialog),
    false,
  );
  assert.equal(escapeReturns(escape(), { querySelector: () => ({}) }), false);
  for (const target of [
    element({ tagName: "INPUT" }),
    element({ tagName: "INPUT", type: "text" }),
    element({ tagName: "INPUT", type: "search" }),
    element({ tagName: "TEXTAREA" }),
    element({ tagName: "DIV", editable: true }),
  ]) {
    assert.equal(escapeReturns(escape({ target }), noDialog), false);
  }
});

// REF-010: histórico de telas.
const home = { route: { kind: "home" }, settings: false };
const view = (id, name) => ({
  route: {
    kind: "device",
    id,
    model: "redragon_vata_pro_abnt2",
    displayName: id,
    view: name,
  },
  settings: false,
});
const lighting = view("vata-1", "lighting");
const inner = view("vata-1", "settings");
const always = () => true;
const at = (history) => history.entries[history.index];

test("a new destination drops the forward entries and repeats are not stacked", () => {
  let history = pushScreen(startHistory(home), lighting);
  history = pushScreen(history, inner);
  history = stepHistory(history, "back", inner, always).history;
  assert.equal(at(history), lighting);
  history = pushScreen(history, { ...home });
  assert.equal(history.entries.length, 3);
  assert.equal(stepHistory(history, "forward", home, always), null);
  assert.equal(pushScreen(history, home).entries.length, 3, "same screen");
});

test("returning a level reuses the previous entry and keeps the forward one", () => {
  const history = returnTo(pushScreen(startHistory(home), lighting), home);
  assert.equal(history.index, 0);
  assert.equal(stepHistory(history, "forward", home, always).screen, lighting);
  const deeper = returnTo(
    pushScreen(pushScreen(startHistory(home), lighting), inner),
    home,
  );
  assert.equal(deeper.entries.length, 4, "no previous Home: a new access");
  assert.equal(stepHistory(deeper, "back", home, always).screen, inner);
  const settings = { ...lighting, settings: true };
  const closed = returnTo(
    pushScreen(startHistory(lighting), settings),
    lighting,
  );
  assert.equal(at(closed), lighting);
  assert.equal(closed.entries.length, 2);
});

test("stepping skips screens that no longer exist and the one on display", () => {
  let history = startHistory(home);
  for (const screen of [lighting, view("gone", "lighting"), home, inner]) {
    history = pushScreen(history, screen);
  }
  const exists = ({ route }) => route.kind === "home" || route.id !== "gone";
  const back = stepHistory(history, "back", inner, exists);
  assert.equal(back.screen, home);
  const further = stepHistory(back.history, "back", home, exists);
  assert.equal(further.screen, lighting, "skips the removed device");
  assert.equal(
    stepHistory(further.history, "back", lighting, exists).screen,
    home,
  );
  // A tela exibida pode ser a Home de recuperação de uma entrada removida.
  const fallback = stepHistory(
    pushScreen(startHistory(home), view("gone", "lighting")),
    "back",
    home,
    exists,
  );
  assert.equal(fallback, null);
});

test("the history keeps a bounded number of screens", () => {
  let history = startHistory(home);
  for (let index = 0; index < HISTORY_LIMIT + 10; index += 1) {
    history = pushScreen(history, view(`d${index}`, "lighting"));
  }
  assert.equal(history.entries.length, HISTORY_LIMIT);
  assert.equal(history.index, HISTORY_LIMIT - 1);
});

// REF-011: estado guardado para a recarga.
const {
  RELOAD_KEY,
  holdScroll,
  isReload,
  parseReload,
  readAppearance,
  readReload,
  reloadKey,
} = await import("../src/features/navigation/reload.ts");

const vataRoute = {
  kind: "device",
  id: "vata-1",
  model: "redragon_vata_pro_abnt2",
  displayName: "Redragon VATA PRO",
  view: "settings",
};
const saved = {
  screen: { route: vataRoute, settings: true },
  history: {
    entries: [
      { route: { kind: "home" }, settings: false },
      { route: vataRoute, settings: false },
      { route: vataRoute, settings: true },
    ],
    index: 2,
  },
  scroll: { route: 120, settings: 340 },
  home: { id: "vata-1", scrollTop: 80 },
  equalizer: { mode: "advanced", band: 3 },
  appearance: { theme: "light", locale: "en", motion: "off" },
};
const timing = (type) => ({
  getEntriesByType: (kind) => (kind === "navigation" ? [{ type }] : []),
});
const storage = (value) => ({
  getItem: (key) => (key === RELOAD_KEY ? value : null),
});

test("a recarga restaura só o estado guardado e válido", () => {
  const text = JSON.stringify(saved);
  assert.deepEqual(readReload(storage(text), timing("reload")), saved);
  assert.equal(readReload(storage(text), timing("navigate")), null);
  assert.equal(readReload(storage(null), timing("reload")), null);
  assert.equal(isReload(undefined), false);
  assert.equal(
    isReload({
      getEntriesByType() {
        throw new Error("indisponível");
      },
    }),
    false,
  );
  const failing = {
    getItem() {
      throw new Error("bloqueado");
    },
  };
  assert.equal(readReload(failing, timing("reload")), null);
});

test("um estado inválido descarta a restauração inteira", () => {
  const variants = [
    "{",
    "null",
    {
      ...saved,
      screen: { route: { ...vataRoute, view: "equalizer" }, settings: false },
    },
    {
      ...saved,
      screen: { route: { ...vataRoute, model: "unknown" }, settings: false },
    },
    { ...saved, screen: { route: vataRoute } },
    { ...saved, history: { entries: [], index: 0 } },
    { ...saved, history: { ...saved.history, index: 3 } },
    {
      ...saved,
      history: { entries: [{ route: {}, settings: false }], index: 0 },
    },
    {
      ...saved,
      history: {
        entries: Array.from({ length: HISTORY_LIMIT + 1 }, () => saved.screen),
        index: 0,
      },
    },
  ];
  for (const value of variants) {
    const text = typeof value === "string" ? value : JSON.stringify(value);
    assert.equal(parseReload(text), null, text.slice(0, 80));
  }
  // Partes acessórias inválidas são só ignoradas.
  const partial = parseReload(
    JSON.stringify({
      ...saved,
      history: null,
      scroll: { route: -5, settings: "x" },
      home: { id: 3 },
      equalizer: { mode: "advanced", band: 5 },
      appearance: { theme: "sepia", locale: "en", motion: "off" },
    }),
  );
  assert.deepEqual(partial, {
    screen: saved.screen,
    history: null,
    scroll: { route: 0, settings: 0 },
    home: null,
    equalizer: null,
    appearance: null,
  });
});

const bootScript = readFileSync(
  new URL("../public/boot.js", import.meta.url),
  "utf8",
);

/** Roda public/boot.js num contexto isolado e devolve o <html> resultante. */
function boot(type, stored) {
  const root = { dataset: { theme: "dark" }, lang: "pt-BR" };
  runInNewContext(bootScript, {
    performance: { getEntriesByType: () => (type ? [{ type }] : []) },
    window: { sessionStorage: { getItem: () => stored } },
    document: { documentElement: root },
  });
  return {
    theme: root.dataset.theme,
    motion: root.dataset.motion,
    lang: root.lang,
  };
}

test("o script de inicialização aplica a aparência só numa recarga", () => {
  const text = JSON.stringify(saved);
  assert.deepEqual(boot("reload", text), {
    theme: "light",
    motion: "off",
    lang: "en",
  });
  const untouched = { theme: "dark", motion: undefined, lang: "pt-BR" };
  assert.deepEqual(boot("navigate", text), untouched);
  assert.deepEqual(boot(null, text), untouched);
  assert.deepEqual(boot("reload", null), untouched);
  assert.deepEqual(boot("reload", "{"), untouched);
  const odd = JSON.stringify({
    appearance: { theme: "sepia", locale: "fr", motion: 1 },
  });
  assert.deepEqual(boot("reload", odd), untouched);
  const partial = JSON.stringify({
    appearance: { theme: "light", locale: "fr", motion: "off" },
  });
  assert.deepEqual(boot("reload", partial), untouched, "só o conjunto vale");
});

function scroller(height) {
  const listeners = new Map();
  const frames = [];
  const view = {
    requestAnimationFrame: (callback) => frames.push(callback),
    cancelAnimationFrame: () => frames.splice(0),
    addEventListener: (type, listener) => listeners.set(type, listener),
    removeEventListener: (type) => listeners.delete(type),
  };
  const element = {
    isConnected: true,
    scrollHeight: height,
    clientHeight: 100,
    scrollTop: 0,
    ownerDocument: { defaultView: view },
  };
  const frame = () => frames.splice(0).forEach((callback) => callback());
  return { element, frame, listeners };
}

test("a rolagem restaurada espera o conteúdo e cede à interação", () => {
  let settled = 0;
  const onSettle = () => (settled += 1);
  const ready = scroller(1000);
  holdScroll(ready.element, 300, { onSettle });
  assert.equal(ready.element.scrollTop, 300, "conteúdo pronto: imediato");
  assert.equal(ready.listeners.size, 0);
  assert.equal(settled, 1);

  holdScroll(scroller(0).element, 0, { onSettle });
  assert.equal(settled, 2, "nada a restaurar");

  const late = scroller(100);
  holdScroll(late.element, 300, { onSettle });
  assert.equal(late.element.scrollTop, 0);
  assert.equal(settled, 2, "ainda esperando");
  late.element.scrollHeight = 1000;
  late.frame();
  assert.equal(late.element.scrollTop, 300, "aplicada quando o conteúdo chega");
  assert.equal(settled, 3);

  const touched = scroller(100);
  holdScroll(touched.element, 300, { onSettle });
  touched.listeners.get("wheel")();
  assert.equal(settled, 4, "cedida ao usuário");
  touched.element.scrollHeight = 1000;
  touched.frame();
  assert.equal(touched.element.scrollTop, 0, "o usuário rolou antes");

  const expired = scroller(100);
  holdScroll(expired.element, 300, { limit: 0, onSettle });
  expired.element.scrollHeight = 1000;
  expired.frame();
  assert.equal(expired.element.scrollTop, 0, "prazo esgotado");
  assert.equal(settled, 5);

  const cancelled = scroller(100);
  holdScroll(cancelled.element, 300, { onSettle })();
  assert.equal(cancelled.listeners.size, 0);
  assert.equal(settled, 5, "o cancelamento externo não avisa");
});

test("só o F5 sozinho e não repetido recarrega", () => {
  const key = (overrides = {}) => ({
    key: "F5",
    repeat: false,
    defaultPrevented: false,
    altKey: false,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
    ...overrides,
  });
  assert.equal(reloadKey(key()), true);
  for (const change of [
    { key: "F4" },
    { key: "r", ctrlKey: true },
    { repeat: true },
    { defaultPrevented: true },
    { altKey: true },
    { ctrlKey: true },
    { metaKey: true },
    { shiftKey: true },
  ])
    assert.equal(reloadKey(key(change)), false, JSON.stringify(change));
});

test("o script de inicialização e o App aceitam a mesma aparência", () => {
  const look = { theme: "light", locale: "en", motion: "off" };
  const cases = [
    ["reload", saved],
    // Tela inválida: o estado é descartado, mas a aparência continua valendo.
    ["reload", { ...saved, screen: { route: { kind: "x" }, settings: false } }],
    ["reload", { ...saved, history: { entries: [], index: 0 } }],
    ["reload", { appearance: look }],
    ["reload", { appearance: { ...look, locale: "fr" } }],
    ["reload", { appearance: null }],
    ["navigate", saved],
  ];
  for (const [type, value] of cases) {
    const text = JSON.stringify(value);
    const accepted = readAppearance(storage(text), timing(type));
    const painted = boot(type, text);
    const expected = accepted
      ? {
          theme: accepted.theme,
          motion: accepted.motion,
          lang: accepted.locale,
        }
      : { theme: "dark", motion: undefined, lang: "pt-BR" };
    assert.deepEqual(painted, expected, text.slice(0, 80));
  }
  assert.equal(
    readReload(storage(JSON.stringify(cases[1][1])), timing("reload")),
    null,
    "a tela inválida continua descartada",
  );
});
