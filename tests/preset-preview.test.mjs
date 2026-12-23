// REF-060: prévia do preset no slot em uso, num headset simulado que guarda as
// bandas do slot como o backend. Nenhum comando sai daqui para um aparelho.
import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { previewAccess } from "../src/features/astro/equalizer/memory-state.ts";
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
const preset = (id, gainDb, origin = "factory") => ({
  id,
  origin,
  name: id.toUpperCase(),
  schemaVersion: 1,
  revision: 1,
  bands: bands(gainDb),
});
const device = {
  id: "a50",
  generation: 1,
  hidGeneration: 1,
  connection: "connected",
  headset: "connected",
  access: "permitted_by_metadata",
};
const wait = (time = 0) => new Promise((resolve) => setTimeout(resolve, time));

const started = [];
afterEach(() => started.splice(0).forEach((stop) => stop()));

/** O slot 02 em uso tem uma edição não gravada: ativo −3, gravado 0. */
async function connect({ reply, demo = false, read = true } = {}) {
  const slot = (name, gain = 0) => ({
    active: { name, bands: bands(gain) },
    saved: { name, bands: bands() },
  });
  const headset = {
    activeSlot: 2,
    slots: [slot("GAME", 1), slot("MUSIC", -3), slot("VOICE", 2)],
  };
  const sim = { headset, preview: null, calls: [], offline: null };
  let revision = 1;
  const view = (fields = {}) => ({
    availability: "available",
    memory: structuredClone(headset),
    revision: ++revision,
    writable: !demo,
    savable: true,
    saveBlock: null,
    savePending: null,
    recovery: null,
    preview: structuredClone(sim.preview),
    recordFailure: null,
    firmwareUnvalidated: false,
    physicalSafety: { state: "ready" },
    ...fields,
  });
  sim.view = view;
  sim.fail = (availability = "communication_failure") =>
    view({ availability, memory: null, revision: null });
  const change = async (expected, intent) => {
    if (!["end_preview", "restore_preview"].includes(intent.kind))
      assert.equal(expected, revision, "escreve sobre a última leitura");
    sim.calls.push(intent);
    await wait(1);
    const other = await reply?.(intent, sim);
    if (other) return other;
    const at = (number) => headset.slots[number - 1].active;
    switch (intent.kind) {
      case "preview":
        assert.equal(intent.slot, headset.activeSlot);
        sim.preview = {
          slot: intent.slot,
          preset: intent.preset,
          original: sim.preview?.original ?? at(intent.slot).bands,
          live: true,
        };
        at(intent.slot).bands = intent.bands;
        break;
      case "end_preview":
        // Só o pedido do usuário escreve sobre uma prévia interrompida.
        if (sim.preview && !sim.preview.live) break;
        if (sim.preview) at(sim.preview.slot).bands = sim.preview.original;
        sim.preview = null;
        break;
      case "restore_preview":
        at(sim.preview.slot).bands = sim.preview.original;
        sim.preview = null;
        break;
      case "keep_preview":
        assert.ok(sim.preview?.live);
        sim.preview = null;
        break;
      default:
        assert.ok(!sim.preview?.live, `${intent.kind} durante a prévia`);
        if (intent.kind === "activate") headset.activeSlot = intent.slot;
        if (intent.kind === "apply_bands") at(intent.slot).bands = intent.bands;
    }
    return view();
  };
  const library = new EqualizerLibrary({
    list: async () => [
      preset("pro", 5),
      preset("media", 7),
      preset("rock", 4, "custom"),
    ],
    edit: async ({ preset: { id, expectedRevision }, bands }) => ({
      ...preset(id, 0, "custom"),
      revision: expectedRevision + 1,
      bands,
    }),
  });
  await library.load();
  const create = () =>
    new SlotSession(library, device, demo, {
      read: async () => {
        // Como no headset, a leitura espera a devolução em andamento.
        await sim.returning;
        return sim.offline ?? view();
      },
      change: (_id, _generation, _hid, expected, intent) =>
        demo ? assert.fail("simulação") : change(expected, intent),
      simulate: (_id, _generation, expected, intent) =>
        demo ? change(expected, intent) : assert.fail("sessão física"),
      names: async () => [null, null, null],
      rename: () => assert.fail("sem renomear"),
      errorText: () => "falha",
    });
  const session = create();
  const end = session.start();
  started.push(end);
  /** Sai da tela, onde o backend devolve o slot, e volta a ela. */
  const reenter = (interrupted = false, delay = 0) => {
    end();
    const giveBack = () => {
      if (!sim.preview) return;
      headset.slots[sim.preview.slot - 1].active.bands = sim.preview.original;
      sim.preview = null;
    };
    if (interrupted) sim.preview.live = false;
    else if (delay) sim.returning = wait(delay).then(giveBack);
    else giveBack();
    const next = create();
    started.push(next.start());
    return next;
  };
  if (read) await session.read();
  return {
    ...sim,
    sim,
    end,
    reenter,
    session,
    library,
    id: (target) => `${session.prefix}${target}`,
    selected: () => library.snapshot().selected,
    /** Ganho que o slot toca agora. */
    sound: (target = 2) => headset.slots[target - 1].active.bands[0].gainDb,
    kinds: () => sim.calls.map(({ kind }) => kind),
  };
}

