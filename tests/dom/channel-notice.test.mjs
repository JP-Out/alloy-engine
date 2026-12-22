// REF-047: o EQ do A50 atua no canal Game. A legenda do gráfico diz o canal,
// e o Equalizador avisa, logo abaixo do cabeçalho, só enquanto a saída padrão
// do sistema publicada for o canal Chat do próprio headset. Nada é escrito no
// dispositivo nem na saída de áudio do sistema.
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
  displayName: "Fone da sala",
  headset: "connected",
  transport: "wireless",
};

const notice =
  "A saída padrão do sistema é o canal Chat do headset. O equalizador atua no canal Game.";

const preset = {
  id: "custom",
  origin: "custom",
  name: "Teste",
  schemaVersion: 1,
  revision: 3,
  bands: [0, 1, 2, 3, 4].map((i) => ({
    index: i + 1,
    kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
    gainDb: 0,
    frequencyHz: 500,
    bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
  })),
};

let server;
let EqualizerPage;
let EqualizerLibrary;
let CONTRACT_VERSION;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  ));
  ({ EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  ));
  ({ CONTRACT_VERSION } = await server.ssrLoadModule("/src/lib/contracts.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/**
 * Monta o Equalizador do A50 com a saída padrão publicada `defaultPlayback`
 * (`undefined` = sem A50) e devolve a ordem dos blocos da página, o aviso e
 * a legenda do gráfico. Só `watch_astro` e `unwatch_astro` podem ser
 * enviados ao ASTRO.
 */
async function equalizer(defaultPlayback, device = astro) {
  const library = new EqualizerLibrary({ list: async () => [preset] });
  await library.load();
  library.select(preset.id);
  // O gráfico e a legenda ficam no modo Avançado.
  library.setMode("advanced");
  const commands = [];
  mockIPC((command) => {
    commands.push(command);
    if (command === "calculate_eq_response") return [];
    if (command !== "watch_astro") return null;
    return {
      contractVersion: CONTRACT_VERSION,
      source: "system",
      id: astro.id,
      generation: astro.generation,
      hidGeneration: 1,
      revision: 1,
      confirmedOperationId: null,
      headset: "docked",
      battery: null,
      defaultPlayback,
    };
  });
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(EqualizerPage, {
        library,
        heading: { current: null },
        demo: false,
        device,
        active: true,
      }),
    ),
  );
  await settle();
  const page = container.querySelector(".eq-page");
  const read = {
    blocks: [...page.children].map((child) => child.className),
    notice: page.querySelector(".eq-channel-notice")?.textContent ?? null,
    icon: !!page.querySelector(".eq-channel-notice svg[aria-hidden]"),
    // Só o texto da legenda, sem o conteúdo do botão de ajuda.
    caption: page.querySelector(".eq-curve-caption")?.firstChild?.textContent,
  };
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
  return {
    ...read,
    astro: commands.filter((command) => /astro/.test(command)),
  };
}

test("a legenda do gráfico diz que o equalizador atua no canal Game", async () => {
  const read = await equalizer(null);
  assert.equal(read.caption, "Resposta calculada\u00a0· Canal\u00a0Game");
});

test("com a saída padrão no canal Chat do headset, o aviso fica sob o cabeçalho", async () => {
  const read = await equalizer("chat_playback");
  assert.deepEqual(read.blocks, [
    "device-header",
    "eq-channel-notice",
    "eq-columns",
    "eq-panel eq-memory",
  ]);
  assert.equal(read.notice, notice);
  assert.ok(read.icon, "o aviso tem o ícone de informação, decorativo");
  // Só acompanha a leitura publicada: nenhuma escrita nem leitura nova.
  assert.deepEqual(read.astro, ["watch_astro", "unwatch_astro"]);
});

test("sem a saída padrão no canal Chat do headset, não há aviso", async () => {
  for (const value of ["game_playback", null]) {
    const read = await equalizer(value);
    assert.equal(read.notice, null, String(value));
    assert.ok(!read.blocks.includes("eq-channel-notice"));
  }
  // Sem o A50 não há leitura publicada nem aviso.
  const read = await equalizer("chat_playback", { ...astro, model: "other" });
  assert.equal(read.notice, null);
  assert.deepEqual(read.astro, []);
});
