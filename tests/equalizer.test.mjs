import { test } from "node:test";
import assert from "node:assert/strict";
import {
  EqualizerLibrary,
  bandValue,
  canUndo,
  copyName,
  curveLimit,
  draggedBand,
  plotY,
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
  assert.equal(library.cancelGesture(preset.id), true);
  assert.equal(library.get(preset.id).draft[0].gainDb, 5);
  assert.equal(library.cancelGesture(preset.id), false);
});

test("cancelGesture reports a discard only when the draft values differ", async () => {
  const library = new EqualizerLibrary({
    list: async () => [preset],
    edit: () => new Promise(() => {}),
  });
  await library.load();
  assert.equal(library.cancelGesture(preset.id), false);
  // Move a band and bring it back before finishing: same values, new arrays.
  library.previewBand(preset.id, 0, { gainDb: 3 });
  library.previewBand(preset.id, 0, { gainDb: 0 });
  library.finish(preset.id);
  assert.notEqual(
    library.get(preset.id).draft,
    library.get(preset.id).completed,
  );
  assert.equal(library.cancelGesture(preset.id), false);
  library.previewBand(preset.id, 0, { gainDb: 2 });
  assert.equal(library.cancelGesture(preset.id), true);
  assert.equal(library.get(preset.id).draft[0].gainDb, 0);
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
  assert.equal(await library.retry(preset.id), false);
  assert.equal(writes.length, 1);
  assert.equal(await library.refresh(preset.id), true);
  assert.equal(await library.retry(preset.id, 6), true);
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
  // REF-029: depois de Restaurar não há o que desfazer.
  library.undo(factory.id);
  assert.equal(library.get(factory.id).draft[0].gainDb, 0);
});

test("Restaurar encerra o histórico e o Desfazer volta só com novas edições (REF-029)", async () => {
  const writes = [];
  let latest = preset;
  const library = new EqualizerLibrary({
    list: async () => [latest],
    edit: async (request) => {
      writes.push(request.bands.map((band) => band.gainDb));
      latest = {
        ...latest,
        revision: latest.revision + 1,
        bands: request.bands,
      };
      return latest;
    },
  });
  await library.load();
  assert.equal(canUndo(library.get(preset.id)), false, "sem edição");
  for (const gainDb of [3, 6]) {
    library.previewBand(preset.id, 0, { gainDb });
    library.finish(preset.id);
    await settled();
  }
  assert.equal(canUndo(library.get(preset.id)), true, "editado");
  library.restore(preset.id);
  await settled();
  const restored = library.get(preset.id);
  assert.equal(restored.draft[0].gainDb, 0);
  assert.equal(restored.completed[0].gainDb, 0);
  assert.equal(canUndo(restored), false, "o Desfazer some depois de Restaurar");
  assert.deepEqual(
    writes.at(-1),
    [0, 0, 0, 0, 0],
    "o preset salvo volta à base",
  );
  const saved = writes.length;
  library.undo(preset.id);
  await settled();
  assert.equal(library.get(preset.id).draft[0].gainDb, 0);
  assert.equal(writes.length, saved, "desfazer sem histórico não grava");

  library.previewBand(preset.id, 1, { gainDb: -4 });
  library.finish(preset.id);
  await settled();
  assert.equal(canUndo(library.get(preset.id)), true, "nova edição");
  library.undo(preset.id);
  await settled();
  const undone = library.get(preset.id);
  assert.equal(undone.draft[1].gainDb, 0, "desfaz só a nova edição");
  assert.equal(undone.draft[0].gainDb, 0, "não traz de volta o restaurado");
  assert.equal(canUndo(undone), false);
});