/** Tudo como antes da prévia, com a edição não gravada do slot 02. */
function returned({ session, headset, sim, library, id }) {
  assert.deepEqual(
    headset.slots.map(({ active }) => active.bands[0].gainDb),
    [1, -3, 2],
  );
  assert.equal(headset.slots[1].saved.bands[0].gainDb, 0, "nada foi gravado");
  assert.equal(sim.preview, null);
  assert.equal(session.snapshot().preview, null);
  assert.equal(session.snapshot().busy, null);
  assert.equal(library.get(id(2)).draft[0].gainDb, -3);
}

test("abrir a tela não toca nada; cada clique troca o som do slot em uso", async () => {
  const bench = await connect();
  const { session, sound, calls, library } = bench;
  await wait(50);
  assert.equal(calls.length, 0);
  session.listen("pro");
  assert.deepEqual(session.snapshot().preview, { slot: 2, id: "pro" });
  await wait(30);
  assert.equal(sound(), 5);
  session.listen("media");
  await wait(250);
  assert.equal(sound(), 7);
  assert.equal(session.snapshot().preview.id, "media");
  // O cartão continua descrevendo o slot de antes, com a edição dele.
  assert.equal(session.snapshot().memory.slots[1].active.bands[0].gainDb, -3);
  library.previewBand("media", 0, { gainDb: 2 });
  await wait(250);
  assert.equal(sound(), 2, "mexer na banda muda o som");
  library.finish("media");
  library.undo("media");
  await wait(250);
  assert.equal(sound(), 7);
  await session.endPreview();
  returned(bench);
  assert.equal(bench.selected(), bench.id(2), "o slot volta ao editor");
  assert.ok(!bench.kinds().includes("save"));
});

test("cliques seguidos terminam no último preset, uma escrita por vez", async () => {
  let writing = 0;
  const { session, sound, calls } = await connect({
    reply: async () => {
      assert.equal(++writing, 1);
      await wait(20);
      writing -= 1;
    },
  });
  for (const id of ["pro", "media", "rock", "pro", "media"]) {
    session.listen(id);
    await wait(5);
  }
  await wait(500);
  assert.equal(sound(), 7);
  assert.ok(calls.length <= 3, `${calls.length} escritas`);
});

test("encerrar durante a primeira escrita devolve o slot", async () => {
  const bench = await connect({ reply: () => wait(40) });
  bench.session.listen("pro");
  await wait(10);
  await bench.session.endPreview();
  returned(bench);
  assert.deepEqual(bench.kinds(), ["preview", "end_preview"]);
});

test("a edição ainda a caminho do slot é a que volta", async () => {
  const { session, library, id, sound } = await connect();
  library.select(id(2));
  library.previewBand(id(2), 0, { gainDb: 6 });
  library.finish(id(2));
  session.listen("pro");
  await wait(300);
  assert.equal(sound(), 5);
  await session.endPreview();
  assert.equal(sound(), 6);
  assert.equal(library.get(id(2)).draft[0].gainDb, 6);
  library.undo(id(2));
  await wait(250);
  assert.equal(sound(), -3, "o histórico do slot continua valendo");
});

