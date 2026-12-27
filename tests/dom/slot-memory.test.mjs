// REF-013/017 e REF-056: cartões, menu dos slots e gravação do A50 sobre um headset
// simulado no IPC. Roda em processo próprio (veja o script `test`).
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

const { StrictMode } = await import("react");

let server;
let EqualizerPage;
let EqualizerLibrary;
let LocaleContext;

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
  id: "a50-1",
  model: "astro_a50_gen4_pc_xbox",
  displayName: "ASTRO A50",
  connection: "connected",
  headset: "on",
  recognition: "recognized",
  access: "permitted_by_metadata",
  persistentIdentity: true,
  transport: "usb",
  generation: 1,
  hidGeneration: 1,
  revision: 1,
  capabilities: [],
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
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

async function mount({
  writable = true,
  onSave,
  onActivate,
  onRead,
  onPreview,
  locale = "pt-BR",
  loaded = true,
  fields = true,
  wrap = (page) => page,
} = {}) {
  const slot = (name, saved = 0) => ({
    active: { name, bands: bands() },
    saved: { name, bands: bands(saved) },
  });
  const headset = {
    activeSlot: 2,
    slots: [slot("GAME"), slot("MUSIC"), slot("VOICE", 3)],
  };
  let names = [null, null, null];
  let revision = 1;
  let preview = null;
  const sent = [];
  const reads = [];
  const view = (fields = {}) => ({
    availability: "available",
    memory: structuredClone(headset),
    revision: ++revision,
    writable,
    savable: writable,
    saveBlock: null,
    savePending: null,
    recovery: null,
    preview: structuredClone(preview),
    recordFailure: null,
    firmwareUnvalidated: false,
    physicalSafety: { state: "ready" },
    ...fields,
  });
  const added = (id, gainDb) => ({
    ...preset,
    id,
    name: id,
    bands: bands(gainDb),
  });
  mockIPC(async (command, args) => {
    if (command === "calculate_eq_response") return [];
    if (command === "read_eq_memory") {
      reads.push(args);
      return (await onRead?.(view)) || view();
    }
    if (command === "list_eq_slot_names") return names;
    if (command === "preview_astroeq")
      return { text: "eq", draft: { ...preset, name: "importado" } };
    if (command === "create_eq_preset") return added("novo", 0);
    if (command === "duplicate_eq_preset") return added("copia", 5);
    if (command === "import_astroeq") return added("importado", 4);
    if (command === "rename_eq_slot")
      return (names = names.map((name, i) =>
        i === args.slot - 1 ? args.name : name,
      ));
    if (command !== "change_eq_memory") return null;
    const { intent } = args;
    sent.push(intent);
    const target = headset.slots[intent.slot - 1];
    if (intent.kind === "activate") {
      const other = await onActivate?.(view);
      if (other) return other;
      headset.activeSlot = intent.slot;
    }
    if (intent.kind === "preview") {
      const { active } = target;
      const original = preview?.original ?? active.bands;
      preview = { slot: intent.slot, preset: intent.preset, original };
      preview.live = true;
      active.bands = intent.bands;
    }
    if (/preview$/.test(intent.kind)) {
      const other = await onPreview?.(intent, view, preview);
      if (other) return other;
    }
    if (["end_preview", "restore_preview"].includes(intent.kind) && preview)
      headset.slots[preview.slot - 1].active.bands = preview.original;
    if (/^(end|restore|keep)_preview$/.test(intent.kind)) preview = null;
    if (intent.kind === "apply_bands") target.active.bands = intent.bands;
    if (intent.kind === "save") {
      const other = await onSave?.(intent, view);
      if (other) return other;
      target.saved = structuredClone(target.active);
    }
    return view();
  });
  const library = new EqualizerLibrary({
    list: async () => [preset],
    edit: () => assert.fail("o preset não muda"),
  });
  await library.load();
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  /** Mostra o Equalizador ou, sem ele, outra tela do Alloy. */
  const show = async (open) => {
    await act(async () =>
      root.render(
        createElement(
          LocaleContext.Provider,
          { value: locale },
          open &&
            wrap(
              createElement(EqualizerPage, {
                library,
                heading: { current: null },
                demo: false,
                device: { ...device, ...open },
                active: true,
              }),
            ),
        ),
      ),
    );
    await settle();
  };
  await show(fields);
  const memory = container.querySelector(".eq-memory");
  // REF-012: abrir a tela já lê a memória, sem clique.
  if (loaded) await until(() => /MUSIC/.test(memory.textContent));
  return {
    container,
    memory,
    headset,
    sent,
    reads,
    library,
    show,
    /** O worker devolve o slot quando a tela sai. */
    giveBack: () => {
      headset.slots[preview.slot - 1].active.bands = preview.original;
      preview = null;
    },
    cards: () => [...memory.querySelectorAll(".eq-slot")],
    unmount: async () => {
      await act(async () => root.unmount());
      container.remove();
      clearMocks();
    },
  };
}

