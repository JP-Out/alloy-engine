// Surmount: cor da paleta, que a digitação reforça.
import assert from "node:assert/strict";
import { test } from "node:test";
import { VATA_PALETTE_POSITIONS } from "../src/lib/contracts.ts";
import { emissionFor, initialDraft } from "../src/features/vata/model.ts";
import {
  PALETTES,
  SURMOUNT_STEP_MS,
  paletteColor,
  paletteEnds,
  typingHeat,
} from "../src/features/vata/surmount.ts";

test("em repouso, as cores são as vistas no teclado, na ordem do byte", () => {
  assert.equal(PALETTES.length, VATA_PALETTE_POSITIONS);
  assert.deepEqual(
    PALETTES.map((_, position) => paletteEnds(position).rest),
    [
      { r: 255, g: 60, b: 80 },
      { r: 255, g: 255, b: 40 },
      { r: 80, g: 255, b: 80 },
      { r: 0, g: 255, b: 255 },
    ],
  );
  for (const position of PALETTES.keys()) {
    const { rest, strong } = paletteEnds(position);
    assert.deepEqual(paletteColor(position, 0), rest);
    assert.deepEqual(paletteColor(position, 1000), strong);
    for (let heat = 0; heat < 400; heat += 7)
      for (const channel of Object.values(paletteColor(position, heat)))
        assert.ok(channel >= 0 && channel <= 255);
  }
});

test("a digitação acumula, segura por instantes e se perde sozinha", () => {
  const every = (ms, seconds) => {
    const heat = typingHeat(0);
    const gap = ms / SURMOUNT_STEP_MS;
    const count = (seconds * 1000) / ms;
    for (let press = 0; press < count; press++) heat.press(press * gap);
    return { heat, end: (count - 1) * gap };
  };
  // Uma tecla por segundo quase não aparece; digitar rápido chega à cor forte.
  const slow = every(1000, 6);
  assert.ok(slow.heat.at(slow.end) <= 30);
  const fast = every(100, 3);
  const full = fast.heat.at(fast.end);
  assert.deepEqual(paletteColor(0, full), paletteEnds(0).strong);
  assert.deepEqual(
    paletteColor(0, fast.heat.at(fast.end + 60)),
    paletteEnds(0).strong,
  );
  assert.equal(fast.heat.at(fast.end + 5000 / SURMOUNT_STEP_MS), 0);
});

test("a demonstração usa a posição escolhida", () => {
  assert.deepEqual(emissionFor({ ...initialDraft, mode: 17, palette: 3 }), {
    kind: "palette",
    position: 3,
    gain: 1,
  });
});
