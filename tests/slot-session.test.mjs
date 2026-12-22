// REF-013/017: escrita em tempo real, ativação e gravação dos slots do A50 num
// headset simulado. Nenhum comando sai daqui para um aparelho.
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
async function connect(reply = () => null) {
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
    read: async () => view(),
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
  return {
    session,
    library,
    headset,
    calls,
    id,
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
    edit(1, value);
    await wait(10);
  }
  await wait(450);
  assert.ok(calls.length <= 3, `${calls.length} escritas`);
  assert.deepEqual(gains(calls).at(-1), [1, 7]);
  assert.equal(headset.slots[0].active.bands[0].gainDb, 7);
  assert.equal(gain(1), 7);
  assert.equal(headset.slots[0].saved.bands[0].gainDb, 0, "sem gravar");
  assert.equal(session.snapshot().error, null);
});

test("editar dois slots em seguida leva os dois ao headset", async () => {
  const { edit, headset } = await connect();
  edit(1, 3);
  edit(2, -4);
  await wait(300);
  assert.equal(headset.slots[0].active.bands[0].gainDb, 3);
  assert.equal(headset.slots[1].active.bands[0].gainDb, -4);
});

test("uma troca de slot no botão do headset não perde a edição", async () => {
  let once = true;
  const { edit, calls, headset, gain, session } = await connect(
    (_intent, sim) => {
      if (!once) return null;
      once = false;
      sim.headset.activeSlot = 3;
      return sim.view({ availability: "stale", memory: null });
    },
  );
  edit(1, 5);
  await wait(300);
  assert.deepEqual(gains(calls), [
    [1, 5],
    [1, 5],
  ]);
  assert.equal(headset.activeSlot, 3);
  assert.equal(gain(1), 5);
  assert.equal(session.snapshot().error, null);
});

test("uma escrita não confirmada não se repete e o editor volta ao headset", async () => {
  const { edit, calls, gain, session } = await connect((_intent, { view }) =>
    view({ availability: "communication_failure", memory: null }),
  );
  edit(1, 5);
  await wait(300);
  assert.equal(calls.length, 1);
  assert.equal(gain(1), 0);
  assert.match(session.snapshot().error, /não foi aplicada/);
});

test("um conflito repetido desiste depois de um reenvio", async () => {
  const { edit, calls, gain } = await connect((_intent, { view }) =>
    view({ availability: "stale", memory: null }),
  );
  edit(1, 5);
  await wait(500);
  assert.equal(calls.length, 2);
  assert.equal(gain(1), 0);
});

test("ativar e gravar esperam a última edição e travam o editor até a releitura", async () => {
  const { edit, calls, headset, gain, session } = await connect();
  edit(1, 2);
  const saving = session.save(1);
  assert.equal(session.snapshot().busy, "save");
  edit(1, 7);
  await saving;
  assert.deepEqual(
    calls.map(({ kind }) => kind),
    ["apply_bands", "save"],
  );
  assert.deepEqual(calls[1].accepted, empty);
  assert.equal(headset.slots[0].saved.bands[0].gainDb, 2);
  assert.equal(session.snapshot().saved, 1);
  assert.equal(session.snapshot().busy, null);
  assert.equal(gain(1), 2, "o editor mostra o que está no headset");
  await session.activate(3);
  assert.equal(headset.activeSlot, 3);
  assert.equal(session.snapshot().saved, null);
});

test("outros ajustes pendentes pedem aceite antes de gravar", async () => {
  const pending = {
    native: [{ setting: "sidetone", active: 100, saved: 0 }],
    slots: [2],
  };
  const { edit, calls, session } = await connect((intent, { view }) =>
    intent.kind === "save" && !intent.accepted.slots.length
      ? view({ saveBlock: "confirmation_required", savePending: pending })
      : null,
  );
  edit(1, 2);
  await session.save(1);
  assert.deepEqual(session.snapshot().confirming, { slot: 1, pending });
  assert.equal(session.snapshot().saved, null);
  session.cancelSave();
  assert.equal(session.snapshot().confirming, null);
  assert.equal(calls.length, 2, "cancelar não envia nada");
  await session.save(1);
  await session.save(1, pending);
  assert.deepEqual(calls.at(-1).accepted, pending);
  assert.equal(session.snapshot().confirming, null);
  assert.equal(session.snapshot().saved, 1);
});

test("uma gravação não confirmada mantém a alteração e permite tentar de novo", async () => {
  let fail = true;
  const { edit, session, gain } = await connect((intent, { view }) =>
    intent.kind === "save" && fail
      ? view({ saveBlock: "not_persisted" })
      : null,
  );
  edit(3, 4);
  await session.save(3);
  assert.equal(session.snapshot().failed, 3);
  assert.equal(gain(3), 4);
  assert.equal(session.writable, true);
  fail = false;
  await session.save(3);
  assert.equal(session.snapshot().failed, null);
  assert.equal(session.snapshot().saved, 3);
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