const button = (root, text) =>
  [...root.querySelectorAll("button")].find(
    (item) => item.textContent.trim() === text,
  );
const items = () => [
  ...document.querySelectorAll('.eq-menu [role="menuitem"]'),
];
async function click(element) {
  await act(async () => element.click());
  await settle();
}
const rows = (dialog) =>
  [...dialog.querySelectorAll("li")].map((row) => {
    assert.ok(row.querySelector(".eq-unsaved-dot"), "todo item tem marcador");
    return [
      row.querySelector("strong").textContent,
      row.querySelector("small").textContent,
    ];
  });
async function until(check, message) {
  for (let tries = 0; tries < 60 && !check(); tries += 1)
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
  assert.ok(check(), message);
}
async function openMenu(card) {
  await act(async () =>
    card.dispatchEvent(
      new window.MouseEvent("contextmenu", { bubbles: true, cancelable: true }),
    ),
  );
  await settle();
}

test("cartões mostram o estado; o menu renomeia, ativa e abre o slot", async () => {
  const { cards, sent, library, container, unmount } = await mount();
  try {
    assert.deepEqual(
      cards().map((card) => card.querySelector(".eq-slot-open").textContent),
      ["01GAME", "02MUSICEm uso", "03VOICENão gravado"],
    );
    const options = cards()[1].querySelector(".eq-menu-trigger");
    assert.equal(options.getAttribute("aria-label"), "Opções do slot 02");
    await openMenu(cards()[1]);
    assert.deepEqual(
      items().map((item) => [item.textContent, item.disabled]),
      [
        ["Ativar slot", true],
        ["Renomear slot", false],
      ],
    );
    assert.equal(library.snapshot().selected, "custom", "abrir não seleciona");
    await click(items()[1]);
    const dialog = container.querySelector("dialog");
    const input = dialog.querySelector("input");
    assert.equal(input.value, "MUSIC");
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value",
      ).set.call(input, "Música à noite");
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    await click(button(dialog, "Confirmar"));
    assert.equal(container.querySelector("dialog"), null);
    assert.equal(
      cards()[1].querySelector(".eq-slot-name").textContent,
      "Música à noite",
    );
    assert.equal(sent.length, 0, "o nome não vai para o headset");

    await openMenu(cards()[0]);
    assert.equal(items()[0].disabled, false);
    await click(items()[0]);
    await until(() => /Em uso/.test(cards()[0].textContent));
    assert.deepEqual(sent, [{ kind: "activate", slot: 1 }]);
    assert.doesNotMatch(cards()[1].textContent, /Em uso/);
    assert.equal(cards()[0].dataset.selected, "true", "ativar abre o slot");
    await openMenu(cards()[0]);
    assert.equal(items()[0].disabled, true, "já está em uso");
  } finally {
    await unmount();
  }
});

