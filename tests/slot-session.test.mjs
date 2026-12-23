// REF-013/017 e REF-056: escrita em tempo real, troca e gravação dos slots do
// A50 num headset simulado. Nenhum comando sai daqui para um aparelho.
import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { EqualizerLibrary } from "../src/features/astro/equalizer/model.ts";
import { SlotSession } from "../src/features/astro/equalizer/slot-session.ts";

const bands = (gainDb = 0) =>
  [0, 1, 2, 3, 4].map((i) => ({
    index: i + 1,
    kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
    gainDb: i === 0 ? gainDb : 0,
    frequencyHz: 500,
    bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
  }));
const preset = {
  id: "custom",
  origin: "custom",
  name: "Rock",
  schemaVersion: 1,
  revision: 1,
  bands: bands(5),
};
const device = {
  id: "a50",
  generation: 1,
  hidGeneration: 1,
  connection: "connected",
  access: "permitted_by_metadata",
};
const empty = { native: [], slots: [] };
const wait = (time = 0) => new Promise((resolve) => setTimeout(resolve, time));

let stop = () => {};
afterEach(() => stop());

/** Headset simulado: confere a revisão e responde com a releitura. */
async function connect(reply = () => null, onRead) {
  const slot = (name) => ({
    active: { name, bands: bands() },
    saved: { name, bands: bands() },
  });
  const headset = {
    activeSlot: 2,
    slots: [slot("GAME"), slot("MUSIC"), slot("VOICE")],
  };
  let revision = 1;
  const calls = [];
  const view = (fields = {}) => ({
    availability: "available",
    memory: structuredClone(headset),
    revision: ++revision,
    writable: true,
    savable: true,
    saveBlock: null,
    savePending: null,
    recovery: null,
    recordFailure: null,
    firmwareUnvalidated: false,
    physicalSafety: { state: "ready" },
    ...fields,
  });
  let names = [null, "Meu", null];
  const library = new EqualizerLibrary({
    list: async () => [],
    edit: () => assert.fail("um slot não é um preset"),
  });
  const api = {
    read: async () => (await onRead?.({ headset, view })) || view(),
    change: async (_id, _generation, _hid, expected, intent) => {
      assert.equal(expected, revision, "escreve sobre a última leitura");
      calls.push(intent);
      await wait(1);
      const other = await reply(intent, { headset, view, calls });
      if (other) return other;
      if (intent.kind === "activate") headset.activeSlot = intent.slot;
      const target = headset.slots[intent.slot - 1];
      if (intent.kind === "apply_bands") target.active.bands = intent.bands;
      if (intent.kind === "save") target.saved = structuredClone(target.active);
      return view();
    },
    simulate: () => assert.fail("sessão física"),
    names: async () => names,
    rename: async (_id, target, name) =>
      (names = names.map((old, i) => (i === target - 1 ? name : old))),
    errorText: () => "falha",
  };
  const session = new SlotSession(library, device, false, api);
  stop = session.start();
  await session.read();
  const id = (target) => `${session.prefix}${target}`;
  // O slot em uso, aberto no editor.
  library.select(id(2));
  return {
    session,
    library,
    headset,
    calls,
    id,
    selected: () => session.slotOf(library.snapshot().selected),
    gain: (target) => library.get(id(target)).draft[0].gainDb,
    edit(target, gainDb) {
      library.previewBand(id(target), 0, { gainDb });
      library.finish(id(target));
    },
  };
}

const gains = (calls) =>
  calls.map(({ slot, bands: [first] }) => [slot, first.gainDb]);

test("um ajuste contínuo envia uma escrita por vez e sempre o valor final", async () => {
  let writing = 0;
  const { edit, calls, headset, gain, session } = await connect(async () => {
    assert.equal(++writing, 1, "uma escrita por vez");
    await wait(20);
    writing -= 1;
    return null;
  });
  for (let value = 1; value <= 7; value += 1) {
    edit(2, value);
    await wait(10);
  }
  await wait(450);
  assert.ok(calls.length <= 3, `${calls.length} escritas`);
  assert.deepEqual(gains(calls).at(-1), [2, 7]);
  assert.equal(headset.slots[1].active.bands[0].gainDb, 7);
  assert.equal(gain(2), 7);
  assert.equal(headset.slots[1].saved.bands[0].gainDb, 0, "sem gravar");
  assert.equal(session.snapshot().error, null);
});