test("an external refresh upgrades a failed write to a conflict and approval only covers one revision", async () => {
  let latest = preset;
  const writes = [];
  const library = new EqualizerLibrary({
    list: async () => [latest],
    edit: async (request) => {
      writes.push(request);
      if (writes.length === 1) throw { code: "storage_failure" };
      if (request.preset.expectedRevision !== latest.revision)
        throw { code: "stale_revision" };
      latest = {
        ...latest,
        revision: latest.revision + 1,
        bands: request.bands,
      };
      return latest;
    },
  });
  await library.load();
  library.previewBand(preset.id, 0, { gainDb: 2 });
  library.finish(preset.id);
  await settled();
  assert.equal(library.get(preset.id).error, "failed");

  const externalBands = structuredClone(preset.bands);
  externalBands[1].gainDb = -4;
  latest = { ...preset, revision: 4, bands: externalBands };
  assert.equal(await library.refresh(preset.id), true);
  assert.equal(library.get(preset.id).error, "conflict");
  assert.equal(library.get(preset.id).completed[0].gainDb, 2);
  assert.equal(await library.retry(preset.id), false);
  assert.equal(writes.length, 1);

  latest = { ...latest, revision: 5 };
  assert.equal(await library.retry(preset.id, 4), false);
  assert.equal(writes[1].preset.expectedRevision, 4);
  assert.equal(latest.bands[1].gainDb, -4);
  assert.equal(await library.refresh(preset.id), true);
  assert.equal(await library.retry(preset.id, 4), false);
  assert.equal(writes.length, 2);
  assert.equal(await library.retry(preset.id, 5), true);
  assert.equal(latest.bands[0].gainDb, 2);
});

test("refresh keeps a live gesture and ignores a list response older than a completed save", async () => {
  let latest = preset;
  let respond;
  const library = new EqualizerLibrary({
    list: () =>
      respond === undefined
        ? Promise.resolve([latest])
        : new Promise((resolve) => {
            respond = resolve;
          }),
    edit: async (request) => ({
      ...latest,
      revision: latest.revision + 1,
      bands: request.bands,
    }),
  });
  await library.load();
  latest = { ...preset, revision: 4 };
  library.previewBand(preset.id, 0, { gainDb: 6 });
  assert.equal(await library.refresh(preset.id), true);
  assert.equal(library.get(preset.id).draft[0].gainDb, 6);
  assert.equal(library.get(preset.id).error, "conflict");
  library.finish(preset.id);
  assert.equal(await library.retry(preset.id, 4), true);
  respond = null;
  const delayed = library.refresh(preset.id);
  library.previewBand(preset.id, 0, { gainDb: 7 });
  latest = { ...preset, revision: 5 };
  library.finish(preset.id);
  await settled();
  respond([{ ...preset, revision: 5 }]);
  assert.equal(await delayed, false);
  assert.equal(library.get(preset.id).preset.revision, 6);
  assert.equal(library.get(preset.id).draft[0].gainDb, 7);
});

test("the presentation expands in either direction while drag deltas keep their original scale", () => {
  for (const sign of [1, -1]) {
    const start = { gainDb: sign * 5, frequencyHz: 500 };
    const original = curveLimit([{ calculatedGainDb: sign * 11.5 }]);
    assert.deepEqual(draggedBand(start, original, { x: 0, y: 0 }), start);
    const delta = { x: 0.1, y: -sign / 24 };
    const changed = draggedBand(start, original, delta);
    assert.equal(changed.gainDb, sign * 6);
    const response = sign * 12.5;
    const expanded = curveLimit([{ calculatedGainDb: response }]);
    assert.equal(expanded, 18);
    assert.ok(plotY(response, expanded) > 0 && plotY(response, expanded) < 100);
    assert.notEqual(plotY(response, expanded), plotY(changed.gainDb, expanded));
    assert.equal(draggedBand(start, original, delta).gainDb, changed.gainDb);
    assert.equal(
      draggedBand(start, original, { x: 3, y: -sign }).gainDb,
      sign * 7,
    );
    assert.equal(
      draggedBand(start, original, { x: 3, y: -sign }).frequencyHz,
      15000,
    );
  }
});