test("aplicar um preset ao slot e gravar mostra Não gravado, Gravando… e Gravado", async () => {
  let release;
  const { cards, memory, container, headset, unmount } = await mount({
    onSave: () => new Promise((resolve) => (release = resolve)),
  });
  try {
    const presetRow = () => container.querySelector(".eq-preset-row");
    const save = () => memory.querySelector(".eq-save");
    assert.equal(save().textContent, "Gravar no headset", "preset aberto");
    await click(cards()[0].querySelector(".eq-slot-open"));
    await until(() => /Em uso/.test(cards()[0].textContent));
    assert.equal(cards()[0].dataset.selected, "true");
    assert.equal(save().textContent, "Gravar slot 01");
    assert.equal(save().disabled, true, "sem alterações");
    // O destino é o slot em uso, também com um preset aberto.
    await click(presetRow().querySelector(".eq-preset-name"));
    assert.equal(cards()[0].dataset.selected, "false");
    await until(() => headset.slots[0].active.bands[0].gainDb === 5);
    await openMenu(presetRow());
    assert.equal(items()[0].textContent, "Aplicar ao slot 01");
    await click(items()[0]);
    await until(() => cards()[0].dataset.selected === "true", "abre o slot");
    await until(() => /Não gravado/.test(cards()[0].textContent));
    assert.equal(headset.slots[0].active.bands[0].gainDb, 5);
    assert.equal(save().disabled, false);

    await click(save());
    await until(() => release !== undefined);
    assert.equal(save().textContent, "Gravando…");
    assert.equal(container.querySelector(".eq-editor-body").inert, true);
    for (const card of cards())
      assert.equal(card.querySelector(".eq-menu-trigger").disabled, true);
    await act(async () => release(null));
    await until(() => /Gravado/.test(cards()[0].textContent));
    assert.doesNotMatch(cards()[0].textContent, /Não gravado/);
    assert.equal(container.querySelector(".eq-editor-body").inert, false);
    assert.equal(save().disabled, true);
  } finally {
    await unmount();
  }
});

test("o diálogo lista o que mais será gravado; cancelar não grava e a falha fica visível", async () => {
  const pending = {
    native: [{ setting: "sidetone", active: 100, saved: 0 }],
    slots: [2],
  };
  const { cards, memory, container, sent, unmount } = await mount({
    onSave: (intent, view) =>
      intent.accepted.native.length
        ? view({ saveBlock: "not_persisted" })
        : view({ saveBlock: "confirmation_required", savePending: pending }),
  });
  try {
    await click(cards()[2].querySelector(".eq-slot-open"));
    await until(() => /Em uso/.test(cards()[2].textContent));
    const save = () => memory.querySelector(".eq-save");
    await click(save());
    await until(() => container.querySelector("dialog"));
    const dialog = () => container.querySelector("dialog");
    assert.equal(
      dialog().querySelector("p").textContent,
      "O headset grava tudo de uma vez. Além do slot 03, estas alterações estão pendentes:",
    );
    assert.deepEqual(rows(dialog()), [
      ["Retorno de voz", "Será gravado · agora 100% · gravado 0%"],
      ["Slot 02", "Pode ser gravado junto com o slot 03"],
    ]);
    assert.equal(dialog().querySelectorAll("p").length, 1, "uma lista só");
    assert.ok(button(dialog(), "Cancelar").hasAttribute("data-autofocus"));
    await click(button(dialog(), "Cancelar"));
    assert.equal(dialog(), null);
    assert.equal(sent.length, 2, "ativar e pedir para gravar");

    await click(save());
    await until(() => dialog());
    await click(button(dialog(), "Gravar tudo"));
    await until(() => memory.querySelector(".eq-save-failure"));
    assert.deepEqual(sent.at(-1), { kind: "save", slot: 3, accepted: pending });
    assert.equal(
      memory.querySelector(".eq-save-failure").textContent,
      "A gravação não foi confirmada. As alterações do slot 03 continuam sem gravar.",
    );
    assert.match(cards()[2].textContent, /Não gravado/);
    assert.equal(save().disabled, false, "pode tentar de novo");
  } finally {
    await unmount();
  }
});

