// REF-020: unidade real sem identificador único usa as preferências do modelo,
// que o backend projeta no ID de sessão atual. A reconexão, a troca de porta e
// a descoberta tardia geram outro ID; a interface relê as configurações e o
// nome continua, sem confirmação manual e com o mesmo armazenamento.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import {
  act,
  clearMocks,
  createAppServer,
  createElement,
  createRoot,
  document,
  inventory,
  mockIPC,
  settings,
  settle,
  vata,
  window,
} from "./support.mjs";

const live = (id, generation) => ({
  ...vata,
  id,
  generation,
  persistentIdentity: false,
});

// Armazenamento único: o nome salvo para o modelo do VATA.
const stored = { name: "Teclado do João" };
let current = { ...inventory, devices: [] };
let reads = 0;
// Leituras retidas pelo teste para controlar a ordem das respostas.
let hold = false;
const held = [];
let failures = 0;
/** Como `scoped_snapshot`: projeta o modelo nas unidades atuais. */
const projected = () => {
  reads += 1;
  if (failures > 0) {
    failures -= 1;
    return Promise.reject("falha transitória");
  }
  const data = snapshotOf(current.devices);
  if (!hold) return data;
  return new Promise((resolve) => held.push(() => resolve(data)));
};
const snapshotOf = (devices) => {
  return {
    ...settings,
    devices: devices.map(({ id }) => ({
      id,
      scope: "model",
      customName: stored.name,
      lastAccess: null,
      battery: { mode: "global" },
      keyboard: { mode: "global" },
      highlightKeys: false,
      appearance: null,
    })),
  };
};
const responses = {
  get_settings: projected,
  list_inventory: () => current,
  refresh_inventory: () => current,
  watch_inventory: () => current,
  get_home_view_preference: () => ({ view: "grid", revision: 0 }),
  save_session_route: () => [],
};

let server;
let App;

before(async () => {
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

const names = () =>
  [...document.querySelectorAll("[data-device-id]")].map((card) => [
    card.dataset.deviceId,
    card.querySelector(".device-card-name")?.textContent,
  ]);
const search = () =>
  act(async () =>
    document.querySelector('[aria-label="Buscar dispositivos"]').click(),
  );

async function mount(run) {
  current = { ...inventory, devices: [] };
  hold = false;
  held.length = 0;
  failures = 0;
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  try {
    await run();
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

const discover = async (revision, devices) => {
  current = { ...inventory, revision, devices };
  await search();
  await settle();
};

test("nome do modelo acompanha descoberta tardia, reconexão e troca de porta", () =>
  mount(async () => {
    assert.deepEqual(names(), [], "nenhuma unidade antes da descoberta");

    // Descoberta tardia: as configurações já foram lidas sem a unidade.
    current = { ...inventory, revision: 2, devices: [live("live-vata-1", 1)] };
    await search();
    await settle();
    assert.deepEqual(names(), [["live-vata-1", "Teclado do João"]]);

    // Reconexão em outra porta: outro ID de sessão, mesmo nome.
    current = { ...inventory, revision: 3, devices: [live("live-vata-2", 2)] };
    await search();
    await settle();
    assert.deepEqual(names(), [["live-vata-2", "Teclado do João"]]);

    // Sem mudança de unidades, nenhuma releitura extra.
    const before = reads;
    current = { ...current, revision: 4 };
    await search();
    await settle();
    assert.equal(reads, before);
  }));

for (const order of ["na ordem", "invertidas"]) {
  test(`duas descobertas simultâneas com respostas ${order}: vale a mais recente`, () =>
    mount(async () => {
      hold = true;
      await discover(2, [live("live-vata-1", 1)]);
      await discover(3, [live("live-vata-1", 1), live("live-vata-2", 2)]);
      assert.equal(held.length, 2, "as duas releituras estão pendentes");
      const [first, second] = held.splice(0);
      for (const release of order === "na ordem"
        ? [first, second]
        : [second, first]) {
        await act(async () => release());
        await settle();
      }
      assert.deepEqual(names(), [
        ["live-vata-1", "Teclado do João (1)"],
        ["live-vata-2", "Teclado do João (2)"],
      ]);
    }));
}

test("falha na releitura: a próxima busca com os mesmos IDs tenta de novo", () =>
  mount(async () => {
    failures = 1;
    await discover(2, [live("live-vata-1", 1)]);
    assert.deepEqual(names(), [["live-vata-1", "Redragon VATA PRO"]]);
    const before = reads;
    await discover(3, [live("live-vata-1", 1)]);
    assert.equal(reads, before + 1, "uma única nova tentativa");
    assert.deepEqual(names(), [["live-vata-1", "Teclado do João"]]);
  }));