test("slots follow the headset, keep an edit on its way and never save presets", async () => {
  const library = new EqualizerLibrary({
    list: async () => [preset],
    edit: () => assert.fail("slot edits must not save presets"),
  });
  await library.load();
  const bands = (gainDb) =>
    preset.bands.map((band, i) => (i === 0 ? { ...band, gainDb } : band));
  const slots = (active, draft = "follow", saved = 0) =>
    [1, 2, 3].map((slot) => ({
      name: `Slot ${slot}`,
      active: bands(slot === 1 ? active : 0),
      saved: bands(slot === 1 ? saved : 0),
      draft,
    }));
  const edits = [];
  library.onSlotEdit((id, next) => edits.push([id, next[0].gainDb]));
  library.syncSlots("slot:a:1:1:", slots(0));
  const id = "slot:a:1:1:1";
  library.select(id);
  library.previewBand(id, 0, { gainDb: 6 });
  library.finish(id);
  assert.deepEqual(edits, [[id, 6]]);

  // A read taken before the write arrived does not undo the edit.
  library.syncSlots("slot:a:1:1:", slots(0, "keep"));
  assert.equal(library.get(id).draft[0].gainDb, 6);
  library.syncSlots("slot:a:1:1:", slots(6));
  assert.equal(canUndo(library.get(id)), true);
  // Restaurar volta ao banco gravado, também pelo headset.
  library.restore(id);
  assert.deepEqual(edits.at(-1), [id, 0]);

  // A change made outside Alloy shows up and ends the history.
  library.syncSlots("slot:a:1:1:", slots(-2));
  assert.equal(library.get(id).draft[0].gainDb, -2);
  assert.equal(canUndo(library.get(id)), false);
  assert.equal(edits.length, 2, "reads are not edits");

  // A new connection replaces the slots and keeps the selection.
  library.syncSlots("slot:a:2:1:", slots(1));
  assert.equal(library.snapshot().selected, "slot:a:2:1:1");
  assert.equal(library.get(id), undefined);
  library.applyToSlot("slot:a:2:1:1", bands(3));
  assert.deepEqual(edits.at(-1), ["slot:a:2:1:1", 3]);
  library.applyToSlot("custom", bands(3));
  assert.equal(library.get("custom").draft[0].gainDb, 0);
});

test("Restaurar já na referência também esvazia o histórico, sem gravar (REF-029)", async () => {
  const writes = [];
  let latest = preset;
  const library = new EqualizerLibrary({
    list: async () => [latest],
    edit: async (request) => {
      writes.push(request.bands.map((band) => band.gainDb));
      latest = {
        ...latest,
        revision: latest.revision + 1,
        bands: request.bands,
      };
      return latest;
    },
  });
  await library.load();
  for (const gainDb of [3, 0]) {
    library.previewBand(preset.id, 0, { gainDb });
    library.finish(preset.id);
    await settled();
  }
  assert.equal(canUndo(library.get(preset.id)), true, "0 → 3 → 0");
  const saved = writes.length;
  library.restore(preset.id);
  await settled();
  assert.equal(canUndo(library.get(preset.id)), false);
  assert.equal(writes.length, saved, "nada a gravar");
  library.undo(preset.id);
  await settled();
  assert.equal(library.get(preset.id).draft[0].gainDb, 0, "o 3 não volta");
  assert.equal(writes.length, saved);
});