const introductions = {
  "pt-BR":
    "O headset grava tudo de uma vez. Além do slot 03, estas alterações estão pendentes:",
  en: "The headset saves everything at once. Besides slot 03, these changes are pending:",
};
for (const [locale, detail] of [
  ["pt-BR", "Pode ser gravado junto com o slot 03"],
  ["en", "May be saved along with slot 03"],
])
  test(`só com outros slots pendentes, cada um tem o seu item (${locale})`, async () => {
    const { cards, memory, container, unmount } = await mount({
      locale,
      onSave: (_, view) =>
        view({
          saveBlock: "confirmation_required",
          savePending: { native: [], slots: [1, 2] },
        }),
    });
    try {
      await click(cards()[2].querySelector(".eq-slot-open"));
      await click(memory.querySelector(".eq-save"));
      await until(() => container.querySelector("dialog"));
      const dialog = container.querySelector("dialog");
      assert.equal(
        dialog.querySelector("p").textContent,
        introductions[locale],
      );
      assert.deepEqual(rows(dialog), [
        ["Slot 01", detail],
        ["Slot 02", detail],
      ]);
    } finally {
      await unmount();
    }
  });

test("sem escrita habilitada, os slots só podem ser vistos", async () => {
  const { cards, memory, container, sent, unmount } = await mount({
    writable: false,
  });
  try {
    await click(cards()[2].querySelector(".eq-slot-open"));
    assert.equal(container.querySelector(".eq-editor-body").inert, true);
    assert.equal(memory.querySelector(".eq-save").disabled, true);
    assert.match(memory.textContent, /edição dos slots está desabilitada/);
    assert.equal(cards()[2].dataset.selected, "true");
    assert.match(cards()[1].textContent, /Em uso/, "o slot em uso não muda");
    await openMenu(cards()[0]);
    assert.equal(items()[0].disabled, true);
    assert.equal(sent.length, 0);
  } finally {
    await unmount();
  }
});

test("um clique mostra Ativando…, trava o editor e mantém o foco no cartão", async () => {
  let release;
  const { cards, memory, container, sent, unmount } = await mount({
    onActivate: () => new Promise((resolve) => (release = resolve)),
  });
  try {
    const open = (index) => cards()[index].querySelector(".eq-slot-open");
    open(2).focus();
    await click(open(2));
    await until(() => release !== undefined);
    assert.equal(open(2).textContent, "03VOICEAtivando…Não gravado");
    assert.equal(cards()[2].dataset.selected, "true");
    assert.match(cards()[1].textContent, /Em uso/, "até o headset confirmar");
    assert.equal(container.querySelector(".eq-editor-body").inert, true);
    assert.equal(button(memory, "Ler memória"), undefined);
    assert.equal(document.activeElement, open(2));
    await click(open(0));
    assert.equal(sent.length, 1, "uma troca por vez");
    await act(async () => release(null));
    await until(() => /Em uso/.test(cards()[2].textContent));
    assert.doesNotMatch(cards()[1].textContent, /Em uso/);
    assert.equal(container.querySelector(".eq-editor-body").inert, false);
    assert.equal(document.activeElement, open(2));
  } finally {
    await unmount();
  }
});

test("sem a troca, o editor volta ao slot em uso e um aviso explica", async () => {
  const lost = { availability: "communication_failure", memory: null };
  let offline = false;
  const { cards, memory, container, unmount } = await mount({
    onActivate: (view) => view(lost),
    onRead: (view) => offline && view(lost),
  });
  try {
    const failure = () => memory.querySelector(".eq-save-failure").textContent;
    await click(cards()[2].querySelector(".eq-slot-open"));
    await until(() => memory.querySelector(".eq-save-failure"));
    assert.equal(
      failure(),
      "Não foi possível ativar o slot 03. O slot 02 continua em uso.",
    );
    assert.equal(cards()[1].dataset.selected, "true");
    assert.equal(container.querySelector(".eq-editor-body").inert, false);

    offline = true;
    await click(cards()[2].querySelector(".eq-slot-open"));
    await until(() => /confirmar o slot/.test(failure()));
    assert.doesNotMatch(memory.textContent, /Em uso|indisponível/);
    for (const card of cards()) assert.equal(card.dataset.selected, "false");
    assert.equal(container.querySelector(".eq-editor-body").inert, true);
    assert.equal(
      memory.querySelector(".eq-save").textContent,
      "Gravar no headset",
    );

    offline = false;
    await click(button(memory, "Ler memória"));
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.equal(memory.querySelector(".eq-save-failure"), null);
    assert.equal(cards()[1].dataset.selected, "true");
  } finally {
    await unmount();
  }
});

