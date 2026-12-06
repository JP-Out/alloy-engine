import assert from "node:assert/strict";
import { test } from "node:test";
import { acceptsAstroSnapshot } from "../src/features/astro/model.ts";
import { ASTRO_AUDIO_UPDATE_INTERVAL_MS } from "../src/lib/contracts.ts";
import { AstroRequests } from "../src/features/astro/requests.ts";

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

function fixture() {
  let time = 0;
  let visible = true;
  let serial = 0;
  const tasks = new Map();
  const requests = new AstroRequests(
    ASTRO_AUDIO_UPDATE_INTERVAL_MS,
    {
      now: () => time,
      schedule(task, delay) {
        const id = ++serial;
        tasks.set(id, { task, at: time + delay });
        return id;
      },
      cancel: (id) => tasks.delete(id),
    },
    () => visible,
  );
  requests.setView("controls");
  return {
    requests,
    now: () => time,
    hideDocument: () => (visible = false),
    advance: (next) => {
      for (const [id, { task, at }] of Array.from(tasks)) {
        if (at > next || !tasks.delete(id)) continue;
        time = at;
        task();
      }
      time = next;
    },
  };
}

test("ASTRO coordena dois sliders com IPC atrasado e envia os últimos valores a até 20 Hz", async () => {
  const { requests, now, advance } = fixture();
  const ipc = Promise.withResolvers();
  let revision = 10;
  const sent = [];
  const gain = (role, value, gate) =>
    requests.submit("controls", role, true, async () => {
      sent.push([role, value, now(), revision]);
      if (gate) await gate;
      revision += 1;
      return true;
    });
  const game = gain("game", 10, ipc.promise);
  const obsoleteChat = gain("chat", 20);
  const obsoleteGame = gain("game", 30);
  const chat = gain("chat", 73);
  const finalGame = gain("game", 85);
  assert.equal(await obsoleteChat, false);
  assert.equal(await obsoleteGame, false);
  advance(40);
  assert.deepEqual(sent, [["game", 10, 0, 10]]);
  ipc.resolve();
  assert.equal(await game, true);
  advance(49);
  assert.equal(sent.length, 1);
  advance(50);
  assert.equal(await chat, true);
  advance(99);
  assert.equal(sent.length, 2);
  advance(100);
  assert.equal(await finalGame, true);
  assert.deepEqual(sent, [
    ["game", 10, 0, 10],
    ["chat", 73, 50, 11],
    ["game", 85, 100, 12],
  ]);
});

test("ASTRO limpa a fila em Configurações globais e aceita somente uma nova intenção ao retornar", async () => {
  const { requests, advance } = fixture();
  const ipc = Promise.withResolvers();
  const sent = [];
  let confirmed = 10;
  const first = requests.submit("controls", "game", true, async (isCurrent) => {
    sent.push("primeiro Game");
    assert.equal(isCurrent(), true);
    await ipc.promise;
    assert.equal(isCurrent(), false);
    confirmed = 11;
    return true;
  });
  const pending = requests.submit("controls", "chat", true, async () => {
    sent.push("Chat anterior");
    return true;
  });
  requests.setView(null);
  assert.equal(await pending, false);
  assert.equal(
    await requests.submit("controls", "mic", true, async () => {
      sent.push("microfone da tela oculta");
      return true;
    }),
    false,
  );
  requests.setView("controls");
  const current = requests.submit("controls", "mic_mute", false, async () => {
    assert.equal(confirmed, 11);
    sent.push("novo mute");
    return true;
  });
  advance(100);
  assert.deepEqual(sent, ["primeiro Game"]);
  ipc.resolve();
  assert.equal(await first, false);
  assert.equal(await current, true);
  assert.deepEqual(sent, ["primeiro Game", "novo mute"]);
});

test("ASTRO invalida o temporizador ao trocar de visualização e verifica se o documento está visível", async () => {
  const { requests, advance, hideDocument } = fixture();
  const obsolete = [];
  await requests.submit("controls", "game", true, async () => true);
  const old = requests.submit("controls", "chat", true, async () => {
    obsolete.push("Controles");
    return true;
  });
  requests.setView("settings");
  assert.equal(await old, false);
  assert.equal(
    await requests.submit("settings", "alerts", false, async () => true),
    true,
  );
  requests.setView("controls");
  const waiting = requests.submit("controls", "game", true, async () => {
    obsolete.push("documento oculto");
    return true;
  });
  hideDocument();
  advance(50);
  assert.equal(await waiting, false);
  assert.deepEqual(obsolete, []);
});

test("ASTRO cancela um controle sem retirar outro e invalida rascunhos após resposta incerta", async () => {
  const { requests } = fixture();
  const ipc = Promise.withResolvers();
  const sent = [];
  const active = requests.submit("controls", "game", true, async () => {
    await ipc.promise;
    requests.invalidate();
    return false;
  });
  const escape = requests.submit("controls", "chat", true, async () => {
    sent.push("controle cancelado");
    return true;
  });
  const other = requests.submit("controls", "mic", true, async () => {
    sent.push("não deve chegar após resultado incerto");
    return true;
  });
  requests.cancel("chat");
  assert.equal(await escape, false);
  ipc.resolve();
  assert.equal(await active, false);
  assert.equal(await other, false);
  assert.deepEqual(sent, []);
});
