import assert from "node:assert/strict";
import { test } from "node:test";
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