test("aplicar fica com o preset, sem gravar, e o Desfazer volta ao slot", async () => {
  const { session, library, id, sound, headset, selected, kinds } =
    await connect();
  session.listen("pro");
  await wait(30);
  library.previewBand("pro", 0, { gainDb: 6 });
  await session.keepPreview();
  assert.equal(sound(), 6, "inclui o último ajuste");
  assert.equal(headset.slots[1].saved.bands[0].gainDb, 0);
  assert.equal(session.snapshot().preview, null);
  assert.equal(selected(), id(2));
  assert.equal(library.get(id(2)).preset.name, "MUSIC", "o nome não muda");
  assert.deepEqual(kinds(), ["preview", "preview", "keep_preview"]);
  library.undo(id(2));
  await wait(250);
  assert.equal(sound(), -3);
});

test("aplicar outro preset pelo menu durante a prévia leva o escolhido", async () => {
  const { session, library, id, sound } = await connect();
  session.listen("pro");
  await wait(30);
  await session.keepPreview("media");
  assert.equal(sound(), 7);
  library.undo(id(2));
  await wait(250);
  assert.equal(sound(), -3, "volta ao slot, e não ao preset anterior");
});

test("clicar no slot em prévia encerra; em outro, devolve e só então ativa", async () => {
  const bench = await connect();
  bench.session.listen("pro");
  await wait(30);
  await bench.session.open(2);
  returned(bench);
  bench.session.listen("pro");
  await wait(250);
  await bench.session.open(3);
  returned(bench);
  assert.equal(bench.headset.activeSlot, 3);
  assert.equal(bench.selected(), bench.id(3));
  assert.deepEqual(bench.kinds().slice(-2), ["end_preview", "activate"]);
});

test("o botão do headset encerra a prévia e o editor abre o novo slot", async () => {
  const bench = await connect();
  bench.session.listen("pro");
  await wait(30);
  bench.headset.activeSlot = 1;
  await bench.session.read();
  await wait(20);
  returned(bench);
  assert.equal(bench.headset.activeSlot, 1);
  assert.equal(bench.selected(), bench.id(1));
});

test("o botão do headset durante uma troca de preset não leva o preset junto", async () => {
  let once = true;
  const bench = await connect({
    reply: (intent, sim) => {
      if (intent.preset !== "MEDIA" || !once) return null;
      once = false;
      sim.headset.activeSlot = 3;
      return sim.fail("stale");
    },
  });
  bench.session.listen("pro");
  await wait(30);
  bench.session.listen("media");
  await wait(400);
  returned(bench);
  assert.equal(bench.selected(), bench.id(3));
  assert.equal(bench.session.snapshot().error, null);
});

test("uma prévia que não começa devolve o slot e avisa", async () => {
  const bench = await connect({
    reply: (intent, sim) => intent.kind === "preview" && sim.fail(),
  });
  bench.session.listen("pro");
  await wait(300);
  returned(bench);
  assert.match(bench.session.snapshot().error, /confirmar/);
  assert.equal(bench.kinds().filter((kind) => kind === "preview").length, 1);
});

for (const [name, act] of [
  ["encerrar", (session) => session.endPreview()],
  ["aplicar", (session) => session.keepPreview()],
  ["trocar de slot", (session) => session.open(3)],
])
  test(`queda ao ${name}: nada se repete e o aviso oferece restaurar`, async () => {
    let down = false;
    const bench = await connect({
      reply: (_intent, sim) => {
        if (!down) return null;
        sim.preview.live = false;
        sim.offline = sim.fail();
        return sim.fail();
      },
    });
    const { session, sim, calls } = bench;
    session.listen("pro");
    await wait(30);
    down = true;
    const sent = calls.length;
    await act(session);
    assert.ok(calls.length - sent <= 2);
    assert.equal(session.snapshot().preview, null);
    assert.equal(session.snapshot().busy, null);
    assert.equal(session.snapshot().snapshot.preview.live, false);
    assert.equal(session.writable, false);
    down = false;
    sim.offline = null;
    const before = calls.length;
    await session.read();
    await wait(20);
    assert.equal(calls.length, before, "a leitura não reescreve sozinha");
    assert.equal(session.snapshot().snapshot.preview.preset, "PRO");
    session.listen("media");
    await wait(250);
    assert.equal(calls.length, before, "nem começa outra prévia por cima");
    // Uma restauração que falha não troca o que está aberto.
    const open = bench.selected();
    assert.equal(open, "media");
    down = true;
    await session.restorePreview();
    assert.equal(bench.selected(), open);
    down = false;
    sim.offline = null;
    await session.read();
    assert.equal(bench.selected(), open);
    await session.restorePreview();
    returned(bench);
    assert.equal(session.snapshot().snapshot.preview, null);
    assert.equal(bench.selected(), bench.id(2), "o slot restaurado abre");
  });

