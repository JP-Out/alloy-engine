// Cor por tecla do Customizável (REF-082).
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  KEYBOARD_GEOMETRIES,
  VATA_KEYBOARD_GEOMETRY as geometry,
  VATA_SAMPLE_KEYS as sample,
} from "../src/lib/contracts.ts";
import {
  changedKeys,
  colorsInUse,
  keyAt,
  keyColor,
  keyGroups,
  keysDraft,
  keysInArea,
  neighborKey,
  paintKeys,
  rebase,
  selectedColors,
  toggleKey,
  undoColors,
  withColors,
} from "../src/features/vata/keys.ts";
import {
  emissionFor,
  initialDraft,
  readingView,
  sameEmission,
  transitionMs,
  writeStatus,
  writeView,
} from "../src/features/vata/model.ts";

const wasd = new Set(["w", "a", "s", "d"].map((key) => `key.letra_${key}`));
const orange = paintKeys(sample, wasd, "ff8a00");

test("cada tecla do desenho tem a sua cor, na ordem do contrato", () => {
  assert.equal(sample.length, geometry.keys.length * 6);
  assert.equal(keyColor(sample, "key.escape"), sample.slice(0, 6));
  assert.equal(keyColor(sample, "key.num_period"), sample.slice(-6));
  assert.equal(keyColor(sample, "key.super_right"), null);
  for (const id of wasd) assert.equal(keyColor(orange, id), "ff8a00");
  assert.equal(
    keyColor(orange, "key.letra_q"),
    keyColor(sample, "key.letra_q"),
  );
  assert.equal(changedKeys(sample, orange), 4);
  // Uma tecla que o VATA não tem não altera nada.
  assert.equal(
    paintKeys(sample, new Set(["key.super_right"]), "ff8a00"),
    sample,
  );
});

test("os grupos cobrem as teclas pedidas em cada layout", () => {
  const sizes = Object.fromEntries(
    keyGroups(geometry).map(({ label, ids }) => [label, ids.size]),
  );
  assert.deepEqual(sizes, {
    Todas: 106,
    Letras: 27,
    Números: 10,
    WASD: 4,
    Setas: 4,
    "F1–F12": 12,
    Numérico: 17,
  });
  for (const other of KEYBOARD_GEOMETRIES)
    for (const { ids } of keyGroups(other))
      for (const id of ids) assert.notEqual(keyColor(sample, id), null);
  const tkl = KEYBOARD_GEOMETRIES.find(({ id }) => id === "abnt2-tkl");
  assert.ok(!keyGroups(tkl).some(({ label }) => label === "Numérico"));
});

test("clique, arraste e setas encontram a tecla certa", () => {
  const box = (id) => geometry.keys.find((key) => key.id === id).rects[0];
  const w = box("key.letra_w");
  assert.equal(keyAt(geometry, w.x + 5, w.y + 5), "key.letra_w");
  assert.equal(keyAt(geometry, -50, -50), null);
  // De U até o centro de O: P, com o centro fora, não entra.
  const [u, o] = [box("key.letra_u"), box("key.letra_o")];
  assert.deepEqual(
    [
      ...keysInArea(geometry, {
        x: u.x,
        y: u.y,
        w: o.x + o.w / 2 - u.x,
        h: u.h,
      }),
    ],
    ["key.letra_u", "key.letra_i", "key.letra_o"],
  );
  assert.equal(
    neighborKey(geometry, "key.letra_w", "ArrowRight"),
    "key.letra_e",
  );
  assert.equal(neighborKey(geometry, "key.letra_w", "ArrowUp"), "key.numero_2");
  assert.equal(neighborKey(geometry, "key.escape", "ArrowLeft"), "key.escape");
  assert.equal(neighborKey(geometry, null, "ArrowDown"), "key.escape");
  assert.equal(neighborKey(geometry, "key.letra_w", "x"), null);
  assert.deepEqual([...toggleKey(new Set(["a"]), "a")], []);
  assert.deepEqual([...toggleKey(new Set(["a"]), "b")], ["a", "b"]);
});

