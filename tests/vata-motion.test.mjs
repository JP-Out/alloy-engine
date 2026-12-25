// REF-042: movimento calculado dos efeitos do VATA PRO.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  KEYBOARD_GEOMETRIES,
  VATA_EFFECTS,
  VATA_KEYBOARD_GEOMETRY,
} from "../src/lib/contracts.ts";
import {
  MOTIONS,
  PRESS_STEPS,
  cellsOf,
  motionStepMs,
  pressLevel,
} from "../src/features/vata/motion.ts";

const drawings = [VATA_KEYBOARD_GEOMETRY, ...KEYBOARD_GEOMETRIES];
const cells = cellsOf(VATA_KEYBOARD_GEOMETRY);
const cell = (id) =>
  cells[VATA_KEYBOARD_GEOMETRY.keys.findIndex((key) => key.id === `key.${id}`)];
/** Claridade de cada tecla num passo. */
const frame = (mode, step) =>
  cells.map((item, key) => MOTIONS[mode].at(item, step, key));
const lit = (mode, step) => frame(mode, step).filter((level) => level > 0);
/** Coluna média da luz num passo. */
const center = (mode, step) => {
  const levels = frame(mode, step);
  const total = levels.reduce((sum, level) => sum + level, 0);
  return levels.reduce((sum, l, key) => sum + l * cells[key].col, 0) / total;
};

test("há movimento para todo efeito que o núcleo marca com ele, e só para eles", () => {
  assert.deepEqual(
    Object.keys(MOTIONS).map(Number),
    VATA_EFFECTS.filter(({ preview }) => preview === "motion").map(
      ({ id }) => id,
    ),
  );
  // Ritmo fixo só onde não há controle; o Corredor segue o byte lido.
  for (const { id, fields } of VATA_EFFECTS)
    if (MOTIONS[id] && id !== 1)
      assert.equal(
        MOTIONS[id].slower > 0,
        fields.some(({ kind }) => kind === "speed"),
        String(id),
      );
});

test("as teclas caem na grade, com as fileiras contadas de baixo em todo formato", () => {
  assert.deepEqual(
    ["escape", "numero_1", "letra_q", "letra_a", "letra_z", "space"].map(
      (id) => cell(id).row,
    ),
    [0, 1, 2, 3, 4, 5],
  );
  for (const id of ["letra_q", "letra_a", "letra_z"])
    assert.equal(Math.round(cell(id).col), 2, id);
  assert.equal(cell("enter").row, 3);
  for (const geometry of drawings) {
    const grid = cellsOf(geometry);
    const h = geometry.keys.findIndex((key) => key.id === "key.letra_h");
    assert.equal(grid[h].row, 3, geometry.id);
    assert.equal(Math.round(grid[h].col), 7, geometry.id);
    assert.ok(grid.every(({ col, row }) => col > -1 && col < 23 && row >= 0));
  }
});

test("todo passo dá uma claridade de 0 a 1 ou um matiz, também andando para trás", () => {
  for (const [mode, motion] of Object.entries(MOTIONS))
    for (let step = -500; step <= 500; step += 7.3)
      for (const [key, item] of cells.entries()) {
        const value =
          motion.kind === "press"
            ? pressLevel(motion.delay, item, step, [{ ...cells[0], step: 0 }])
            : motion.at(item, step, key);
        assert.ok(Number.isFinite(value), mode);
        if (motion.kind !== "hue") assert.ok(value >= 0 && value <= 1, mode);
      }
});

test("o quadro parado de cada efeito mostra alguma luz e não o teclado todo igual", () => {
  for (const [mode, motion] of Object.entries(MOTIONS)) {
    const values = cells.map((item, key) =>
      motion.kind === "press"
        ? pressLevel(motion.delay, item, motion.still, [
            { ...cell("letra_h"), step: 0 },
          ])
        : motion.at(item, motion.still, key),
    );
    assert.ok(Math.max(...values) > 0.5, mode);
    // Respiração acende o teclado inteiro por igual.
    if (mode !== "5") assert.ok(new Set(values).size > 1, mode);
  }
});

test("o ritmo segue a velocidade: a duração da volta em segundos", () => {
  const lap = (mode, steps, level) =>
    Number(((steps * motionStepMs(MOTIONS[mode], level)) / 1000).toFixed(1));
  assert.deepEqual([lap(1, 96, 5), lap(1, 96, 0)], [1.1, 3.2]);
  assert.deepEqual([lap(5, 128, 5), lap(5, 128, 0)], [1.7, 7.4]);
  assert.deepEqual([lap(11, 192, 5), lap(11, 192, 0)], [4.3, 8.5]);
  // Passagem Dupla e Vulto do Espectro não têm velocidade.
  assert.equal(motionStepMs(MOTIONS[16], null), 18 * 0.8875);
  assert.deepEqual(
    [null, -1, 6].map((level) => motionStepMs(MOTIONS[5], level)),
    [null, null, null],
  );
});