test("Ctrl+Z só vale fora de diálogos, menus e campos de texto (REF-029)", async () => {
  const { undoShortcut } =
    await import("../src/features/astro/equalizer/undo-key.ts");
  const target = (tagName, type, layer = false, field = false) => ({
    tagName,
    type,
    closest: (selector) =>
      (selector === "[data-eq-undo]" ? field : layer) ? {} : null,
  });
  const press = (init = {}) => ({
    key: "z",
    defaultPrevented: false,
    repeat: false,
    altKey: false,
    ctrlKey: true,
    metaKey: false,
    shiftKey: false,
    target: target("BUTTON", "button"),
    ...init,
  });
  const closed = { querySelector: () => null };
  const open = { querySelector: () => ({}) };
  assert.equal(undoShortcut(press(), closed), true);
  assert.equal(undoShortcut(press({ key: "Z" }), closed), true, "Caps Lock");
  assert.equal(
    undoShortcut(press({ ctrlKey: false, metaKey: true }), closed),
    true,
  );
  assert.equal(
    undoShortcut(press({ target: target("INPUT", "range") }), closed),
    true,
  );
  assert.equal(
    undoShortcut(
      press({ target: target("INPUT", "text", false, true) }),
      closed,
    ),
    true,
    "campo numérico do editor",
  );
  for (const [init, why] of [
    [{ shiftKey: true }, "Shift"],
    [{ altKey: true }, "Alt"],
    [{ ctrlKey: false }, "sem Ctrl"],
    [{ metaKey: true }, "Ctrl e Meta juntos"],
    [{ key: "y" }, "outra tecla"],
    [{ defaultPrevented: true }, "já tratado"],
    [{ isComposing: true }, "composição"],
    [{ target: target("INPUT", "text") }, "campo de texto"],
    [{ target: target("TEXTAREA") }, "área de texto"],
    [{ target: target("BUTTON", "button", true) }, "menu aberto"],
  ])
    assert.equal(undoShortcut(press(init), closed), false, why);
  assert.equal(undoShortcut(press(), open), false, "diálogo aberto");
});