test("trocar de slot leva a edição de cada um ao slot certo", async () => {
  const { edit, headset, session, selected, calls } = await connect();
  edit(2, -4);
  await session.open(1);
  assert.equal(selected(), 1);
  edit(1, 3);
  await wait(300);
  assert.deepEqual(
    calls.map(({ kind, slot }) => [kind, slot]),
    [
      ["apply_bands", 2],
      ["activate", 1],
      ["apply_bands", 1],
    ],
  );
  assert.equal(headset.slots[1].active.bands[0].gainDb, -4);
  assert.equal(headset.slots[0].active.bands[0].gainDb, 3);
});

test("a troca no botão do headset não leva a edição ao slot que saiu de uso", async () => {
  let once = true;
  const { edit, calls, headset, gain, session, selected } = await connect(
    (_intent, sim) => {
      if (!once) return null;
      once = false;
      sim.headset.activeSlot = 3;
      return sim.view({ availability: "stale", memory: null });
    },
  );
  edit(2, 5);
  await wait(300);
  assert.deepEqual(gains(calls), [[2, 5]], "não reenvia ao slot 02");
  assert.equal(headset.slots[1].active.bands[0].gainDb, 0);
  assert.equal(gain(2), 0);
  assert.equal(selected(), 3, "o editor abre o slot que está tocando");
  assert.match(session.snapshot().error, /não foi aplicada/);
  edit(3, 1);
  await wait(300);
  assert.deepEqual(gains(calls).at(-1), [3, 1]);
  assert.equal(session.snapshot().error, null);
});

test("um conflito sem troca de slot reenvia a edição uma vez", async () => {
  let once = true;
  const { edit, calls, gain, session } = await connect((_intent, { view }) => {
    if (!once) return null;
    once = false;
    return view({ availability: "stale", memory: null });
  });
  edit(2, 5);
  await wait(400);
  assert.deepEqual(gains(calls), [
    [2, 5],
    [2, 5],
  ]);
  assert.equal(gain(2), 5);
  assert.equal(session.snapshot().error, null);
});

test("o editor acompanha o botão do headset e guarda o ajuste em andamento", async () => {
  const { edit, headset, gain, session, selected, library, id, calls } =
    await connect();
  edit(2, 2);
  await wait(50);
  // Arraste ainda sem soltar: o valor já foi ouvido no headset.
  library.previewBand(id(2), 0, { gainDb: 6 });
  await wait(300);
  headset.activeSlot = 1;
  await session.read();
  assert.equal(selected(), 1);
  assert.equal(gain(2), 6);
  library.cancelGesture(id(2));
  assert.equal(headset.slots[1].active.bands[0].gainDb, 6);
  // Uma edição atrasada do slot que saiu de uso não chega ao headset.
  const sent = calls.length;
  edit(2, -7);
  await wait(250);
  assert.equal(calls.length, sent);
  assert.equal(gain(2), 6);
});

test("com um preset aberto, a troca no headset não muda o editor", async () => {
  const { headset, session, library } = await connect();
  library.accept({ ...preset, id: "rock" }, true);
  headset.activeSlot = 3;
  await session.read();
  assert.equal(session.snapshot().inUse, 3);
  assert.equal(library.snapshot().selected, "rock");
});

test("aplicar um preset vai ao slot em uso e abre esse slot", async () => {
  const { headset, session, library, selected, id } = await connect();
  library.accept({ ...preset, id: "rock" }, true);
  session.applyPreset(1, preset.bands);
  assert.equal(library.snapshot().selected, "rock", "só o slot em uso recebe");
  session.applyPreset(2, preset.bands);
  assert.equal(selected(), 2);
  await wait(50);
  assert.equal(headset.slots[1].active.bands[0].gainDb, 5);
  library.undo(id(2));
  await wait(300);
  assert.equal(headset.slots[1].active.bands[0].gainDb, 0);
});

test("abrir um slot o ativa; o que já está em uso só abre", async () => {
  const { session, selected, calls, library } = await connect();
  library.accept({ ...preset, id: "rock" }, true);
  await session.open(2);
  assert.equal(selected(), 2);
  assert.equal(calls.length, 0);
  const opening = session.open(3);
  assert.equal(selected(), 3);
  assert.equal(session.snapshot().activating, 3);
  assert.equal(session.snapshot().inUse, 2, "só muda depois da confirmação");
  await session.open(1);
  await opening;
  assert.deepEqual(calls, [{ kind: "activate", slot: 3 }]);
  assert.equal(session.snapshot().activating, null);
  assert.equal(session.snapshot().inUse, 3);
});

