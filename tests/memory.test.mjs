import { test } from "node:test";
import assert from "node:assert/strict";
import {
  canChangeMemory,
  confirmAllowed,
  indeterminateText,
  memoryAlerts,
  recordFailureText,
  saveBlockText,
  saveOutcome,
} from "../src/features/astro/equalizer/memory-state.ts";

const snapshot = (fields = {}) => ({
  availability: "available",
  memory: null,
  revision: 4,
  writable: true,
  savable: true,
  saveBlock: null,
  renameableSlots: [],
  recovery: null,
  recordFailure: null,
  ...fields,
});

const recovery = (fields = {}) => ({
  canRestore: false,
  interrupted: true,
  confirmedWrites: 0,
  pendingWrite: true,
  persistent: false,
  ...fields,
});

test("the save confirmation requires accepting the residual risks", () => {
  assert.equal(confirmAllowed("save", false), false);
  assert.equal(confirmAllowed("save", true), true);
  assert.equal(confirmAllowed("activate", false), true);
});

test("a save ends confirmed, blocked, aborted before sending or indeterminate", () => {
  assert.equal(saveOutcome(snapshot()), "confirmed");
  assert.equal(
    saveOutcome(snapshot({ saveBlock: "active_slot_changed" })),
    "blocked",
  );
  // A failure without a persistent recovery never transmitted SAVE_VALUES.
  assert.equal(
    saveOutcome(snapshot({ availability: "stale", memory: null })),
    "aborted",
  );
  assert.equal(
    saveOutcome(
      snapshot({
        availability: "communication_failure",
        recovery: recovery({ persistent: true }),
      }),
    ),
    "indeterminate",
  );
  assert.ok(saveBlockText.active_slot_changed.includes("Nada foi gravado"));
});

test("record failures and indeterminate saves stay visible as alerts", () => {
  assert.deepEqual(memoryAlerts(null), []);
  assert.deepEqual(memoryAlerts(snapshot()), []);
  assert.deepEqual(memoryAlerts(snapshot({ recordFailure: "abort" })), [
    recordFailureText.abort,
  ]);
  assert.deepEqual(
    memoryAlerts(
      snapshot({
        recordFailure: "outcome",
        recovery: recovery({ persistent: true }),
      }),
    ),
    [recordFailureText.outcome, indeterminateText],
  );
  for (const kind of ["backup", "abort"])
    assert.match(recordFailureText[kind], /Nenhum comando foi enviado/);
});

test("interrupted operations and unrecorded outcomes block physical changes", () => {
  assert.equal(canChangeMemory(snapshot()), true);
  assert.equal(canChangeMemory(snapshot({ writable: false })), false);
  assert.equal(canChangeMemory(snapshot({ recovery: recovery() })), false);
  assert.equal(
    canChangeMemory(snapshot({ recovery: recovery({ interrupted: false }) })),
    true,
  );
  assert.equal(canChangeMemory(snapshot({ recordFailure: "outcome" })), false);
  // Blocks that cannot be read or stored keep every physical change closed.
  assert.equal(
    canChangeMemory(snapshot({ recordFailure: "usb_block" })),
    false,
  );
  assert.deepEqual(memoryAlerts(snapshot({ recordFailure: "usb_block" })), [
    recordFailureText.usb_block,
  ]);
  // Nothing was sent: a later attempt remains possible.
  assert.equal(canChangeMemory(snapshot({ recordFailure: "backup" })), true);
  assert.equal(canChangeMemory(null), false);
});