test("a prévia troca o rótulo e os botões, e encerrar devolve o slot", async () => {
  const { cards, memory, container, headset, sent, unmount } = await mount();
  try {
    const state = () => container.querySelector(".eq-preview-state");
    const gain = () => headset.slots[1].active.bands[0].gainDb;
    const listen = () =>
      click(container.querySelector(".eq-preset-row .eq-preset-name"));
    const buttons = () =>
      [...memory.querySelectorAll(".eq-memory-actions button")].map((item) =>
        item.textContent.trim(),
      );
    const idle = ["Gravar no headset"];
    // O preset já aberto só toca depois do clique.
    assert.equal(state().textContent, "");
    assert.deepEqual(buttons(), idle);
    assert.equal(sent.length, 0);

    await listen();
    await until(() => gain() === 5);
    assert.equal(state().getAttribute("role"), "status");
    assert.equal(state().textContent, "Em prévia");
    assert.deepEqual(buttons(), ["Encerrar prévia", "Aplicar ao slot 02"]);
    assert.match(cards()[1].textContent, /Em usoEm prévia/);
    assert.doesNotMatch(cards()[1].textContent, /Não gravado/);
    assert.ok(container.querySelector(".eq-preset-row .eq-preview-icon"));

    await click(button(memory, "Encerrar prévia"));
    await until(() => cards()[1].dataset.selected === "true");
    assert.equal(gain(), 0);
    assert.equal(state().textContent, "");
    assert.deepEqual(buttons(), ["Gravar slot 02"]);
    assert.doesNotMatch(cards()[1].textContent, /prévia|Não gravado/);
    assert.equal(container.querySelector(".eq-preview-icon"), null);

    await listen();
    await until(() => gain() === 5);
    await click(button(memory, "Aplicar ao slot 02"));
    await until(() => /Não gravado/.test(cards()[1].textContent));
    assert.equal(gain(), 5, "o slot fica com o preset");
    assert.equal(cards()[1].dataset.selected, "true");
    assert.ok(!sent.some(({ kind }) => kind === "save"));
  } finally {
    await unmount();
  }
});

test("prévia interrompida: o aviso cita o slot e Restaurar slot devolve", async () => {
  let down = false;
  const { cards, memory, container, headset, sent, unmount } = await mount({
    onRead: (view) =>
      down && view({ availability: "communication_failure", memory: null }),
    onPreview: (_intent, view, preview) => {
      if (!down) return null;
      preview.live = false;
      return view({ availability: "communication_failure", memory: null });
    },
  });
  try {
    await click(container.querySelector(".eq-preset-row .eq-preset-name"));
    await until(() => headset.slots[1].active.bands[0].gainDb === 5);
    down = true;
    await click(button(memory, "Encerrar prévia"));
    await until(() => button(memory, "Restaurar slot 02"));
    assert.equal(button(memory, "Restaurar slot 02").disabled, true);
    down = false;
    await click(button(memory, "Ler memória"));
    const notice = memory.querySelector('.eq-save-failure[role="alert"]');
    assert.equal(
      notice.textContent,
      "A prévia de Rock foi interrompida. O slot 02 pode estar com as bandas dela.",
    );
    assert.equal(
      container.querySelector(".eq-preview-state").textContent,
      "Prévia indisponível",
    );
    const before = sent.length;
    await click(container.querySelector(".eq-preset-row .eq-preset-name"));
    assert.equal(sent.length, before, "nada toca antes de restaurar");
    await click(button(memory, "Restaurar slot 02"));
    await until(() => !button(memory, "Restaurar slot 02"));
    assert.equal(headset.slots[1].active.bands[0].gainDb, 0);
    assert.equal(memory.querySelector(".eq-save-failure"), null);
    assert.doesNotMatch(cards()[1].textContent, /Não gravado/);
  } finally {
    await unmount();
  }
});

test("a prévia em inglês", async () => {
  const { memory, container, unmount } = await mount({ locale: "en" });
  try {
    await click(container.querySelector(".eq-preset-row .eq-preset-name"));
    await until(() => button(memory, "End preview"));
    assert.ok(button(memory, "Apply to slot 02"));
    assert.equal(
      container.querySelector(".eq-preview-state").textContent,
      "Previewing",
    );
    await click(button(memory, "End preview"));
    await until(() => button(memory, "Save slot 02"));
  } finally {
    await unmount();
  }
});

