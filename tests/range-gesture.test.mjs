import assert from "node:assert/strict";
import { test } from "node:test";
import { createRangeGesture } from "../src/lib/range-gesture.ts";

function setup() {
  const releases = new EventTarget();
  const gesture = createRangeGesture(() => releases);
  const release = (type, pointerId) =>
    releases.dispatchEvent(Object.assign(new Event(type), { pointerId }));
  return { gesture, release };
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
    prevented: false,
    preventDefault() {
      this.prevented = true;
    },
    ...overrides,
  };
}

test("o arraste descartado só termina na soltura do mesmo ponteiro", () => {
  const { gesture, release } = setup();
  assert.equal(gesture.down({ pointerId: 1 }), false);
  const event = escape();
  assert.equal(
    gesture.escape(event, () => true),
    true,
  );
  assert.equal(event.prevented, true);
  assert.equal(gesture.ignoring, true);
  // Um segundo ponteiro e teclas alheias não encerram o gesto.
  assert.equal(gesture.down({ pointerId: 2 }), true);
  release("pointerup", 2);
  assert.equal(gesture.up({ key: "Shift" }), true);
  assert.equal(gesture.ignoring, true);
  release("pointercancel", 3);
  assert.equal(gesture.ignoring, true);
  release("pointerup", 1);
  assert.equal(gesture.ignoring, false);
  // Um arraste novo é normal.
  assert.equal(gesture.down({ pointerId: 4 }), false);
  release("pointercancel", 4);
  assert.equal(gesture.ignoring, false);
});

test("as teclas mantidas no Esc são ignoradas até cada soltura", () => {
  const { gesture } = setup();
  gesture.down({ key: "ArrowRight" });
  gesture.down({ key: "ArrowUp" });
  gesture.down({ key: "ArrowRight", repeat: true });
  assert.equal(
    gesture.escape(escape(), () => true),
    true,
  );
  assert.equal(gesture.up({ key: "ArrowUp" }), true);
  assert.equal(gesture.ignoring, true, "ArrowRight continua mantida");
  assert.equal(gesture.down({ key: "ArrowRight", repeat: true }), true);
  assert.equal(gesture.up({ key: "Shift" }), true);
  assert.equal(gesture.up({ key: "ArrowRight" }), true);
  assert.equal(gesture.ignoring, false);
  assert.equal(gesture.down({ key: "ArrowLeft" }), false);
  assert.equal(gesture.up({ key: "ArrowLeft" }), false);
});

test("só o Esc simples com ajuste a descartar é consumido", () => {
  const { gesture } = setup();
  gesture.down({ pointerId: 1 });
  for (const overrides of [
    { shiftKey: true },
    { altKey: true },
    { ctrlKey: true },
    { metaKey: true },
    { repeat: true },
    { isComposing: true },
    { nativeEvent: { isComposing: true } },
    { defaultPrevented: true },
    { key: "Enter" },
  ]) {
    let asked = false;
    const event = escape(overrides);
    assert.equal(
      gesture.escape(event, () => {
        asked = true;
        return true;
      }),
      false,
      JSON.stringify(overrides),
    );
    assert.equal(asked, false, "o ajuste é preservado");
    assert.equal(event.prevented, false);
    assert.equal(gesture.ignoring, false);
  }
  const idle = escape();
  assert.equal(
    gesture.escape(idle, () => false),
    false,
  );
  assert.equal(idle.prevented, false, "sem ajuste, o Esc segue adiante");
});

test("sem ponteiro nem tecla mantidos, o Esc descarta e encerra o gesto", () => {
  const { gesture } = setup();
  assert.equal(
    gesture.escape(escape(), () => true),
    true,
  );
  assert.equal(gesture.ignoring, false);
});

test("perder o foco libera as teclas, mas não o ponteiro descartado", () => {
  const { gesture, release } = setup();
  gesture.down({ key: "ArrowRight" });
  gesture.escape(escape(), () => true);
  assert.equal(gesture.ignoring, true);
  gesture.blur();
  assert.equal(gesture.ignoring, false, "as solturas não chegam mais");
  assert.equal(gesture.up({ key: "ArrowRight" }), false);

  gesture.down({ pointerId: 7 });
  gesture.down({ key: "ArrowLeft" });
  gesture.escape(escape(), () => true);
  gesture.blur();
  assert.equal(gesture.ignoring, true, "o arraste continua descartado");
  release("pointerup", 8);
  assert.equal(gesture.ignoring, true);
  release("pointerup", 7);
  assert.equal(gesture.ignoring, false);
});
