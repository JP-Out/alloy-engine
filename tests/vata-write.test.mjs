// Etapa 07.5: alterações físicas da iluminação pela tela existente.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  readStatus,
  writeStatus,
  writeView,
  zeroTurnsOff,
} from "../src/features/vata/model.ts";

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

const identity = {
  verdict: "compatible",
  usbId: "0c45:5004",
  revision: "1.05",
  interface: 1,
  collection: "ff1c:0092",
  fingerprintMatches: true,
  port: null,
};

const confirmed = (origin = "device") => ({
  kind: "confirmed",
  snapshot: {
    hidGeneration: 1,
    revision: 7,
    origin,
    reading: {},
  },
});

const spectrum = {
  effects: [4, 6, 12, 20],
  brightness: [1, 4, 5],
  speed: [3, 4],
  direction: false,
  color: false,
  toggle: { lit: true, restore: null },
  locked: false,
};

const state = (write, read = confirmed()) => ({
  id: "live-x-1",
  generation: 1,
  revision: 3,
  identity,
  read,
  write: { enabled: true, access: null, pending: null, last: null, ...write },
});

test("só os controles liberados para o efeito lido ficam disponíveis", () => {
  const view = writeView(state({ access: spectrum }));
  assert.equal(view.enabled, true);
  assert.deepEqual(view.effects, [4, 6, 12, 20]);
  assert.deepEqual(view.brightness, [1, 4, 5]);
  assert.deepEqual(view.speed, [3, 4]);
  assert.equal(view.color, false);
  assert.deepEqual(view.toggle, { kind: "lighting", on: false });
  // Sem acesso (pendente, bloqueado, sem leitura ou sem capacidade): nada.
  for (const blocked of [
    writeView(null),
    writeView(state({ access: null })),
    writeView(state({ enabled: false, access: null })),
  ]) {
    assert.equal(blocked.effects, null);
    assert.deepEqual(blocked.brightness, []);
    assert.deepEqual(blocked.speed, []);
    assert.equal(blocked.direction, false);
    assert.equal(blocked.color, false);
    assert.equal(blocked.palette, false);
    assert.equal(blocked.toggle, null);
  }
});

test("o interruptor religa só com um brilho positivo confirmado", () => {
  const dark = (restore) =>
    writeView(
      state({
        access: {
          ...spectrum,
          toggle: { lit: false, restore },
          locked: restore !== null,
        },
      }),
    ).toggle;
  assert.deepEqual(dark(4), { kind: "lighting", on: true });
  assert.equal(dark(null), null);
  // Apagado: parâmetros desabilitados, brilho exibe a referência de religar.
  const off = writeView(
    state({
      access: {
        ...spectrum,
        toggle: { lit: false, restore: 4 },
        locked: true,
      },
    }),
  );
  assert.equal(off.dark, true);
  assert.equal(off.restore, 4);
  const stuck = writeView(
    state({ access: { ...spectrum, toggle: { lit: false, restore: null } } }),
  );
  assert.equal(stuck.dark, false, "sem referência, o brilho segue disponível");
  const lit = writeView(state({ access: spectrum }));
  assert.equal(lit.dark, false);
  assert.equal(lit.restore, null);
  // Sólido apagado e religável: mesmo interruptor e mesmo bloqueio.
  const solid = writeView(
    state({
      access: {
        effects: [4, 6, 12, 20],
        brightness: [1, 2, 3, 4, 5],
        speed: [],
        color: true,
        toggle: { lit: false, restore: 5 },
        locked: true,
      },
    }),
  );
  assert.deepEqual(solid.toggle, { kind: "lighting", on: true });
  assert.equal(solid.dark, true);
  // Sem interruptor (efeito sem equivalência de zero): nunca bloqueia.
  const shadows = writeView(
    state({
      access: {
        effects: [4, 6, 12, 20],
        brightness: [],
        speed: [],
        color: false,
        toggle: null,
        locked: false,
      },
    }),
  );
  assert.equal(shadows.toggle, null);
  assert.equal(shadows.dark, false);
});

test("o bloqueio vem só do núcleo: a interface não deriva regra própria", () => {
  // Mesmo com o interruptor apagado e referência, sem `locked` nada bloqueia.
  const view = writeView(
    state({
      access: {
        ...spectrum,
        toggle: { lit: false, restore: 4 },
        locked: false,
      },
    }),
  );
  assert.equal(view.dark, false);
});

