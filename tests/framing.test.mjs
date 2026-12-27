// REF-067: enquadramento da imagem do usuário.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  clampFraming,
  framingTransform,
  initialFraming,
  parseFraming,
  quarterTurn,
  showFraming,
  wheelScale,
} from "../src/lib/framing.ts";

test("o valor digitado aceita a unidade e o sinal tipográfico, só dentro da faixa", () => {
  for (const [field, text, value] of [
    ["scale", "50", 50],
    ["scale", " 200 % ", 200],
    ["scale", "115%", 115],
    ["scale", "49", null],
    ["scale", "201%", null],
    ["scale", "", null],
    ["scale", "%", null],
    ["scale", "11,5", null],
    ["rotation", "−8°", -8],
    ["rotation", "-180", -180],
    ["rotation", "+180°", 180],
    ["rotation", "181", null],
    ["rotation", "-", null],
    ["rotation", "--8", null],
  ])
    assert.equal(parseFraming(field, text), value, `${field} ${text}`);
  assert.equal(showFraming("scale", 115), "115%");
  assert.equal(showFraming("rotation", -8), "−8°");
  for (const value of [-180, -8, 0, 180])
    assert.equal(
      parseFraming("rotation", showFraming("rotation", value)),
      value,
    );
});

test("quatro giros de 90° voltam ao começo, sempre na faixa", () => {
  for (const start of [-179, -90, -8, 0, 90, 180]) {
    let angle = start;
    for (let turn = 0; turn < 4; turn += 1) {
      angle = quarterTurn(angle);
      assert.ok(angle >= -180 && angle <= 180);
      const back = quarterTurn(angle, -1);
      assert.ok(back >= -180 && back <= 180);
      assert.equal((((back + 90 - angle) % 360) + 360) % 360, 0);
    }
    assert.equal(angle, start);
  }
});

test("a roda muda a escala em passos de 5%, até os limites, e soma o touchpad", () => {
  const turn = (scale, deltaY, deltaMode = 0) =>
    wheelScale(scale, { deltaY, deltaMode });
  assert.equal(turn(100, -100), 105);
  assert.equal(turn(100, 100), 95);
  assert.equal(turn(100, -71), 105);
  assert.equal(turn(100, -3, 1), 105);
  assert.equal(turn(100, -900), 105);
  assert.equal(turn(198, -100), 200);
  assert.equal(turn(52, 100), 50);
  let scale = 100;
  for (let event = 0; event < 10; event += 1) scale = turn(scale, -6);
  assert.equal(Math.round(scale), 105);
});

test("a transformação é relativa ao recorte", () => {
  assert.equal(
    framingTransform(initialFraming),
    "translate(0%, 0%) rotate(0deg) scale(1)",
  );
  assert.equal(
    framingTransform({ scale: 115, rotation: -8, x: -125, y: 40 }),
    "translate(-12.5%, 4%) rotate(-8deg) scale(1.15)",
  );
  // No recorte largo, a mesma distância é o dobro em porcentagem da altura.
  assert.equal(
    framingTransform({ scale: 100, rotation: 0, x: -125, y: 40 }, 2),
    "translate(-12.5%, 8%) rotate(0deg) scale(1)",
  );
});

/** Pontos da imagem que caem no recorte, pela mesma conta do CSS. */
function visible({ scale, rotation, x, y }, ratio, aspect) {
  const w = (scale / 100) * Math.min(1, ratio / aspect);
  const h = (scale / 100) * Math.min(1 / aspect, 1 / ratio);
  const angle = (rotation * Math.PI) / 180;
  let count = 0;
  for (let i = 0; i <= 200; i += 1)
    for (let j = 0; j <= 20; j += 1) {
      // A borda de uma imagem estreita tem poucos pontos: amostra os dois eixos.
      const [u, v] = [(i / 200 - 0.5) * w, (j / 20 - 0.5) * h];
      const px = u * Math.cos(angle) - v * Math.sin(angle) + x / 1000;
      const py = u * Math.sin(angle) + v * Math.cos(angle) + y / 1000;
      if (Math.abs(px) <= 0.5 && Math.abs(py) <= 0.5 / aspect) count += 1;
    }
  return count;
}

test("a imagem nunca sai toda do recorte, em qualquer escala, ângulo e proporção", () => {
  for (const aspect of [1, 2])
    for (const ratio of [0.02, 0.5, 1, 1.5, 50])
      for (const scale of [50, 100, 200])
        for (const rotation of [-180, -135, -45, -8, 0, 30, 45, 90, 180])
          for (const [x, y] of [
            [9000, 0],
            [0, -9000],
            [9000, 9000],
            [-9000, 9000],
          ]) {
            const framing = clampFraming(
              { scale, rotation, x, y },
              ratio,
              aspect,
            );
            const detail = JSON.stringify({ ...framing, ratio, aspect });
            assert.ok(visible(framing, ratio, aspect) > 0, detail);
            // A faixa que o núcleo aceita.
            assert.ok(Math.abs(framing.x) <= 1415, detail);
            assert.ok(Math.abs(framing.y) <= 1415, detail);
          }
});

test("dentro do limite, a posição não muda; o canto da imagem alcança o centro", () => {
  const inside = { scale: 200, rotation: 0, x: 1000, y: -1000 };
  assert.deepEqual(clampFraming(inside, 1), inside);
  const turned = { scale: 100, rotation: 33, x: 120, y: -87 };
  assert.deepEqual(clampFraming(turned, 1.5), turned);
  assert.deepEqual(clampFraming({ ...inside, x: 1010 }, 1), inside);
  // Reduzir a escala traz de volta uma imagem que ficaria longe.
  assert.deepEqual(clampFraming({ ...inside, scale: 50 }, 1), {
    ...inside,
    scale: 50,
    x: 450,
    y: -450,
  });
});

test("no recorte largo, uma foto alta alcança as duas bordas laterais", () => {
  const tall = { scale: 100, rotation: 0, x: 475, y: 0 };
  assert.deepEqual(clampFraming(tall, 0.5, 2), tall);
  assert.deepEqual(clampFraming({ ...tall, x: -9000 }, 0.5, 2), {
    ...tall,
    x: -475,
  });
  assert.equal(clampFraming({ ...tall, y: 9000 }, 0.5, 2).y, 250);
});

test("REF-084 · limitar duas vezes dá o mesmo que limitar uma, sem saltos", () => {
  const far = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
  for (const aspect of [1, 2])
    for (const ratio of [0.1, 0.5, 1, 16 / 9, 5])
      for (const scale of [50, 84, 100, 200])
        for (let rotation = -180; rotation <= 180; rotation += 19)
          for (let turn = 0; turn < 24; turn += 1) {
            const angle = (turn * Math.PI) / 12;
            const [x, y] = [900 * Math.cos(angle), 900 * Math.sin(angle)];
            const asked = { scale, rotation, x, y };
            const once = clampFraming(asked, ratio, aspect);
            const detail = JSON.stringify({ ...asked, ratio, aspect });
            assert.deepEqual(clampFraming(once, ratio, aspect), once, detail);
            // Um passo de 1 na posição pedida nunca vira um salto na foto.
            const beside = { ...asked, x: x + 1 };
            const next = clampFraming(beside, ratio, aspect);
            assert.ok(far(once, next) <= 3, detail);
          }
});

test("REF-084 · no canto do ângulo de 45°, a posição fica na faixa do núcleo", () => {
  for (const x of [1414, 1415, 1415.6, 1416, 2000]) {
    const corner = { scale: 200, rotation: 45, x, y: 0 };
    assert.ok(clampFraming(corner, 1).x <= 1415, `${x}`);
  }
});