const addPreset = {
  async novo(container) {
    await click(container.querySelector('[aria-label="Novo preset"]'));
    const input = container.querySelector("dialog form input");
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value",
      ).set.call(input, "novo");
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
  },
  async copia(container) {
    await openMenu(container.querySelector(".eq-preset-row"));
    await click(items().find((item) => item.textContent === "Duplicar"));
  },
  async importado(container) {
    await click(container.querySelector('[aria-label="Importar .astroeq"]'));
    await click(
      button(container.querySelector("dialog"), "Selecionar arquivo"),
    );
  },
};
const submit = (container) =>
  click(container.querySelector('dialog form button[type="submit"]'));
const plays = (sent) =>
  sent.filter(({ kind }) => kind === "preview").map(({ preset }) => preset);

for (const [name, fill] of Object.entries(addPreset)) {
  test(`preset adicionado (${name}) toca uma vez, também durante uma prévia`, async () => {
    for (const during of [false, true]) {
      const { container, library, sent, unmount } = await mount();
      try {
        if (during) {
          await click(container.querySelector(".eq-preset-name"));
          await until(() => plays(sent).length === 1);
        }
        await fill(container);
        await submit(container);
        await until(() => plays(sent).includes(name), "o novo preset toca");
        await act(() => new Promise((resolve) => setTimeout(resolve, 250)));
        assert.equal(library.snapshot().selected, name);
        assert.deepEqual(plays(sent), during ? ["Rock", name] : [name]);
      } finally {
        await unmount();
      }
    }
  });
}

test("preset adicionado sem permissão para tocar só é selecionado", async () => {
  const { container, library, sent, unmount } = await mount({
    writable: false,
  });
  try {
    await addPreset.copia(container);
    await submit(container);
    assert.equal(library.snapshot().selected, "copia");
    assert.equal(sent.length, 0);
  } finally {
    await unmount();
  }
});

test("ir a Controles durante uma prévia e voltar abre o slot em uso", async () => {
  const { container, headset, library, show, giveBack, unmount } =
    await mount();
  try {
    // Como depois de abrir o Alloy: edição pendente no slot 02, preset aberto.
    headset.slots[1].active.bands = bands(-7);
    await show(false);
    await show(true);
    await until(() => /Não gravado/.test(container.textContent));
    assert.equal(library.snapshot().selected, "custom");
    await click(container.querySelector(".eq-preset-name"));
    await until(() => headset.slots[1].active.bands[0].gainDb === 5);
    await show(false);
    giveBack();
    await show(true);
    await until(() =>
      container.querySelector('.eq-slot[data-selected="true"]'),
    );
    const card = container.querySelector('.eq-slot[data-selected="true"]');
    assert.match(card.textContent, /02MUSICEm usoNão gravado/);
    const { selected } = library.snapshot();
    assert.equal(library.get(selected).draft[0].gainDb, -7);
  } finally {
    await unmount();
  }
});

/** O que a janela informa ao voltar de oculta ou de outra janela. */
async function visibility(state) {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => state,
  });
  await act(async () =>
    document.dispatchEvent(new window.Event("visibilitychange")),
  );
  await settle();
}
const off = (view, fields) =>
  view({ availability: "temporarily_unavailable", memory: null, ...fields });

