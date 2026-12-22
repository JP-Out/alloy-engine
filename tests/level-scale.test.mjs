import assert from "node:assert/strict";
import { test } from "node:test";
import {
  levelForKey,
  levelPercent,
  levelPosition,
  moveLevel,
  nearestLevel,
} from "../src/lib/level-scale.ts";

const range = (min, max) =>
  Array.from({ length: max - min + 1 }, (_, index) => min + index);

test("0% é o menor nível, 100% o maior e o meio é a metade do domínio", () => {
  for (const [levels, middle] of [
    [range(1, 5), 3],
    [range(1, 25), 13],
    [range(0, 50), 25],
  ]) {
    assert.equal(levelPercent(levels[0], levels), 0);
    assert.equal(levelPercent(levels.at(-1), levels), 100);
    assert.equal(levelPercent(middle, levels), 50);
  }
  assert.equal(levelPercent(2, range(0, 5)), 40);
  assert.deepEqual(
    [4, 5].map((level) => levelPercent(level, [4, 5])),
    [0, 100],
  );
  assert.deepEqual(
    [1, 4, 5].map((level) => levelPercent(level, [1, 4, 5])),
    [0, 75, 100],
  );
  assert.equal(levelPosition(3, [3]), 100, "domínio de um só nível");
});

test("um ponto vai ao nível legal mais próximo; o empate segue o gesto", () => {
  const levels = [1, 4, 5];
  assert.equal(nearestLevel(2.4, levels), 1);
  assert.equal(nearestLevel(2.6, levels), 4);
  assert.equal(nearestLevel(2.5, levels), 1, "clique: o menor");
  assert.equal(nearestLevel(2.5, levels, 1), 4);
  assert.equal(nearestLevel(2.5, levels, -1), 1);
  assert.equal(nearestLevel(-9, levels), 1);
  assert.equal(nearestLevel(99, levels), 5);
  assert.equal(nearestLevel(3, []), null);
});

test("um incremento anda ao menos um nível, mesmo sobre uma lacuna", () => {
  assert.equal(moveLevel(1, 1.2, [1, 4, 5]), 4);
  assert.equal(moveLevel(4, 3.8, [1, 4, 5]), 1);
  assert.equal(moveLevel(5, 6, [1, 4, 5]), 5);
  assert.equal(moveLevel(4, 4, [1, 4, 5]), 4);
});

test("as teclas andam por níveis legais", () => {
  const press = (key, from, levels) => levelForKey(key, from, levels);
  for (const key of ["ArrowRight", "ArrowUp"]) {
    assert.equal(press(key, 1, [1, 4, 5]), 4);
    assert.equal(press(key, 5, [1, 4, 5]), 5);
  }
  for (const key of ["ArrowLeft", "ArrowDown"]) {
    assert.equal(press(key, 4, [1, 4, 5]), 1);
    assert.equal(press(key, 1, [1, 4, 5]), 1);
  }
  assert.equal(press("Home", 4, [1, 4, 5]), 1);
  assert.equal(press("End", 1, [1, 4, 5]), 5);
  // Um quarto da escala, pelo menos um nível.
  assert.equal(press("PageUp", 1, range(1, 25)), 7);
  assert.equal(press("PageDown", 25, range(1, 25)), 19);
  assert.equal(press("PageUp", 4, [4, 5]), 5);
  assert.equal(press("PageDown", 5, [4, 5]), 4);
  assert.equal(press("PageDown", 4, [4, 5]), 4);
  // Sem nível atual, começa pelo menor; End, pelo maior.
  assert.equal(press("ArrowRight", null, [1, 5]), 1);
  assert.equal(press("End", null, [1, 5]), 5);
  assert.equal(press("Tab", 1, [1, 5]), null);
  assert.equal(press("Home", 1, []), null);
});

test("nenhuma entrada produz um valor fora da lista", () => {
  for (const levels of [range(0, 5), range(1, 25), [4, 5], [1, 4, 5], [7]]) {
    for (let point = -2; point <= 27; point += 0.25) {
      for (const direction of [-1, 0, 1])
        assert.ok(levels.includes(nearestLevel(point, levels, direction)));
      for (const from of levels)
        assert.ok(levels.includes(moveLevel(from, point, levels)));
    }
  }
});