test("zero apaga onde o núcleo diz, pelo catálogo do núcleo", () => {
  assert.equal(zeroTurnsOff(4), true);
  assert.equal(zeroTurnsOff(6), true);
  assert.equal(zeroTurnsOff(20), true);
  assert.equal(zeroTurnsOff(19), false);
});

test("apagada sem referência para religar, o brilho pode escolher um nível", () => {
  const view = (toggle, locked = false) =>
    writeView(state({ access: { ...spectrum, toggle, locked } })).choosing;
  assert.equal(view({ lit: false, restore: null }), true);
  assert.equal(view({ lit: false, restore: 4 }, true), false);
  assert.equal(view({ lit: true, restore: null }), false);
  assert.equal(view(null), false);
  assert.equal(writeView(null).choosing, false);
});

test("rascunho, pendente e confirmado são distintos", () => {
  assert.equal(writeStatus(state({ access: spectrum })), null);
  assert.equal(writeStatus(state({ enabled: false })), null);
  const pending = writeStatus(
    state({ pending: { kind: "brightness", value: 4 } }),
  );
  assert.equal(pending.tone, "pending");
  assert.match(pending.text, /Aplicando/);
  const done = writeStatus(
    state({
      last: { kind: "confirmed", intent: { kind: "brightness", value: 4 } },
    }),
  );
  assert.equal(done, null);
  const simulated = writeStatus(
    state(
      {
        last: { kind: "confirmed", intent: { kind: "effect", id: 6 } },
      },
      confirmed("bench_fixture"),
    ),
  );
  assert.match(simulated.text, /simulada.*não foi alterado/);
  const refused = writeStatus(
    state({
      last: {
        kind: "refused",
        intent: { kind: "brightness", value: 4 },
        reason: "rate_limited",
      },
    }),
  );
  assert.equal(refused.tone, "refused");
  assert.equal(refused.notSent, true);
  const unconfirmed = writeStatus(
    state({
      last: {
        kind: "unconfirmed",
        intent: { kind: "color", r: 0, g: 0, b: 255 },
        fault: "readback",
      },
    }),
  );
  assert.equal(unconfirmed.tone, "failed");
});

test("auxiliar ausente e quarentena são avisados sem valores inventados", () => {
  const helper = readStatus(
    state({}, { kind: "refused", reason: "helper_unavailable" }),
  );
  assert.match(helper.text, /Auxiliar.*não instalado/);
  assert.equal(helper.retry, true);
  const blocked = readStatus(state({}, { kind: "quarantined" }));
  assert.match(blocked.text, /Reconecte o teclado/);
  assert.equal(blocked.retry, false);
});

test("as intenções saem só ao fim do gesto e por ação explícita", () => {
  const page = read("src/features/vata/page.tsx");
  const controls = read("src/features/vata/controls.tsx");
  // Sliders físicos usam onCommit; o rascunho do arraste fica no controle.
  assert.match(
    page,
    /onCommit=\{\(value\) =>\s*physical\.apply\(\{ kind: "brightness", value \}\)/s,
  );
  assert.match(
    page,
    /onCommit=\{\(value\) =>\s*physical\.apply\(\{ kind: "speed", value \}\)/s,
  );
  // O fim do gesto é exercitado em tests/dom/level-slider.test.mjs.
  assert.match(controls, /if \(drag !== value\) onCommit\?\.\(drag\)/);
  // A cor só sai pelo "Aplicar" do editor.
  assert.match(
    page,
    /onApply=\{\(next\) =>\s*reading\s*\? physical\.apply\(\{ kind: "color", \.\.\.next \}\)/s,
  );
  // Nada é aplicado por efeito colateral de montagem, foco ou reconexão.
  assert.ok(!/useEffect\([^]*?apply\(/.test(page));
  const client = read("src/features/vata/client.ts");
  assert.ok(
    !/useEffect\([^]*?"apply_vata"[^]*?\}, \[id, generation, enabled, read\]\)/.test(
      client,
    ),
  );
  // A paleta sai uma vez por clique, só numa posição diferente da atual.
  assert.match(
    page,
    /index !== draft\.palette &&\s*physical\.apply\(\{ kind: "palette", position: index \}\)/s,
  );
});
