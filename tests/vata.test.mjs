import assert from "node:assert/strict";
import { test } from "node:test";
import {
  ABNT2_FULL_SIZE,
  VATA_EFFECTS,
  VATA_LEVEL_MAX,
} from "../src/lib/contracts.ts";
import {
  hslToRgb,
  parseHex,
  rgbToHex,
  rgbToHsv,
  hsvToRgb,
} from "../src/features/vata/color.ts";
import {
  clampLevel,
  clampPalette,
  detectedKeyboard,
  effectiveKeyboard,
  emissionFor,
  fieldsFor,
  initialDraft,
  isDemoInventory,
  keyboardName,
  selectEffect,
  spectrumColor,
} from "../src/features/vata/model.ts";

const kinds = (mode) =>
  fieldsFor(mode).effect.fields.map((field) => field.kind);

test("o catálogo expõe os 19 efeitos, sem duplicatas e sem o código 19", () => {
  const ids = VATA_EFFECTS.map(({ id }) => id);
  assert.equal(ids.length, 19);
  assert.equal(new Set(ids).size, 19);
  assert.deepEqual(ids, [...Array.from({ length: 18 }, (_, i) => i + 1), 20]);
});

test("campos condicionais seguem o efeito, sem inventar controles", () => {
  assert.deepEqual(kinds(4).sort(), ["brightness", "speed"].sort());
  assert.ok(kinds(6).includes("color"));
  assert.ok(!kinds(6).includes("speed"));
  assert.ok(kinds(17).includes("palette"));
  assert.equal(fieldsFor(20).effect.perKeyEditor, true);
  assert.equal(fieldsFor(4).effect.perKeyEditor, false);
});

test("modos desconhecidos não têm campos nem leitura presumida", () => {
  assert.equal(fieldsFor(19).kind, "unknown");
  assert.equal(fieldsFor(99).kind, "unknown");
  assert.equal(emissionFor({ ...initialDraft, mode: 99 }).kind, "unavailable");
});

test("compatibilidade, leitura e escrita são perguntas independentes", () => {
  const brightness = fieldsFor(4).effect.fields.find(
    (field) => field.kind === "brightness",
  );
  assert.ok(brightness);
  assert.ok("compatibility" in brightness);
  assert.ok("read" in brightness);
  assert.ok("write" in brightness);
});

test("a seleção só aceita efeitos do catálogo", () => {
  assert.equal(selectEffect(initialDraft, 6).mode, 6);
  assert.equal(selectEffect(initialDraft, 19), initialDraft);
  assert.equal(selectEffect(initialDraft, 0), initialDraft);
});

test("níveis e paleta são limitados aos domínios brutos", () => {
  assert.equal(clampLevel(-3), 0);
  assert.equal(clampLevel(99), VATA_LEVEL_MAX);
  assert.equal(clampLevel(3.4), 3);
  assert.equal(clampPalette(-1), 0);
  assert.equal(clampPalette(40) <= 3, true);
});

test("a emissão reflete ligado, apagado e efeito com prévia estática", () => {
  assert.equal(emissionFor({ ...initialDraft, on: false }).kind, "off");
  assert.equal(emissionFor({ ...initialDraft, mode: 4 }).kind, "spectrum");
  const solid = emissionFor({ ...initialDraft, mode: 6 });
  assert.equal(solid.kind, "uniform");
  assert.deepEqual(solid.color, initialDraft.color);
  assert.equal(emissionFor({ ...initialDraft, mode: 1 }).kind, "unavailable");
  assert.equal(emissionFor({ ...initialDraft, mode: 20 }).kind, "unavailable");
});

test("o brilho não altera a prévia", () => {
  const a = emissionFor({ ...initialDraft, mode: 6, brightness: 0 });
  const b = emissionFor({ ...initialDraft, mode: 6, brightness: 25 });
  assert.deepEqual(a, b);
});

test("o Spectrum varia do magenta ao laranja ao longo da posição", () => {
  assert.notDeepEqual(spectrumColor(0), spectrumColor(1));
  assert.deepEqual(spectrumColor(-5), spectrumColor(0));
  assert.deepEqual(spectrumColor(5), spectrumColor(1));
});

test("cor: HEX aceita só seis dígitos e faz ida e volta", () => {
  assert.deepEqual(parseHex("#ff8000"), { r: 255, g: 128, b: 0 });
  assert.deepEqual(parseHex("FF8000"), { r: 255, g: 128, b: 0 });
  assert.equal(parseHex("#fff"), null);
  assert.equal(parseHex("#GG0000"), null);
  assert.equal(parseHex("#ff80001"), null);
  assert.equal(rgbToHex({ r: 255, g: 128, b: 0 }), "#FF8000");
  for (const rgb of [
    { r: 0, g: 0, b: 0 },
    { r: 12, g: 200, b: 99 },
    { r: 255, g: 255, b: 255 },
  ]) {
    assert.deepEqual(hsvToRgb(rgbToHsv(rgb)), rgb);
  }
  assert.deepEqual(hslToRgb(0, 1, 0.5), { r: 255, g: 0, b: 0 });
});

test("o matiz anterior é preservado em cores sem matiz", () => {
  assert.equal(rgbToHsv({ r: 0, g: 0, b: 0 }, 210).h, 210);
  assert.equal(rgbToHsv({ r: 128, g: 128, b: 128 }, 75).h, 75);
});

test("a geometria ABNT2 Full Size tem 107 teclas, ids únicos e moldura consistente", () => {
  assert.equal(ABNT2_FULL_SIZE.keys.length, 107);
  assert.equal(new Set(ABNT2_FULL_SIZE.keys.map(({ id }) => id)).size, 107);
  assert.equal(ABNT2_FULL_SIZE.width + 2 * ABNT2_FULL_SIZE.paddingX, 864);
  assert.equal(ABNT2_FULL_SIZE.height + 2 * ABNT2_FULL_SIZE.paddingY, 258);
  for (const key of ABNT2_FULL_SIZE.keys) {
    for (const rect of key.rects) {
      assert.ok(rect.x >= 0 && rect.x + rect.w <= ABNT2_FULL_SIZE.width);
      assert.ok(rect.y >= 0 && rect.y + rect.h <= ABNT2_FULL_SIZE.height);
    }
  }
});

test("a representação do teclado respeita preferência, detecção e padrão global", () => {
  const detected = detectedKeyboard;
  const global = {
    detectKeyboard: true,
    keyboardLayout: "abnt2",
    keyboardFormat: "full_size",
  };
  assert.deepEqual(effectiveKeyboard(undefined, null, detected), detected);
  assert.deepEqual(
    effectiveKeyboard({ mode: "global" }, global, detected),
    detected,
  );
  assert.deepEqual(
    effectiveKeyboard(
      { mode: "custom", layout: "abnt2", format: "full_size" },
      { ...global, detectKeyboard: false },
      detected,
    ),
    { layout: "abnt2", format: "full_size" },
  );
  assert.equal(keyboardName("abnt2", "full_size"), "ABNT2 Full Size");
});

test("os controles de demonstração só existem no inventário simulado", () => {
  assert.equal(isDemoInventory({ source: "simulation" }), true);
  assert.equal(isDemoInventory({ source: "system" }), false);
  assert.equal(isDemoInventory({ source: "" }), false);
  assert.equal(isDemoInventory(null), false);
  assert.equal(isDemoInventory(undefined), false);
});
