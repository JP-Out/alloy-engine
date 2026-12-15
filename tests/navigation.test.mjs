import assert from "node:assert/strict";
import { test } from "node:test";
import { escapeReturns } from "../src/features/navigation/escape.ts";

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
