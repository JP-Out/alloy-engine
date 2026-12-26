// REF-035/036: as visões de um periférico (Controles, Equalizador, Iluminação
// e as ainda não implementadas) usam o mesmo cabeçalho global: o título à
// esquerda e, à direita, o estado de conexão e a bateria quando a tela os
// tiver. Nenhuma delas mostra o nome do periférico, o modelo ou a variante no
// cabeçalho (decisão de 17/12/2026, REF-034).
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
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
const keyboard = { ...vata, displayName: "Teclado do escritório" };

let server;
let AstroPage;
let VataLighting;
let EqualizerPage;
let EqualizerLibrary;
let CONTRACT_VERSION;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ AstroPage } = await server.ssrLoadModule("/src/features/astro/page.tsx"));
  ({ VataLighting } = await server.ssrLoadModule(
    "/src/features/vata/page.tsx",
  ));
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

async function mount(element, run, ipc = () => null) {
  mockIPC(ipc);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(element));
  await settle();
  try {
    return await run(container);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
}

/** Estrutura do cabeçalho: filhos, título e textos dos indicadores. */
function header(container) {
  const element = container.querySelector(".device-header");
  assert.ok(element, "o cabeçalho global existe");
  return {
    tag: element.tagName,
    first: container.querySelector("h1")?.parentElement === element,
    headings: container.querySelectorAll("h1").length,
    children: [...element.children].map(
      (child) => `${child.tagName}.${child.className}`,
    ),
    title: element.querySelector("h1").textContent,
    titleClass: element.querySelector("h1").className,
    status: [
      ...element.querySelectorAll(
        ".device-header-status > .device-header-item, .device-header-status > .astro-battery",
      ),
    ].map((item) => ({
      text: item.textContent,
      icon: !!item.querySelector("svg"),
    })),
    text: element.textContent,
  };
}

const shape = (title) => ({
  tag: "HEADER",
  first: true,
  headings: 1,
  children: ["H1.text-view font-semibold", "DIV.device-header-status"],
  title,
  titleClass: "text-view font-semibold",
});

const pick = ({ tag, first, headings, children, title, titleClass }) => ({
  tag,
  first,
  headings,
  children,
  title,
  titleClass,
});

test("Controles usa o cabeçalho global, com estado e sem o nome", () =>
  mount(
    createElement(AstroPage, {
      settings: false,
      visible: false,
      device: astro,
      originalName: astro.displayName,
      heading: { current: null },
      preferencesBusy: false,
      preferencesError: null,
      onPersonalize: async () => true,
      onBattery: async () => true,
    }),
    (container) => {
      const read = header(container);
      assert.deepEqual(pick(read), shape("Controles"));
      assert.deepEqual(read.status, [{ text: "Conectado", icon: true }]);
      assert.doesNotMatch(read.text, /Fone da sala|ASTRO|Gen 4/);
    },
  ));

test("REF-077: sem o USB da base, Controles mostra Desconectado, o ícone e o aviso", async () => {
  const controls = (device) =>
    createElement(AstroPage, {
      settings: false,
      visible: false,
      device,
      originalName: astro.displayName,
      heading: { current: null },
      preferencesBusy: false,
      preferencesError: null,
      onPersonalize: async () => true,
      onBattery: async () => true,
    });
  const unlinked = (container) =>
    !!container.querySelector(".device-header-status .lucide-unlink");
  await mount(
    controls({ ...astro, connection: "disconnected", headset: null }),
    (container) => {
      assert.deepEqual(header(container).status, [
        { text: "Desconectado", icon: true },
      ]);
      assert.ok(unlinked(container));
      assert.match(container.textContent, /Dispositivo indisponível\./);
    },
  );
  // O headset desligado, com a base no USB, não muda.
  await mount(controls({ ...astro, headset: "disconnected" }), (container) => {
    assert.deepEqual(header(container).status, [
      { text: "Desligado", icon: true },
    ]);
    assert.equal(unlinked(container), false);
    assert.doesNotMatch(container.textContent, /Dispositivo indisponível/);
  });
});

/**
 * Monta o Equalizador com a leitura publicada `battery`, confere que os únicos
 * comandos IPC do ASTRO foram `watch_astro` e `unwatch_astro` e devolve o
 * cabeçalho lido.
 */
async function equalizer(battery, headset = "docked") {
  const library = new EqualizerLibrary({
    list: async () => [],
    edit: () => assert.fail("nada é gravado"),
  });
  const commands = [];
  const read = await mount(
    createElement(EqualizerPage, {
      library,
      heading: { current: null },
      demo: false,
      device: astro,
      active: true,
    }),
    (container) => header(container),
    (command) => {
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
        headset,
        battery,
      };
    },
  );
  // Só acompanha a leitura publicada: nenhuma escrita nem leitura nova.
  assert.deepEqual(
    commands.filter((command) => /astro/.test(command)),
    ["watch_astro", "unwatch_astro"],
  );
  return read;
}

test("Equalizador usa o cabeçalho global, com estado e bateria publicados", async () => {
  const read = await equalizer({
    percent: 82,
    power: "docked",
    freshness: "current",
    observedAtMs: 0,
  });
  assert.deepEqual(pick(read), shape("Equalizador"));
  assert.deepEqual(read.status, [
    { text: "Conectado", icon: true },
    { text: "82%", icon: true },
  ]);
  assert.doesNotMatch(read.text, /Fone da sala|ASTRO|Gen 4/);
});