for (const [name, reply] of [
  [
    "sem confirmação",
    (_intent, { view }) =>
      view({ availability: "communication_failure", memory: null }),
  ],
  [
    "com erro",
    () => {
      throw new Error("falha");
    },
  ],
])
  test(`troca ${name}: o editor volta ao slot em uso, sem repetir`, async () => {
    const { session, selected, calls } = await connect(
      (intent, sim) => intent.kind === "activate" && reply(intent, sim),
    );
    await session.open(3);
    assert.equal(calls.length, 1);
    assert.equal(selected(), 2);
    const { notActivated, inUse, error } = session.snapshot();
    assert.deepEqual(notActivated, { slot: 3, inUse: 2 });
    assert.equal(inUse, 2);
    assert.equal(error, null);
    await session.read();
    assert.equal(session.snapshot().notActivated, null);
  });

test("um conflito com o botão do headset não é apresentado como uma troca que falhou", async () => {
  const { session, selected, calls } = await connect(
    (_intent, { headset, view }) => {
      headset.activeSlot = 1;
      return view({ availability: "stale", memory: null });
    },
  );
  await session.open(3);
  assert.equal(calls.length, 1, "sem repetir a troca");
  assert.deepEqual(session.snapshot().notActivated, {
    slot: 3,
    inUse: 1,
    moved: true,
  });
  assert.equal(selected(), 1);
});

test("troca que a releitura confirma não é tratada como falha", async () => {
  const { session, selected } = await connect((intent, { headset, view }) => {
    headset.activeSlot = intent.slot;
    return view({ availability: "communication_failure", memory: null });
  });
  await session.open(3);
  assert.equal(session.snapshot().notActivated, null);
  assert.equal(session.snapshot().inUse, 3);
  assert.equal(selected(), 3);
});

test("um clique logo após uma leitura instável relê e ativa o slot", async () => {
  let unstable = false;
  const { session, selected, headset, calls } = await connect(
    undefined,
    ({ view }) => unstable && view({ availability: "stale", memory: null }),
  );
  headset.activeSlot = 1;
  unstable = true;
  await session.read();
  unstable = false;
  await session.open(3);
  assert.deepEqual(calls, [{ kind: "activate", slot: 3 }]);
  assert.equal(session.snapshot().inUse, 3);
  assert.equal(selected(), 3);
});

for (const failure of [
  "stale",
  "permission_denied",
  "communication_failure",
  "erro",
])
  test(`sem uma releitura confirmada (${failure}), o clique não envia nada`, async () => {
    let availability = null;
    const { session, calls } = await connect(undefined, ({ view }) => {
      if (availability === "erro") throw new Error("falha");
      return availability && view({ availability, memory: null });
    });
    availability = "stale";
    await session.read();
    availability = failure;
    await session.open(3);
    assert.equal(calls.length, 0);
    assert.deepEqual(session.snapshot().notActivated, { slot: 3, inUse: null });
    assert.equal(session.snapshot().busy, null);
    assert.equal(session.snapshot().activating, null);
  });

test("sem confirmar o slot em uso, nada é editado até uma leitura dar certo", async () => {
  let offline = false;
  const { session, selected, edit, calls } = await connect(
    (_intent, { view }) => {
      offline = true;
      return view({ availability: "communication_failure", memory: null });
    },
    ({ view }) =>
      offline && view({ availability: "communication_failure", memory: null }),
  );
  await session.open(3);
  assert.deepEqual(session.snapshot().notActivated, { slot: 3, inUse: null });
  assert.equal(session.snapshot().inUse, null);
  assert.equal(session.writable, false);
  edit(3, 4);
  await wait(250);
  assert.equal(calls.length, 1);
  offline = false;
  await session.read();
  assert.equal(session.snapshot().notActivated, null);
  assert.equal(selected(), 2, "abre o slot que está em uso");
  assert.equal(session.writable, true);
});

