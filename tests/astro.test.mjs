import assert from "node:assert/strict";
import { test } from "node:test";
import { acceptsAstroSnapshot } from "../src/features/astro/model.ts";
import { ASTRO_AUDIO_UPDATE_INTERVAL_MS } from "../src/lib/contracts.ts";
import { SliderRequests } from "../src/features/astro/slider-requests.ts";

const context = { version: 3, id: "unit", generation: 9 };
const first = { contractVersion: 3, id: "unit", generation: 9, revision: 10 };

test("ASTRO usa a última revisão compatível e rejeita publicação atrasada", () => {
  const next = { ...first, revision: 12 };
  assert.equal(acceptsAstroSnapshot(null, first, context), true);
  assert.equal(acceptsAstroSnapshot(first, next, context), true);
  assert.equal(acceptsAstroSnapshot(next, first, context), false);
  assert.equal(acceptsAstroSnapshot(next, next, context), false);
});

test("ASTRO rejeita troca de identidade, versão ou geração no mesmo contexto", () => {
  for (const next of [
    { ...first, id: "replacement", revision: 999 },
    { ...first, contractVersion: 4, revision: 999 },
    { ...first, generation: 10, revision: 999 },
  ]) {
    assert.equal(acceptsAstroSnapshot(first, next, context), false);
  }
});

test("ASTRO limita o slider a 20 envios por segundo e preserva o valor final", () => {
  const requests = new SliderRequests(ASTRO_AUDIO_UPDATE_INTERVAL_MS);
  requests.queue(10);
  assert.equal(requests.start(0), 10);
  for (const value of [20, 30, 40, 73]) requests.queue(value);
  assert.equal(requests.start(51), null);
  assert.equal(requests.pending, true);
  assert.equal(requests.finish(true), true);
  assert.equal(requests.delay(32), 18);
  assert.equal(requests.start(49.9), null);
  assert.equal(requests.start(50), 73);
  assert.equal(requests.finish(true), false);
  assert.equal(requests.start(100), null);
  assert.equal(requests.pending, false);
});

test("ASTRO descarta o rascunho pendente em falha e cancelamento", () => {
  const requests = new SliderRequests(ASTRO_AUDIO_UPDATE_INTERVAL_MS);
  requests.queue(0);
  assert.equal(requests.start(0), 0);
  requests.queue(50);
  assert.equal(requests.finish(false), false);
  assert.equal(requests.start(60), null);
  requests.queue(80);
  requests.cancel();
  assert.equal(requests.start(100), null);

  requests.queue(10);
  assert.equal(requests.start(100), 10);
  requests.queue(20);
  requests.queue(10);
  assert.equal(requests.finish(true), false);
});
