// REF-033: o cabeçalho de Controles do headset não exibe a variante de
// hardware ("Gen 4 · PC/Xbox"). REF-044 (decisão do usuário, 17/12/2026): o
// bloco abaixo da imagem nas Configurações também não mostra fabricante,
// geração, variante nem números de peça, que eram texto fixo e não vinham da
// leitura do dispositivo.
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
  mockIPC,
  settle,
  vata,
  window,
} from "./support.mjs";

const astro = {
  ...vata,
  id: "astro-1",
  model: "astro_a50_gen4_pc_xbox",
  displayName: "ASTRO A50 Wireless Gen 4 PC/Xbox",
  headset: "connected",
  transport: "wireless",
};

let server;
let AstroPage;
let CONTRACT_VERSION;

before(async () => {
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ CONTRACT_VERSION } = await server.ssrLoadModule("/src/lib/contracts.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Renderiza a página, devolve o texto do cabeçalho ou da página e desmonta. */
async function render(settings, read, ipc = () => null, device = astro) {
  mockIPC(ipc);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(AstroPage, {
        settings,
        visible: false,
        device,
        originalName: astro.displayName,
        heading: { current: null },
        preferencesBusy: false,
        preferencesError: null,
        onPersonalize: async () => true,
        onBattery: async () => true,
      }),
    ),
  );
  await settle();
  try {
    return read(container);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

test("o cabeçalho de Controles não mostra a variante do hardware", async () => {
  const heading = await render(false, (container) => {
    const element = container.querySelector(".device-header");
    assert.ok(element, "o cabeçalho de Controles existe");
    return {
      text: element.textContent,
      title: element.querySelector("h1")?.textContent,
      blocks: [...element.children].map(({ tagName }) => tagName),
    };
  });
  assert.equal(heading.title, "Controles");
  assert.doesNotMatch(heading.text, /Gen 4|PC\/Xbox/);
  // Só o título da visão e os indicadores, sem linha vazia no lugar (o nome
  // do dispositivo também saiu do cabeçalho na REF-034, por decisão do
  // usuário; o cabeçalho é o global da REF-035/036).
  assert.deepEqual(heading.blocks, ["H1", "DIV"]);
});

test("o bloco abaixo da imagem nas Configurações não tem texto fixo de modelo", async () => {
  const identity = await render(true, (container) => {
    const block = container.querySelector(".device-identity");
    if (!block) return undefined;
    const name = block.querySelector(".device-local-name span")?.textContent;
    // O nome pode conter termos de modelo e variante (o nome padrão contém);
    // o texto fixo é o que sobra fora do componente de nome.
    const rest = block.cloneNode(true);
    rest.querySelector(".device-local-name")?.remove();
    return { name, rest: rest.textContent };
  });
  assert.ok(identity, "o bloco existe");
  assert.equal(identity.name, astro.displayName);
  assert.equal(identity.rest, "");
});

/** Leitura publicada mínima do A50, com a porta e o ID USB da sessão física. */
const published = (usb) => (command) =>
  command === "watch_astro"
    ? {
        contractVersion: CONTRACT_VERSION,
        source: "system",
        id: astro.id,
        generation: astro.generation,
        hidGeneration: 1,
        revision: 1,
        confirmedOperationId: null,
        headset: "on",
        ...usb,
      }
    : null;

/** Linhas de informação das Configurações: rótulo → valor. */
const rows = (container) =>
  Object.fromEntries(
    [...container.querySelectorAll(".astro-row")]
      .filter((row) => row.querySelector("dt"))
      .map((row) => [
        row.querySelector("dt").textContent,
        row.querySelector("dd").textContent,
      ]),
  );

test("REF-077: sem o USB da base, a linha Headset mostra Desconectado", async () => {
  const read = await render(true, rows, undefined, {
    ...astro,
    connection: "disconnected",
    headset: null,
  });
  assert.equal(read.Base, "Desconectada");
  assert.equal(read.Headset, "Desconectado");
});

test("REF-044: Identificação sem valores do A50 escritos na tela", async () => {
  const read = await render(
    true,
    rows,
    published({ usbPort: "3-2", usbId: "9886:002c" }),
  );
  // Do catálogo do modelo.
  assert.equal(read["Conexão"], "Sem fio");
  // Da sessão física: a porta e o ID USB com que a unidade foi reconhecida.
  assert.equal(read["Porta USB"], "3-2");
  assert.equal(read["ID USB"], "9886:002c");
  // Sem o modo presumido nem a linha que o A50 nunca informa.
  assert.equal(read.Base, "Conectada");
  assert.equal(read["Número de série do headset"], undefined);

  // Sem sessão física, porta e ID ficam indisponíveis, sem valor presumido.
  const missing = await render(
    true,
    rows,
    published({ usbPort: null, usbId: null }),
  );
  assert.equal(missing["Porta USB"], "Indisponível");
  assert.equal(missing["ID USB"], "Indisponível");
  assert.equal(missing["Conexão"], "Sem fio");
});

test("REF-055: a base e a carga têm leituras independentes", async () => {
  for (const [headset, power, position, charging] of [
    ["on", "discharging", "Fora da base", "Descarregando"],
    ["docked", "charging", "Na base", "Carregando"],
    ["docked", "docked", "Na base", "Sem leitura"],
    ["off", null, "Desligado", "Sem leitura"],
    ["unknown", null, "Sem resposta", "Sem leitura"],
  ]) {
    const battery = power && {
      percent: 70,
      power,
      freshness: "current",
      observedAtMs: 0,
    };
    const details = await render(true, rows, published({ headset, battery }));
    assert.equal(details.Headset, position);
    assert.equal(details.Base, "Conectada");
    assert.equal(details.Carregamento, charging);
    assert.equal(
      details["Conexão"],
      headset === "unknown" ? "Apenas base" : "Sem fio",
    );
  }
});
