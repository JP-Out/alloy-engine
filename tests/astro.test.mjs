import assert from "node:assert/strict";
import { test } from "node:test";
import { acceptsAstroSnapshot } from "../src/features/astro/model.ts";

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