test("abrir o Equalizador lê a memória uma vez, sem escrever nada", async () => {
  let release;
  const { cards, memory, container, reads, sent, library, show, unmount } =
    await mount({
      loaded: false,
      wrap: (page) => createElement(StrictMode, null, page),
      onRead: () => new Promise((resolve) => (release = resolve)),
    });
  try {
    await until(() => release);
    assert.equal(reads.length, 1);
    assert.deepEqual(
      cards().map((card) => card.textContent.slice(2)),
      ["—", "—", "—"],
      "não lido não é vazio nem indisponível",
    );
    const reading = () => memory.querySelector(".eq-memory-state");
    // REF-086: o aviso só aparece quando a leitura passa de 0,4 s.
    assert.equal(reading(), null);
    assert.equal(container.querySelector(".eq-preview-state").textContent, "");
    assert.equal(button(memory, "Ler memória"), undefined);
    await until(() => reading());
    assert.equal(reading().textContent, "Lendo…");
    assert.equal(
      container.querySelector(".eq-preview-state").textContent,
      "Lendo a memória…",
    );
    assert.equal(memory.getAttribute("aria-busy"), "true");
    await act(async () => release(null));
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.equal(reading(), null);
    assert.equal(button(memory, "Ler memória"), undefined);
    assert.equal(container.querySelector(".eq-preview-state").textContent, "");
    assert.equal(library.snapshot().selected, "custom", "o preset fica aberto");

    // Voltar à tela lê de novo, uma vez.
    await show(false);
    release = undefined;
    await show(true);
    await until(() => release);
    await act(async () => release(null));
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.equal(reads.length, 2);
    assert.equal(sent.length, 0);
  } finally {
    await unmount();
  }
});

test("a leitura espera o backend saber que o Equalizador está aberto", async () => {
  const { setAstroActivity } = await server.ssrLoadModule(
    "/src/features/astro/client.ts",
  );
  let announced;
  mockIPC(() => new Promise((resolve) => (announced = resolve)));
  setAstroActivity({ kind: "home" });
  const { cards, reads, unmount } = await mount({ loaded: false });
  try {
    await act(() => new Promise((resolve) => setTimeout(resolve, 30)));
    assert.equal(reads.length, 0);
    await act(async () => announced());
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.equal(reads.length, 1);
  } finally {
    await unmount();
  }
});

test("uma falha na leitura oferece Ler memória e não se repete sozinha", async () => {
  let down = true;
  const { cards, memory, reads, unmount } = await mount({
    loaded: false,
    onRead: (view) =>
      down && view({ availability: "communication_failure", memory: null }),
  });
  try {
    await until(() => button(memory, "Ler memória"));
    assert.match(memory.textContent, /Leitura da memória indisponível/);
    assert.match(cards()[0].textContent, /Indisponível/);
    await visibility("visible");
    assert.equal(reads.length, 1);
    down = false;
    await click(button(memory, "Ler memória"));
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.equal(button(memory, "Ler memória"), undefined);
  } finally {
    await unmount();
  }
});

test("sem resposta do headset, a memória é lida quando a janela volta", async () => {
  let away = true;
  const { cards, memory, reads, unmount } = await mount({
    loaded: false,
    onRead: (view) => away && off(view),
  });
  try {
    await until(() => button(memory, "Ler memória"));
    away = false;
    await visibility("hidden");
    assert.equal(reads.length, 1, "nada com a janela oculta");
    await visibility("visible");
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.equal(reads.length, 2);
  } finally {
    await unmount();
  }
});

test("com a janela oculta, a primeira leitura espera ela aparecer", async () => {
  await visibility("hidden");
  const { cards, memory, reads, unmount } = await mount({ loaded: false });
  try {
    await act(() => new Promise((resolve) => setTimeout(resolve, 30)));
    assert.equal(reads.length, 0);
    assert.ok(memory.querySelector(".eq-memory-state"));
    await visibility("visible");
    await until(() => /Em uso/.test(cards()[1].textContent));
  } finally {
    await visibility("visible");
    await unmount();
  }
});

test("com o headset em uso por outro Alloy, só o usuário tenta de novo", async () => {
  let held = true;
  const { cards, memory, reads, unmount } = await mount({
    loaded: false,
    onRead: (view) =>
      held &&
      off(view, { physicalSafety: { state: "in_use", owner: "stable" } }),
  });
  try {
    await until(() => button(memory, "Tentar novamente"));
    assert.equal(button(memory, "Ler memória"), undefined, "um botão só");
    await visibility("visible");
    assert.equal(reads.length, 1);
    held = false;
    await click(button(memory, "Tentar novamente"));
    await until(() => /Em uso/.test(cards()[1].textContent));
  } finally {
    await unmount();
  }
});

