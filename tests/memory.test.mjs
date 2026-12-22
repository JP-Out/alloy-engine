import { test } from "node:test";
import assert from "node:assert/strict";
import {
  canChangeMemory,
  firmwareText,
  indeterminateText,
  memoryAlerts,
  memoryReadable,
  pendingSetting,
  recordFailureText,
  saveBlockText,
  saveOutcome,
} from "../src/features/astro/equalizer/memory-state.ts";
import {
  failureText,
  physicalAllowed,
  physicalSafetyText,
} from "../src/features/astro/safety-state.ts";

const snapshot = (fields = {}) => ({
  availability: "available",
  memory: null,
  revision: 4,
  writable: true,
  savable: true,
  saveBlock: null,
  savePending: null,
  recovery: null,
  recordFailure: null,
  firmwareUnvalidated: false,
  physicalSafety: { state: "ready" },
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

test("pending native settings show the app names and both values", () => {
  const t = (text) => text;
  assert.deepEqual(
    pendingSetting({ setting: "sidetone", active: 100, saved: 0 }, t),
    {
      label: "Retorno de voz",
      detail: "Será gravado · agora 100% · gravado 0%",
    },
  );
  assert.equal(
    pendingSetting({ setting: "noise_gate", active: 1, saved: 3 }, t).detail,
    "Será gravado · agora Noturno · gravado Torneio",
  );
  // Unknown units stay raw instead of claiming a percentage.
  assert.equal(
    pendingSetting({ setting: "mic_eq", active: 2, saved: 0 }, t).detail,
    "Será gravado · agora 2 · gravado 0",
  );
});

test("a save ends confirmed, blocked, aborted before sending or indeterminate", () => {
  assert.equal(saveOutcome(snapshot()), "confirmed");
  assert.equal(
    saveOutcome(snapshot({ saveBlock: "native_unread" })),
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
  assert.ok(saveBlockText.native_unread.includes("Nada foi gravado"));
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

test("the shared physical safety closes memory changes and names the cause", () => {
  assert.equal(canChangeMemory(snapshot()), true);
  for (const physicalSafety of [
    { state: "preparing" },
    { state: "failed", reason: "storage" },
    { state: "in_use", owner: "development" },
  ]) {
    assert.equal(canChangeMemory(snapshot({ physicalSafety })), false);
    assert.equal(physicalAllowed(physicalSafety), false);
    assert.ok(physicalSafetyText(physicalSafety).length > 0);
  }
  assert.equal(physicalAllowed({ state: "not_required" }), true);
  assert.deepEqual(physicalSafetyText({ state: "ready" }), []);
  assert.equal(
    physicalSafetyText({ state: "in_use", owner: "development" })[0],
    "Em uso pelo Alloy Engine Dev.",
  );
  assert.equal(
    physicalSafetyText({ state: "in_use", owner: "stable" })[0],
    "Em uso pelo Alloy Engine.",
  );
  const failed = physicalSafetyText({
    state: "failed",
    reason: "import_conflict",
  });
  assert.equal(failed[1], failureText.import_conflict);
  // No personal path reaches the interface.
  for (const text of Object.values(failureText)) {
    assert.doesNotMatch(text, /\/(home|run)\//);
  }
  assert.ok(saveBlockText.pending_record.includes("Nada foi gravado"));
});

test("Ler memória is disabled only for a denial already known", () => {
  const device = (access, connection = "connected") => ({ access, connection });
  // Unknown or permitted access: the attempt and its recovery stay available.
  for (const access of ["unknown", "permitted_by_metadata", "missing"])
    assert.equal(memoryReadable(device(access), false), true);
  assert.equal(memoryReadable(device("permission_denied"), false), false);
  // A new ACL changes the access: the remounted panel can read again.
  assert.equal(memoryReadable(device("permitted_by_metadata"), false), true);
  assert.equal(memoryReadable(device("simulated"), true), true);
  assert.equal(
    memoryReadable(device("permitted_by_metadata", "disconnected"), false),
    false,
  );
  assert.equal(memoryReadable(undefined, false), false);
});

test("an unvalidated firmware has its own reason and closes the changes", () => {
  assert.match(firmwareText, /^Firmware não validado/);
  // The backend clears `writable` with the reason; the panel never reopens it.
  assert.equal(
    canChangeMemory(snapshot({ writable: false, firmwareUnvalidated: true })),
    false,
  );
});