test("o headset desligado durante a prévia é percebido na observação", async () => {
  const bench = await connect({
    reply: (intent, sim) => {
      if (intent.kind !== "end_preview" || !sim.offline) return null;
      sim.preview.live = false;
      return sim.fail("temporarily_unavailable");
    },
  });
  globalThis.document ??= { visibilityState: "visible" };
  bench.session.listen("pro");
  await wait(30);
  bench.sim.offline = bench.sim.fail("temporarily_unavailable");
  await wait(2100);
  assert.equal(bench.session.snapshot().preview, null);
  assert.equal(bench.session.snapshot().snapshot.preview.live, false);
  assert.equal(bench.session.snapshot().busy, null);
});

test("depois de uma devolução feita pelo backend, o rótulo some", async () => {
  const bench = await connect();
  bench.session.listen("pro");
  await wait(30);
  // A janela ficou oculta: o worker devolveu o slot.
  bench.headset.slots[1].active.bands = bands(-3);
  bench.sim.preview = null;
  await bench.session.read();
  returned(bench);
  assert.deepEqual(bench.kinds(), ["preview"]);
  assert.equal(bench.selected(), bench.id(2), "o slot devolvido abre");
});

test("uma prévia sem dono, depois de recarregar, termina na leitura", async () => {
  const bench = await connect({ read: false });
  bench.sim.preview = {
    slot: 2,
    preset: "PRO",
    original: bands(-3),
    live: true,
  };
  bench.headset.slots[1].active.bands = bands(5);
  await bench.session.read();
  await wait(20);
  returned(bench);
});

test("um clique durante outra operação toca quando ela termina", async () => {
  const { session, sound, headset } = await connect({ reply: () => wait(20) });
  const opening = session.open(3);
  session.listen("pro");
  await opening;
  await wait(250);
  assert.equal(headset.activeSlot, 3);
  assert.equal(session.snapshot().preview?.slot ?? null, 3);
  assert.equal(sound(3), 5);
});

test("sem leitura ou sem escrita, o preset só abre no editor", async () => {
  const { session, calls, selected } = await connect({ read: false });
  session.listen("media");
  await wait(20);
  assert.equal(selected(), "media");
  assert.equal(calls.length, 0);
  await session.read();
  await wait(20);
  assert.equal(calls.length, 0, "a leitura não começa a prévia");
});

test("na demonstração, sair da tela devolve o slot simulado", async () => {
  const { session, end, headset, sound } = await connect({ demo: true });
  session.listen("pro");
  await wait(30);
  assert.equal(sound(), 5);
  end();
  await wait(20);
  assert.equal(headset.slots[1].active.bands[0].gainDb, -3);
});

test("o rótulo do preset distingue leitura pendente de indisponível", () => {
  const ready = {
    snapshot: {
      availability: "available",
      writable: true,
      preview: null,
      recovery: null,
      recordFailure: null,
      physicalSafety: { state: "ready" },
    },
    memory: {},
    inUse: 2,
    error: null,
  };
  const cases = [
    [{}, {}, "ready"],
    [{}, { snapshot: null, memory: null, inUse: null }, "unread"],
    [{}, { snapshot: null, error: "falha" }, "unavailable"],
    [{}, { snapshot: { ...ready.snapshot, availability: "stale" } }, "unread"],
    [{}, { snapshot: { ...ready.snapshot, writable: false } }, "unavailable"],
    [
      {},
      { snapshot: { ...ready.snapshot, preview: { live: false } } },
      "unavailable",
    ],
    [{ headset: "disconnected" }, {}, "unavailable"],
    [{ connection: "disconnected" }, { snapshot: null }, "unavailable"],
    [{ access: "permission_denied" }, { snapshot: null }, "unavailable"],
  ];
  for (const [unit, state, expected] of cases)
    assert.equal(
      previewAccess({ ...device, ...unit }, false, { ...ready, ...state }),
      expected,
    );
});

