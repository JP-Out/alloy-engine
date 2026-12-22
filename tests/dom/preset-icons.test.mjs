// REF-014: Importar e Novo preset usam os ícones do protótipo aprovado
// (Lucide file-input e plus, 20 px, traço 1,5), no alvo de 36 px que já
// tinham. O nome acessível e a ação de cada botão não mudam.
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
  window,
} from "./support.mjs";

let server;
let EqualizerPage;
let EqualizerLibrary;

const preset = {
  id: "custom",
  origin: "custom",
  name: "Teste",
  schemaVersion: 1,
  revision: 1,
  bands: [0, 1, 2, 3, 4].map((i) => ({
    index: i + 1,
    kind: i === 0 ? "low_shelf" : i === 4 ? "high_shelf" : "peaking",
    gainDb: 0,
    frequencyHz: 500,
    bandwidthRaw: i > 0 && i < 4 ? 6963 : 0,
  })),
};

before(async () => {
  document.documentElement.lang = "pt-BR";
  window.HTMLDialogElement.prototype.showModal ??= function () {
    this.open = true;
  };
  server = await createAppServer();
  ({ EqualizerPage } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/page.tsx",
  ));
  ({ EqualizerLibrary } = await server.ssrLoadModule(
    "/src/features/astro/equalizer/model.ts",
  ));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

test("Importar e Novo preset: ícones de 20 px, nomes e ações preservados", async () => {
  mockIPC(() => null);
  const library = new EqualizerLibrary({ list: async () => [preset] });
  await library.load();
  library.select(preset.id);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(EqualizerPage, {
        library,
        heading: { current: null },
        demo: true,
        device: undefined,
        active: true,
      }),
    ),
  );
  await settle();
  const button = (label) =>
    container.querySelector(`.eq-library button[aria-label="${label}"]`);
  for (const [label, icon, title] of [
    ["Importar .astroeq", "lucide-file-input", "Importar .astroeq"],
    ["Novo preset", "lucide-plus", "Novo preset"],
  ]) {
    const target = button(label);
    const svg = target.querySelector("svg");
    assert.ok(svg.classList.contains(icon), `${label}: ${svg.classList}`);
    assert.equal(svg.getAttribute("width"), "20");
    assert.equal(svg.getAttribute("height"), "20");
    assert.equal(svg.getAttribute("stroke-width"), "1.5");
    assert.equal(svg.getAttribute("aria-hidden"), "true");
    assert.ok(target.classList.contains("eq-tool"), "alvo de 36 px mantido");
    await act(async () => target.click());
    const dialog = container.querySelector("dialog");
    assert.match(dialog.textContent, new RegExp(title.split(" ")[0]));
    await act(async () => {
      [...dialog.querySelectorAll("button")]
        .find((item) => item.textContent === "Cancelar")
        .click();
    });
  }
  await act(async () => root.unmount());
  container.remove();
});