test("uma leitura que encontra uma mudança se refaz sem clique", async () => {
  let unstable = true;
  const { cards, memory, reads, unmount } = await mount({
    loaded: false,
    onRead: (view) => unstable && view({ availability: "stale", memory: null }),
  });
  try {
    await until(() => /Lendo de novo/.test(memory.textContent));
    assert.equal(button(memory, "Ler memória"), undefined);
    unstable = false;
    await visibility("visible");
    await until(() => /Em uso/.test(cards()[1].textContent));
    assert.doesNotMatch(memory.textContent, /mudou durante/);
    assert.equal(reads.length, 2);
  } finally {
    await unmount();
  }
});

test("com o acesso negado, nada é lido", async () => {
  const { memory, reads, show, unmount } = await mount();
  try {
    await show(false);
    const before = reads.length;
    await show({ access: "permission_denied" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 30)));
    assert.equal(reads.length, before);
    const now = document.querySelector(".eq-memory");
    assert.match(now.textContent, /Acesso HID negado/);
    assert.equal(button(now, "Ler memória").disabled, true);
    assert.notEqual(now, memory);
  } finally {
    await unmount();
  }
});

test("REF-064: a leitura dos slots espera a base e começa sozinha", async () => {
  const { memory, cards, reads, show, container, unmount } = await mount({
    loaded: false,
    fields: { connecting: true, headset: "unknown" },
  });
  try {
    const state = () => memory.querySelector(".eq-memory-state")?.textContent;
    // A janela oculta e reaberta durante a espera não muda nada.
    await act(async () => window.dispatchEvent(new window.Event("focus")));
    await settle();
    assert.equal(state(), "Conectando…");
    assert.equal(button(memory, "Ler memória"), undefined);
    assert.equal(memory.querySelector(".eq-save").disabled, true);
    assert.deepEqual(
      cards().map((card) => card.querySelector(".eq-slot-open").textContent),
      ["01—", "02—", "03—"],
    );
    assert.equal(
      container.querySelector(".eq-preview-state").textContent,
      "",
      "o painel já diz o motivo",
    );
    assert.equal(container.querySelector(".eq-editor-body").inert, false);
    assert.equal(reads.length, 0);
    await show({ connecting: false, headset: "connected" });
    await until(() => /MUSIC/.test(memory.textContent));
    // Um "Ler memória" clicado antes ainda pode estar dando sinal (REF-086).
    await until(() => state() === undefined);
    assert.ok(reads.length > 0);
  } finally {
    await unmount();
  }
});

test("REF-068: base bloqueada troca a falha de leitura pelo aviso", async () => {
  let blocked = true;
  const { cards, reads, show, unmount } = await mount({
    loaded: false,
    fields: { usbBlocked: true, headset: "unknown" },
    onRead: (view) =>
      blocked && view({ availability: "communication_failure", memory: null }),
  });
  try {
    const panel = () => document.querySelector(".eq-memory");
    await until(() => /Indisponível/.test(cards()[0].textContent));
    assert.equal(
      panel().querySelector(".astro-blocked").textContent,
      "Base bloqueada por segurança. Reconecte o cabo USB da base para liberar.",
    );
    assert.doesNotMatch(panel().textContent, /Leitura da memória/);
    assert.equal(button(panel(), "Ler memória"), undefined);
    assert.equal(panel().querySelector(".eq-save").disabled, true);
    // Liberada na mesma conexão, os slots voltam sem clique.
    const before = reads.length;
    blocked = false;
    await show({ usbBlocked: false, headset: "connected" });
    await until(() => /MUSIC/.test(panel().textContent));
    assert.ok(reads.length > before);
    assert.equal(panel().querySelector(".astro-blocked"), null);
    // Bloqueada depois de uma leitura, a memória lida não autoriza gravar.
    blocked = true;
    await show({ usbBlocked: true, headset: "unknown" });
    await until(() => reads.length > before + 1);
    await settle();
    assert.ok(panel().querySelector(".astro-blocked"));
    assert.equal(button(panel(), "Ler memória"), undefined);
    assert.equal(panel().querySelector(".eq-save").disabled, true);
  } finally {
    await unmount();
  }
});