// REF-031: nome sugerido ao duplicar um preset.
test("copyName sugere Cópia de, numera as cópias seguintes e não acumula prefixo", () => {
  const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });
  const length = (text) => Array.from(graphemes.segment(text)).length;
  assert.equal(copyName("Rock", "Cópia de", ["Rock"]), "Cópia de Rock");
  assert.equal(copyName("  Rock ", "Cópia de", []), "Cópia de Rock");
  const taken = ["Rock", "Cópia de Rock", "Cópia de Rock (2)"];
  assert.equal(copyName("Rock", "Cópia de", taken), "Cópia de Rock (3)");
  // Duplicar uma cópia (de qualquer número) volta ao nome original.
  assert.equal(
    copyName("Cópia de Rock", "Cópia de", taken),
    "Cópia de Rock (3)",
  );
  assert.equal(
    copyName("Cópia de Rock (2)", "Cópia de", taken),
    "Cópia de Rock (3)",
  );
  // Comparação sem diferenciar maiúsculas, como o usuário lê a lista.
  assert.equal(
    copyName("Rock", "Cópia de", ["cópia de rock"]),
    "Cópia de Rock (2)",
  );
  // Só a numeração gerada (espaço e "(2)" ou maior) sai: um número que faz
  // parte do nome fica.
  const year = ["Rock(2024)", "Cópia de Rock(2024)"];
  assert.equal(copyName(year[0], "Cópia de", [year[0]]), year[1]);
  assert.equal(copyName(year[1], "Cópia de", year), `${year[1]} (2)`);
  assert.equal(
    copyName("Cópia de Rock (1)", "Cópia de", []),
    "Cópia de Rock (1)",
  );
  // Com espaço também: sem outra cópia da mesma série, o número é do nome.
  const spaced = ["Rock (2024)", "Cópia de Rock (2024)"];
  assert.equal(copyName(spaced[0], "Cópia de", [spaced[0]]), spaced[1]);
  assert.equal(copyName(spaced[1], "Cópia de", spaced), `${spaced[1]} (2)`);
  assert.equal(
    copyName(spaced[1], "Cópia de", [...spaced, `${spaced[1]} (2)`]),
    `${spaced[1]} (3)`,
  );
  // A série continua mesmo sem a primeira cópia, e em outro idioma começa
  // de novo.
  assert.equal(
    copyName("Cópia de Rock (2)", "Cópia de", [
      "Rock",
      "Cópia de Rock (2)",
      "Cópia de Rock (3)",
    ]),
    "Cópia de Rock (4)",
  );
  assert.equal(
    copyName("Copy of Rock (2)", "Cópia de", [
      "Copy of Rock",
      "Copy of Rock (2)",
    ]),
    "Cópia de Rock",
  );
  // O número só é tratado como sufixo de cópia quando há o prefixo.
  assert.equal(copyName("Rock (2)", "Cópia de", []), "Cópia de Rock (2)");
  // Inglês, e o prefixo do outro idioma também não acumula.
  assert.equal(copyName("Rock", "Copy of", ["Rock"]), "Copy of Rock");
  assert.equal(
    copyName("Copy of Rock", "Copy of", ["Rock", "Copy of Rock"]),
    "Copy of Rock (2)",
  );
  assert.equal(copyName("Cópia de Rock", "Copy of", []), "Copy of Rock");
  // Nome longo: corta o fim do original e respeita 64 grafemas.
  const long = "a".repeat(64);
  const first = copyName(long, "Cópia de", [long]);
  assert.equal(length(first), 64);
  assert.equal(first, `Cópia de ${"a".repeat(55)}`);
  const second = copyName(long, "Cópia de", [long, first]);
  assert.equal(second, `Cópia de ${"a".repeat(51)} (2)`);
  const emoji = "👍🏽".repeat(64);
  const wide = copyName(emoji, "Cópia de", []);
  assert.equal(length(wide), 64);
  assert.equal(wide, `Cópia de ${"👍🏽".repeat(55)}`);
  // Limite em bytes (4096, como no núcleo): um grafema com 2047 acentos
  // combinantes já ocupa 4095 bytes; a sugestão cabe e continua distinta.
  const bytes = (text) => new TextEncoder().encode(text).length;
  const heavy = `a${"\u0301".repeat(2047)}`;
  assert.equal(bytes(heavy), 4095);
  const light = copyName(`${heavy}b`, "Cópia de", []);
  assert.ok(bytes(light) <= 4096 && length(light) <= 64);
  assert.equal(light, "Cópia de");
  const again = copyName(`${heavy}b`, "Cópia de", [light]);
  assert.equal(again, "Cópia de (2)");
  assert.ok(bytes(again) <= 4096);
  // Duplicar essa sugestão (só o prefixo) não acumula o prefixo, nos dois
  // idiomas.
  assert.equal(copyName(light, "Cópia de", [light]), "Cópia de (2)");
  assert.equal(copyName("Copy of", "Copy of", ["Copy of"]), "Copy of (2)");
  assert.equal(copyName("Copy of", "Cópia de", []), "Cópia de");
  // Sequência dessas cópias: o número avança, sem "(2) (2)".
  for (const prefix of ["Cópia de", "Copy of"]) {
    const names = [prefix, `${prefix} (2)`];
    assert.equal(copyName(prefix, prefix, [prefix]), names[1]);
    assert.equal(copyName(names[1], prefix, names), `${prefix} (3)`);
    assert.equal(copyName(prefix, prefix, names), `${prefix} (3)`);
  }
  const kept = copyName(`b${heavy}`, "Copy of", []);
  assert.equal(kept, "Copy of b");
  // Um nome que é só um número: a base é o próprio número, sem prefixo
  // acumulado, nos dois idiomas.
  for (const prefix of ["Cópia de", "Copy of"]) {
    const once = copyName("(2)", prefix, ["(2)"]);
    assert.equal(once, `${prefix} (2)`);
    assert.equal(
      copyName(once, prefix, ["(2)", once]),
      `${prefix} (2) (2)`,
      `${prefix}: duplicar a cópia não repete o prefixo`,
    );
  }
  // Duplicações seguidas de um nome longo mantêm a numeração da série, com
  // a base cortada.
  const series = [long, first, second];
  const third = `Cópia de ${"a".repeat(51)} (3)`;
  assert.equal(copyName(second, "Cópia de", series), third);
  assert.equal(copyName(first, "Cópia de", series), third);
  assert.equal(copyName(long, "Cópia de", series), third);
  // O corte não deixa espaço antes do número.
  assert.equal(
    copyName(`${"b".repeat(50)} xxxx`, "Cópia de", [
      `Cópia de ${"b".repeat(50)} xxxx`,
    ]),
    `Cópia de ${"b".repeat(50)} (2)`,
  );
});