test("uma escrita não confirmada não se repete e o editor volta ao headset", async () => {
  const { edit, calls, gain, session } = await connect((_intent, { view }) =>
    view({ availability: "communication_failure", memory: null }),
  );
  edit(2, 5);
  await wait(300);
  assert.equal(calls.length, 1);
  assert.equal(gain(2), 0);
  assert.match(session.snapshot().error, /não foi aplicada/);
});

test("um conflito repetido desiste depois de um reenvio", async () => {
  const { edit, calls, gain } = await connect((_intent, { view }) =>
    view({ availability: "stale", memory: null }),
  );
  edit(2, 5);
  await wait(500);
  assert.equal(calls.length, 2);
  assert.equal(gain(2), 0);
});

test("ativar e gravar esperam a última edição e travam o editor até a releitura", async () => {
  const { edit, calls, headset, gain, session } = await connect();
  edit(2, 2);
  const saving = session.save(2);
  assert.equal(session.snapshot().busy, "save");
  edit(2, 7);
  await saving;
  assert.deepEqual(
    calls.map(({ kind }) => kind),
    ["apply_bands", "save"],
  );
  assert.deepEqual(calls[1].accepted, empty);
  assert.equal(headset.slots[1].saved.bands[0].gainDb, 2);
  assert.equal(session.snapshot().saved, 2);
  assert.equal(session.snapshot().busy, null);
  assert.equal(gain(2), 2, "o editor mostra o que está no headset");
  await session.open(3);
  assert.equal(headset.activeSlot, 3);
  assert.equal(session.snapshot().saved, null);
});

test("outros ajustes pendentes pedem aceite antes de gravar", async () => {
  const pending = {
    native: [{ setting: "sidetone", active: 100, saved: 0 }],
    slots: [1],
  };
  const { edit, calls, session } = await connect((intent, { view }) =>
    intent.kind === "save" && !intent.accepted.slots.length
      ? view({ saveBlock: "confirmation_required", savePending: pending })
      : null,
  );
  edit(2, 2);
  await session.save(2);
  assert.deepEqual(session.snapshot().confirming, { slot: 2, pending });
  assert.equal(session.snapshot().saved, null);
  session.cancelSave();
  assert.equal(session.snapshot().confirming, null);
  assert.equal(calls.length, 2, "cancelar não envia nada");
  await session.save(2);
  await session.save(2, pending);
  assert.deepEqual(calls.at(-1).accepted, pending);
  assert.equal(session.snapshot().confirming, null);
  assert.equal(session.snapshot().saved, 2);
});

test("uma gravação não confirmada mantém a alteração e permite tentar de novo", async () => {
  let fail = true;
  const { edit, session, gain } = await connect((intent, { view }) =>
    intent.kind === "save" && fail
      ? view({ saveBlock: "not_persisted" })
      : null,
  );
  edit(2, 4);
  await session.save(2);
  assert.equal(session.snapshot().failed, 2);
  assert.equal(gain(2), 4);
  assert.equal(session.writable, true);
  fail = false;
  await session.save(2);
  assert.equal(session.snapshot().failed, null);
  assert.equal(session.snapshot().saved, 2);
});

test("com o headset sem responder, a tela aberta lê de novo de tempos em tempos", async (t) => {
  globalThis.document = { visibilityState: "visible" };
  t.after(() => delete globalThis.document);
  let away = false;
  let reads = 0;
  const { session, calls } = await connect(undefined, ({ view }) => {
    reads += 1;
    return (
      away && view({ availability: "temporarily_unavailable", memory: null })
    );
  });
  away = true;
  await session.read();
  away = false;
  const before = reads;
  await wait(2100);
  assert.equal(reads, before, "espera o intervalo entre as tentativas");
  assert.equal(session.writable, false);
  const now = performance.now.bind(performance);
  t.mock.method(performance, "now", () => now() + 10_000);
  await wait(2100);
  assert.equal(reads, before + 1);
  assert.equal(session.writable, true);
  assert.equal(calls.length, 0);
});

test("renomear guarda o nome no Alloy, sem escrever no headset", async () => {
  const { session, library, id, calls, headset } = await connect();
  assert.equal(library.get(id(2)).preset.name, "Meu");
  await session.rename(2, null);
  assert.equal(library.get(id(2)).preset.name, "MUSIC");
  await session.rename(1, "Jogos à noite");
  assert.equal(library.get(id(1)).preset.name, "Jogos à noite");
  assert.equal(headset.slots[0].active.name, "GAME");
  assert.equal(calls.length, 0);
});