test("uma alteração de outro programa só é desfeita a pedido", async () => {
  const bench = await connect({
    reply: (intent, sim) => {
      if (intent.preset !== "MEDIA" || !sim.outside) return null;
      if (!sim.preview.live) return sim.fail("not_authorized");
      // A escrita encontra o slot mudado, e a releitura encerra a prévia.
      sim.preview.live = false;
      return sim.fail("stale");
    },
  });
  const { session, sim, sound, headset, kinds } = bench;
  session.listen("pro");
  await wait(250);
  headset.slots[1].active.bands = bands(1);
  sim.outside = true;
  session.listen("media");
  await wait(500);
  assert.deepEqual(kinds(), ["preview", "preview"]);
  assert.equal(sound(), 1, "a alteração de fora continua no slot");
  assert.equal(session.snapshot().preview, null);
  assert.equal(session.snapshot().snapshot.preview.live, false);
  await session.restorePreview();
  returned(bench);
});

test("o botão apertado logo antes do primeiro clique leva a prévia ao slot novo", async () => {
  let once = true;
  const { session, headset, sound } = await connect({
    reply: (intent, sim) => {
      if (!once) return null;
      once = false;
      sim.headset.activeSlot = 3;
      return sim.fail("stale");
    },
  });
  session.listen("pro");
  await wait(400);
  assert.deepEqual(session.snapshot().preview, { slot: 3, id: "pro" });
  assert.equal(sound(3), 5);
  assert.equal(sound(2), -3);
  await session.endPreview();
  assert.deepEqual(
    headset.slots.map(({ active }) => active.bands[0].gainDb),
    [1, -3, 2],
  );
});

for (const accept of [false, true])
  test(`um clique durante a gravação espera o aceite (${accept ? "gravar" : "cancelar"})`, async () => {
    const pending = { native: [], slots: [1] };
    const { session, kinds, sound } = await connect({
      reply: async (intent, sim) => {
        if (intent.kind !== "save") return null;
        await wait(20);
        return intent.accepted.slots.length
          ? sim.view()
          : sim.view({
              saveBlock: "confirmation_required",
              savePending: pending,
            });
      },
    });
    const saving = session.save(2);
    session.listen("pro");
    await saving;
    await wait(250);
    assert.deepEqual(session.snapshot().confirming, { slot: 2, pending });
    assert.deepEqual(kinds(), ["save"], "nada toca atrás do diálogo");
    if (accept) await session.save(2, pending);
    else session.cancelSave();
    await wait(250);
    assert.equal(sound(), 5, "o clique toca depois da resposta");
    assert.ok(!accept || kinds()[1] === "save");
  });

test("voltar à tela depois de uma prévia abre o slot em uso", async () => {
  const bench = await connect();
  bench.session.listen("pro");
  await wait(30);
  const session = bench.reenter();
  assert.equal(bench.selected(), "pro", "falta ler a memória");
  await session.read();
  returned({ ...bench, session });
  assert.equal(bench.selected(), bench.id(2));
  // Só vale para essa volta.
  bench.library.select("media");
  await session.read();
  assert.equal(bench.selected(), "media");
});

test("ler a memória com a devolução ainda em andamento abre o slot em uso", async () => {
  const bench = await connect();
  bench.session.listen("pro");
  await wait(30);
  // No A50, a devolução ao sair da tela levou cerca de 0,75 s.
  const session = bench.reenter(false, 750);
  await wait(100);
  assert.equal(bench.sound(), 5, "a devolução ainda não terminou");
  await session.read();
  returned({ ...bench, session });
  assert.equal(bench.selected(), bench.id(2));
});

test("voltar à tela mantém um preset que não tocava ou foi escolhido depois", async () => {
  const bench = await connect();
  bench.library.select("pro");
  let session = bench.reenter();
  await session.read();
  assert.equal(bench.selected(), "pro");

  const other = await connect();
  other.session.listen("pro");
  await wait(30);
  session = other.reenter();
  session.listen("pro");
  await session.read();
  assert.equal(other.selected(), "pro");
});

test("voltar à tela com a prévia interrompida espera a restauração", async () => {
  const bench = await connect();
  bench.session.listen("pro");
  await wait(30);
  const session = bench.reenter(true);
  await session.read();
  assert.equal(bench.selected(), "pro");
  await session.restorePreview();
  returned({ ...bench, session });
  assert.equal(bench.selected(), bench.id(2));
});
