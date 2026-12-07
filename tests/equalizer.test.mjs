import { test } from "node:test";
import assert from "node:assert/strict";
import {
  EqualizerLibrary,
  bandValue,
  curveLimit,
  frequencyPosition,
  plotFrequency,
} from "../src/features/astro/equalizer/model.ts";
import { allowsView } from "../src/features/navigation/routes.ts";

const preset = {
  id: "custom",
  origin: "custom",
  name: "Test",
  schemaVersion: 1,
  revision: 3,
  bands: [0, 1, 2, 3, 4].map((i) => ({
    index: i + 1,
    kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
    gainDb: 0,
    frequencyHz: 500,
    bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
  })),
};
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("EQ route is available only for the ASTRO and band edits retain original Q12", () => {
  assert.equal(allowsView("astro_a50_gen4_pc_xbox", "equalizer"), true);
  assert.equal(allowsView("redragon_vata_pro_abnt2", "equalizer"), false);
  assert.equal(bandValue("bandwidthRaw", "1,70", preset.bands[1]), 6963);
  assert.equal(bandValue("bandwidthRaw", "0,10", preset.bands[1]), 409);
  assert.equal(bandValue("bandwidthRaw", "1,72", preset.bands[1]), null);
  assert.equal(bandValue("bandwidthRaw", "2", preset.bands[0]), null);
  assert.equal(bandValue("frequencyHz", "79", preset.bands[1]), null);
  assert.equal(bandValue("gainDb", "7.2", preset.bands[1]), null);
  assert.equal(plotFrequency(frequencyPosition(2753)), 2753);
  assert.equal(plotFrequency(0), 80);
  assert.equal(plotFrequency(1), 15000);
  assert.equal(curveLimit([{ calculatedGainDb: -12.5 }]), 18);
});

test("gestures stay local, saves serialize by revision and use the last completed edit", async () => {
  const pending = [];
  const library = new EqualizerLibrary({
    list: async () => [preset],
    edit: (request) =>
      new Promise((resolve) => pending.push({ request, resolve })),
  });
  await library.load();
  library.previewBand(preset.id, 0, { gainDb: 1 });
  library.previewBand(preset.id, 0, { gainDb: 2 });
  assert.equal(pending.length, 0);
  library.finish(preset.id);
  assert.equal(pending[0].request.bands[0].gainDb, 2);
  assert.equal(pending[0].request.preset.expectedRevision, 3);
  for (const gainDb of [3, 4, 5]) {
    library.previewBand(preset.id, 0, { gainDb });
    library.finish(preset.id);
  }
  assert.equal(pending.length, 1);
  pending[0].resolve({
    ...preset,
    revision: 4,
    bands: pending[0].request.bands,
  });
  await settled();
  assert.equal(pending[1].request.bands[0].gainDb, 5);
  assert.equal(pending[1].request.preset.expectedRevision, 4);
  pending[1].resolve({
    ...preset,
    revision: 5,
    bands: pending[1].request.bands,
  });
  await settled();
  library.setMode("advanced");
  assert.equal(library.get(preset.id).draft[0].gainDb, 5);
  library.previewBand(preset.id, 0, { gainDb: -7 });
  library.cancelGesture(preset.id);
  assert.equal(library.get(preset.id).draft[0].gainDb, 5);
});

test("failed revisions preserve the draft and retry requires the latest confirmed version", async () => {
  let latest = preset;
  const writes = [];
  const library = new EqualizerLibrary({
    list: async () => [latest],
    edit: async (request) => {
      writes.push(request);
      if (writes.length === 1) throw { code: "stale_revision" };
      return { ...latest, revision: 7, bands: request.bands };
    },
  });
  await library.load();
  library.previewBand(preset.id, 0, { gainDb: 2 });
  library.finish(preset.id);
  await settled();
  latest = { ...preset, revision: 6, name: "External rename" };
  assert.equal(library.get(preset.id).error, "conflict");
  assert.equal(library.get(preset.id).draft[0].gainDb, 2);
  await library.retry(preset.id);
  assert.equal(writes[1].preset.expectedRevision, 6);
  assert.equal(library.get(preset.id).preset.name, latest.name);
  assert.equal(library.get(preset.id).error, null);
});

test("factory drafts persist between selections and restoration does not write", async () => {
  const factory = { ...preset, id: "factory", origin: "factory", revision: 0 };
  const library = new EqualizerLibrary({
    list: async () => [factory, preset],
    edit: () => assert.fail("factory presets must stay immutable"),
  });
  await library.load();
  library.previewBand(factory.id, 0, { gainDb: 5 });
  library.finish(factory.id);
  library.select(preset.id);
  library.setMode("advanced");
  library.select(factory.id);
  assert.equal(library.get(factory.id).draft[0].gainDb, 5);
  library.restore(factory.id);
  assert.equal(library.get(factory.id).draft[0].gainDb, 0);
  library.undo(factory.id);
  assert.equal(library.get(factory.id).draft[0].gainDb, 5);
});