test("Equalizador mostra a bateria vencida como último valor, com o horário", async () => {
  // Sem leitura nova nessa visão, a amostra vence e não pode parecer atual.
  const observedAtMs = new Date(2026, 11, 20, 14, 5).getTime();
  const time = new Date(observedAtMs).toLocaleTimeString("pt-BR", {
    hour: "2-digit",
    minute: "2-digit",
  });
  const read = await equalizer({
    percent: 76,
    power: "discharging",
    freshness: "stale",
    observedAtMs,
  });
  assert.equal(time, "14:05");
  assert.deepEqual(read.status, [
    { text: "Conectado", icon: true },
    { text: `76%Leitura: ${time}`, icon: true },
  ]);
});

test("Iluminação usa o cabeçalho global, com a conexão e o nome só na prévia", async () => {
  const lighting = (device) =>
    createElement(VataLighting, {
      device,
      heading: { current: null },
      demo: true,
    });
  await mount(lighting(keyboard), (container) => {
    const read = header(container);
    assert.deepEqual(pick(read), shape("Iluminação"));
    assert.deepEqual(read.status, [{ text: "Conectado", icon: true }]);
    assert.doesNotMatch(read.text, /Teclado do escritório|VATA|Redragon/);
    assert.equal(
      container.querySelector(".vata-identity .device-title").textContent,
      "Teclado do escritório",
    );
  });
  await mount(
    lighting({ ...keyboard, connection: "disconnected" }),
    (container) => {
      assert.deepEqual(header(container).status, [
        { text: "Desconectado", icon: true },
      ]);
    },
  );
});

test("o cabeçalho é uma regra global e a tela genérica não mostra o nome", async () => {
  const read = (path) =>
    readFile(new URL(`../../${path}`, import.meta.url), "utf8");
  const [alloy, astroCss, eqCss, app] = await Promise.all([
    read("src/styles/alloy.css"),
    read("src/features/astro/astro.css"),
    read("src/features/astro/equalizer/equalizer.css"),
    read("src/app.tsx"),
  ]);
  const rule = (css, selector) =>
    `\n${css}`.match(
      new RegExp(`\\n${selector.replace(/[.>]/g, "\\$&")} \\{([^}]*)\\}`),
    )?.[1] ?? "";
  const header = rule(alloy, ".device-header");
  for (const declaration of [
    "display: flex;",
    "flex-wrap: wrap;",
    "align-items: center;",
    "justify-content: space-between;",
    "gap: 12px 24px;",
  ])
    assert.ok(header.includes(declaration), declaration);
  assert.ok(rule(alloy, ".device-header-item").includes("font-size: 13px;"));
  for (const css of [alloy, astroCss, eqCss])
    assert.doesNotMatch(css, /\.astro-heading|\.eq-heading/);
  // A tela das visões ainda não implementadas usa o mesmo cabeçalho e não
  // repete o nome do periférico abaixo do título.
  assert.match(
    app,
    /<DeviceHeader\s+heading=\{heading\}\s+title=\{deviceViewLabels\[route\.view\]\}/,
  );
  assert.doesNotMatch(app, /device\?\.displayName \?\? route\.displayName/);
});

test("REF-055: a carga só aparece com confirmação atual", async () => {
  for (const freshness of ["current", "stale"]) {
    const { status } = await equalizer({
      percent: 73,
      power: "charging",
      freshness,
      observedAtMs: 0,
    });
    assert.equal(
      status[0].text,
      freshness === "current" ? "Carregando" : "Conectado",
    );
  }
});

test("REF-055: a posição não substitui a leitura de energia", async () => {
  const battery = {
    percent: 73,
    power: "charging",
    freshness: "current",
    observedAtMs: 0,
  };
  for (const [headset, label] of [
    ["on", "Carregando"],
    ["off", "Desligado"],
    ["unknown", "Sem resposta"],
  ]) {
    const { status } = await equalizer(battery, headset);
    assert.equal(status[0].text, label);
  }
});

test("REF-055: Controles usa o inventário enquanto aguarda watch_astro", async () => {
  for (const [headset, freshness, label] of [
    ["connected", "current", "Carregando"],
    ["connected", "stale", "Conectado"],
    ["disconnected", "current", "Desligado"],
    ["unknown", "current", "Sem resposta"],
  ]) {
    const device = {
      ...astro,
      headset,
      batteryPower: "charging",
      capabilities: [
        {
          id: "battery",
          freshness,
          availability: "available",
          canRead: true,
          value: { kind: "battery_percent", value: 73 },
        },
      ],
    };
    const { promise, resolve } = Promise.withResolvers();
    try {
      await mount(
        createElement(AstroPage, {
          device,
          settings: false,
          visible: false,
          heading: { current: null },
          originalName: astro.displayName,
        }),
        (container) => assert.equal(header(container).status[0].text, label),
        (command) => (command === "watch_astro" ? promise : null),
      );
    } finally {
      resolve(null);
    }
  }
});