test("as setas chegam a todas as teclas", () => {
  for (const drawing of [geometry, ...KEYBOARD_GEOMETRIES]) {
    const start = neighborKey(drawing, null, "ArrowDown");
    const seen = new Set([start]);
    for (const id of seen)
      for (const arrow of ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"])
        seen.add(neighborKey(drawing, id, arrow));
    const all = keyGroups(drawing)[0].ids;
    assert.deepEqual(
      [...all].filter((id) => !seen.has(id)),
      [],
      drawing.id,
    );
  }
});

test("as amostras seguem o uso no teclado e não trocam de lugar", () => {
  const used = colorsInUse(sample, sample);
  assert.equal(used[0], "008cff");
  assert.deepEqual(colorsInUse(sample, orange), [...used, "ff8a00"]);
  const dark = paintKeys(sample, wasd, "000000");
  assert.deepEqual(colorsInUse(sample, dark), used);
  assert.deepEqual(selectedColors(orange, wasd), ["ff8a00"]);
  assert.equal(
    selectedColors(orange, new Set(["key.escape", "key.letra_w"])).length,
    2,
  );
});

test("a releitura preserva só o que falta gravar", () => {
  const draft = withColors(keysDraft(sample), orange);
  assert.equal(rebase(draft, sample), draft);
  assert.deepEqual(rebase(null, sample), keysDraft(sample));
  // Gravação confirmada: a leitura é igual ao escolhido.
  assert.deepEqual(
    rebase({ ...draft, failed: true }, orange),
    keysDraft(orange),
  );
  // O teclado mudou o Esc por fora: as quatro teclas continuam por gravar.
  const outside = paintKeys(sample, new Set(["key.escape"]), "123456");
  const merged = rebase({ ...draft, failed: true }, outside);
  assert.equal(changedKeys(outside, merged.colors), 4);
  assert.equal(keyColor(merged.colors, "key.escape"), "123456");
  assert.equal(merged.failed, true);
});

test("desfazer volta uma mudança por vez", () => {
  const first = withColors(keysDraft(sample), orange);
  const second = withColors(
    first,
    paintKeys(orange, new Set(["key.escape"]), "000000"),
  );
  assert.equal(withColors(second, second.colors), second);
  assert.equal(undoColors(second).colors, orange);
  assert.equal(undoColors(undoColors(second)).colors, sample);
  const start = keysDraft(sample);
  assert.equal(undoColors(start), start);
});

test("a prévia usa as cores lidas; sem elas, não há prévia", () => {
  const demo = emissionFor({ ...initialDraft, mode: 20 });
  assert.equal(demo.kind, "keys");
  assert.equal(demo.colors, sample);
  const snapshot = (keys, brightness = 3) => ({
    hidGeneration: 1,
    revision: 1,
    origin: "device",
    reading: {
      activeSlot: 0,
      effect: { kind: "known", id: 20 },
      brightness: {
        value: { kind: "level", value: brightness },
        read: "confirmed",
      },
      speed: null,
      direction: null,
      motionReversed: false,
      motionSpeed: { kind: "level", value: 0 },
      color: null,
      palette: null,
      keys,
      lit: brightness > 0 ? "on" : "off",
      rawInfo: "",
      rawRecords: [],
    },
  });
  const read = readingView(snapshot(orange));
  assert.equal(read.keys, orange);
  assert.equal(read.emission.kind, "keys");
  assert.equal(read.emission.colors, orange);
  assert.equal(readingView(snapshot(null)).emission.kind, "unavailable");
  assert.equal(readingView(snapshot(orange, 0)).emission.kind, "off");
  assert.ok(sameEmission(read.emission, { ...read.emission }));
  assert.ok(!sameEmission(read.emission, { ...read.emission, colors: sample }));
  assert.equal(transitionMs(read.emission, { kind: "off" }), 300);
});

test("a gravação das cores segue o acesso do núcleo", () => {
  const state = (write) => ({
    read: { kind: "confirmed", snapshot: { origin: "device" } },
    write: { enabled: true, access: null, pending: null, last: null, ...write },
  });
  assert.equal(writeView(state({})).keys, false);
  assert.equal(writeView(state({ access: { keys: true } })).keys, true);
  // A barra mostra o andamento; a linha comum não o repete.
  const keys = { kind: "keys", colors: orange };
  assert.equal(writeStatus(state({ pending: keys })), null);
  assert.equal(
    writeStatus(state({ pending: { kind: "effect", id: 4 } })).tone,
    "pending",
  );
});
