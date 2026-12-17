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
/** Como `scoped_snapshot`: projeta o modelo nas unidades atuais. */
const projected = () => {
  reads += 1;
  return {
    ...settings,
    devices: current.devices.map(({ id }) => ({
      id,
      scope: "model",
      customName: stored.name,
      lastAccess: null,
      battery: { mode: "global" },
      keyboard: { mode: "global" },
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

test("nome do modelo acompanha descoberta tardia, reconexão e troca de porta", async () => {
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  try {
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
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
});