test("os sentidos são os vistos no teclado", () => {
  // "Para a esquerda": a faixa de A Nuvem perde coluna a cada passo.
  assert.ok(center(2, 150) < center(2, 130));
  // Lâmina Veloz, "Para a direita": a claridade de uma coluna chega à seguinte
  // nas fileiras de cima; nas de baixo, à anterior.
  const blade = (col, row, step) => MOTIONS[3].at({ col, row }, step, 0);
  for (const row of [0, 1, 2, 3, 4, 5]) {
    const next = row < 3 ? 6 : 4;
    assert.ok(Math.abs(blade(5, row, 7) - blade(next, row, 12)) < 1e-9);
    assert.notEqual(blade(5, row, 7), blade(5, row, 12));
  }
  // "Para cima": a cor de uma fileira chega à de cima.
  const race = (row, step) => MOTIONS[12].at({ col: 0, row }, step, 0);
  assert.equal(race(2, 0), race(1, 32));
  // "Convergir": a cor mais longe do centro chega mais perto depois.
  const ghost = (col, step) => MOTIONS[18].at({ col, row: 2 }, step, 0);
  assert.ok(Math.abs(ghost(13, 0) - ghost(12, (28 * 192) / 360)) < 1e-9);
});

test("a tecla apertada responde conforme o efeito", () => {
  const press = [{ ...cell("letra_h"), step: 100 }];
  const level = (mode, id, step) =>
    pressLevel(MOTIONS[mode].delay, cell(id), step, press);
  for (const mode of [7, 8, 9]) {
    assert.equal(level(mode, "letra_h", 99), 0);
    assert.equal(level(mode, "letra_h", 100), 1);
  }
  // Reativo: só ela, que apaga aos poucos.
  assert.equal(level(7, "letra_j", 110), 0);
  assert.ok(level(7, "letra_h", 130) < level(7, "letra_h", 110));
  // Ondular chega às vizinhas depois; o horizontal, só na mesma fileira.
  assert.equal(level(8, "letra_j", 106), 0);
  assert.equal(level(8, "letra_j", 107), 1);
  assert.ok(level(8, "letra_n", 110) > 0);
  assert.equal(level(9, "letra_n", 110), 0);
  assert.equal(level(9, "letra_k", 112), 1);
  // Quando a tecla é esquecida, não há mais luz dela em nenhum desenho.
  for (const geometry of drawings)
    for (const mode of [7, 8, 9])
      for (const from of cellsOf(geometry))
        assert.ok(
          cellsOf(geometry).every(
            (item) =>
              pressLevel(MOTIONS[mode].delay, item, PRESS_STEPS, [
                { ...from, step: 0 },
              ]) === 0,
          ),
          geometry.id,
        );
});

test("formas: faixa, rastro que vai e volta, pingos e teclas sorteadas", () => {
  // Corredor, Lâmina Veloz e Respiração nunca apagam.
  for (const mode of [1, 3, 5])
    for (let step = 0; step < 200; step += 9)
      assert.equal(lit(mode, step).length, cells.length, String(mode));
  // Passagem Dupla: vai até a direita e volta.
  assert.ok(center(16, 40) < center(16, 90));
  assert.ok(center(16, 150) > center(16, 220));
  // A Matrix: o pingo passa primeiro pela fileira de cima.
  const drop = (row, step) => MOTIONS[15].at({ col: 5, row }, step, 0);
  const peak = (row) => {
    const levels = Array.from({ length: 180 }, (_, step) => drop(row, step));
    return levels.indexOf(Math.max(...levels));
  };
  const falls = (peak(3) - peak(2) + 180) % 180;
  assert.ok([10, 20, 30].includes(falls), String(falls));
  // Florescer Gélido: sempre algumas teclas acesas, nunca todas.
  for (let step = 0; step < 1000; step += 31) {
    const count = lit(10, step).length;
    assert.ok(count > 15 && count < 75, String(count));
  }
  // Recarregar: rastros nas pontas, giro no meio e, por fim, uma tecla só.
  assert.ok(MOTIONS[14].at(cell("escape"), 10, 0) > 0);
  assert.equal(MOTIONS[14].at(cell("letra_h"), 10, 0), 0);
  assert.equal(MOTIONS[14].at(cell("escape"), 200, 0), 0);
  assert.equal(lit(14, 310).length, 1);
  assert.ok(lit(14, 345).length > 30);
});
