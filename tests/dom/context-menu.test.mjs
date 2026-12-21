// REF-009 e REF-019: o menu de contexto do Alloy Engine substitui o do
// WebKitGTK em toda a interface (Geral, Texto selecionado e Campo editável),
// e as imagens deixam de oferecer as ações de navegador.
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
  vataState,
  window,
} from "./support.mjs";

let server;
let App;
let ContextMenu;
let menuPosition;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ App } = await server.ssrLoadModule("/src/app.tsx"));
  ({ ContextMenu, menuPosition } = await server.ssrLoadModule(
    "/src/features/navigation/context-menu.tsx",
  ));
});

after(async () => {
  clearMocks();
  await server?.close();
  window.close();
});

/** Monta só o menu, com o conteúdo `html` ao lado, e devolve o contêiner. */
async function mount(back, html = "") {
  const container = document.createElement("div");
  document.body.append(container);
  const host = document.createElement("div");
  host.innerHTML = html;
  container.append(host);
  const slot = document.createElement("div");
  container.append(slot);
  const root = createRoot(slot);
  await act(async () => root.render(createElement(ContextMenu, { back })));
  return {
    host,
    async unmount() {
      await act(async () => root.unmount());
      container.remove();
    },
  };
}

/** Botão direito sobre `target` (ou a tecla Menu, sem posição). */
async function contextmenu(target, { keyboard = false } = {}) {
  const event = new window.MouseEvent("contextmenu", {
    bubbles: true,
    cancelable: true,
    button: keyboard ? 0 : 2,
    clientX: keyboard ? 0 : 40,
    clientY: keyboard ? 0 : 30,
  });
  await act(async () => {
    target.dispatchEvent(event);
  });
  await settle();
  return event;
}

async function press(key, target = document.activeElement) {
  const event = new window.KeyboardEvent("keydown", {
    key,
    bubbles: true,
    cancelable: true,
  });
  await act(async () => {
    target.dispatchEvent(event);
  });
  await settle();
  return event;
}

async function click(element) {
  await act(async () => element.click());
  await settle();
}

const menu = () => document.querySelector(".context-menu[role=menu]");
/** Itens do menu aberto: rótulo, ícone decorativo e disponibilidade. */
const items = () =>
  menu()
    ? [...menu().querySelectorAll("[role=menuitem]")].map((item) => ({
        label: item.textContent,
        icon: !!item.querySelector("svg[aria-hidden]"),
        enabled: !item.disabled,
      }))
    : null;
const item = (label) =>
  [...(menu()?.querySelectorAll("[role=menuitem]") ?? [])].find(
    (element) => element.textContent === label,
  );

test("posição: a 4 px do ponteiro, virando nas bordas e a 8 px delas", () => {
  const view = { width: 400, height: 300 };
  const box = { width: 140, height: 84 };
  assert.deepEqual(menuPosition({ x: 40, y: 30 }, box, view), {
    left: 44,
    top: 34,
  });
  // Perto da borda direita abre à esquerda; perto da inferior, acima.
  assert.deepEqual(menuPosition({ x: 380, y: 290 }, box, view), {
    left: 236,
    top: 202,
  });
  // Sem espaço dos dois lados, fica a 8 px das bordas.
  assert.deepEqual(
    menuPosition({ x: 2, y: 2 }, { width: 390, height: 290 }, view),
    { left: 8, top: 8 },
  );
});

test("Geral: Voltar e Recarregar, sem o menu do WebKitGTK, também sobre imagens", async () => {
  let backs = 0;
  const view = await mount(
    () => backs++,
    '<p class="area">Área</p><img class="photo" alt="" src="data:," />',
  );
  try {
    for (const selector of [".area", ".photo"]) {
      const event = await contextmenu(view.host.querySelector(selector));
      assert.equal(event.defaultPrevented, true, selector);
      assert.deepEqual(items(), [
        { label: "Voltar", icon: true, enabled: true },
        { label: "Recarregar", icon: true, enabled: true },
      ]);
      assert.equal(menu().getAttribute("aria-label"), "Menu de contexto");
      assert.equal(document.activeElement, item("Voltar"), "foco no 1º item");
      await press("Escape");
      assert.equal(menu(), null);
    }
    await contextmenu(view.host.querySelector(".area"));
    await click(item("Voltar"));
    assert.equal(backs, 1, "Voltar usa a ação de retorno existente");
    assert.equal(menu(), null);
  } finally {
    await view.unmount();
  }
});

test("Geral sem tela anterior: Voltar desabilitado e fora da navegação", async () => {
  const view = await mount(null, '<p class="area">Área</p>');
  try {
    await contextmenu(view.host.querySelector(".area"));
    assert.deepEqual(
      items().map(({ label, enabled }) => [label, enabled]),
      [
        ["Voltar", false],
        ["Recarregar", true],
      ],
    );
    assert.equal(document.activeElement, item("Recarregar"));
    await press("ArrowDown");
    assert.equal(document.activeElement, item("Recarregar"));
  } finally {
    await view.unmount();
  }
});

test("menus próprios de um controle têm precedência", async () => {
  const view = await mount(() => {}, '<div class="own">Preset</div>');
  try {
    const own = view.host.querySelector(".own");
    own.addEventListener("contextmenu", (event) => event.preventDefault());
    await contextmenu(own);
    assert.equal(menu(), null);
  } finally {
    await view.unmount();
  }
});

test("Texto selecionado: só Copiar, que copia a seleção", async () => {
  const view = await mount(() => {}, '<p class="text">Texto do aplicativo</p>');
  const commands = [];
  const original = document.execCommand;
  document.execCommand = (command) => {
    commands.push([command, document.getSelection().toString()]);
    return true;
  };
  try {
    const text = view.host.querySelector(".text");
    const range = document.createRange();
    range.selectNodeContents(text);
    document.getSelection().removeAllRanges();
    document.getSelection().addRange(range);
    await contextmenu(text, { keyboard: true });
    assert.deepEqual(items(), [{ label: "Copiar", icon: true, enabled: true }]);
    await click(item("Copiar"));
    assert.deepEqual(commands, [["copy", "Texto do aplicativo"]]);
    assert.equal(menu(), null);
  } finally {
    document.execCommand = original;
    document.getSelection().removeAllRanges();
    await view.unmount();
  }
});

test("Campo editável: Recortar, Copiar, Colar e Selecionar tudo, pela seleção", async () => {
  const view = await mount(
    () => {},
    '<input class="name" value="Fone da sala" /><input class="fixed" readonly value="ABNT2" />',
  );
  const commands = [];
  const original = document.execCommand;
  document.execCommand = (command) => {
    const field = document.activeElement;
    commands.push([command, field.selectionStart, field.selectionEnd]);
    return true;
  };
  try {
    const name = view.host.querySelector(".name");
    name.focus();
    name.setSelectionRange(0, 4);
    await contextmenu(name);
    assert.deepEqual(items(), [
      { label: "Recortar", icon: true, enabled: true },
      { label: "Copiar", icon: true, enabled: true },
      { label: "Colar", icon: true, enabled: true },
      { label: "Selecionar tudo", icon: true, enabled: true },
    ]);
    // A ação volta ao campo com a seleção que ele tinha.
    for (const [label, command] of [
      ["Recortar", "cut"],
      ["Copiar", "copy"],
      ["Colar", "paste"],
    ]) {
      if (!menu()) await contextmenu(name);
      // Mesmo que o cursor do campo mude com o menu aberto, a ação usa a
      // seleção do momento em que o menu abriu.
      name.setSelectionRange(9, 9);
      await click(item(label));
      assert.equal(document.activeElement, name, label);
      assert.deepEqual(commands.at(-1), [command, 0, 4]);
    }

    // Sem seleção, Recortar e Copiar ficam desabilitados.
    name.setSelectionRange(2, 2);
    await contextmenu(name);
    assert.deepEqual(
      items().map(({ enabled }) => enabled),
      [false, false, true, true],
    );
    await click(item("Selecionar tudo"));
    assert.equal(document.activeElement, name);
    assert.deepEqual(
      [name.selectionStart, name.selectionEnd],
      [0, "Fone da sala".length],
    );

    // Somente leitura: copia, mas não recorta nem cola.
    const fixed = view.host.querySelector(".fixed");
    fixed.focus();
    fixed.setSelectionRange(0, 5);
    await contextmenu(fixed);
    assert.deepEqual(
      items().map(({ enabled }) => enabled),
      [false, true, false, true],
    );
  } finally {
    document.execCommand = original;
    await view.unmount();
  }
});

test("teclado: setas, Esc consumido com o foco de volta e clique fora fecha", async () => {
  const view = await mount(
    () => {},
    '<button class="origin">Origem</button><p class="area">Área</p>',
  );
  try {
    const origin = view.host.querySelector(".origin");
    origin.focus();
    await contextmenu(origin, { keyboard: true });
    assert.equal(document.activeElement, item("Voltar"));
    await press("ArrowDown");
    assert.equal(document.activeElement, item("Recarregar"));
    await press("ArrowDown");
    assert.equal(document.activeElement, item("Voltar"), "volta ao início");
    await press("End");
    assert.equal(document.activeElement, item("Recarregar"));
    const escape = await press("Escape");
    assert.equal(escape.defaultPrevented, true, "Esc não volta de tela");
    assert.equal(menu(), null);
    assert.equal(document.activeElement, origin);

    await contextmenu(view.host.querySelector(".area"));
    await act(async () => {
      view.host
        .querySelector(".area")
        .dispatchEvent(
          new window.PointerEvent("pointerdown", { bubbles: true }),
        );
    });
    await settle();
    assert.equal(menu(), null);
  } finally {
    await view.unmount();
  }
});

test("no App: Voltar só fora da Home, volta como a seta; imagens sem menu de navegador", async () => {
  const responses = {
    get_settings: () => settings,
    list_inventory: () => inventory,
    refresh_inventory: () => inventory,
    watch_inventory: () => inventory,
    get_home_view_preference: () => ({ view: "grid", revision: 0 }),
    save_session_route: () => [],
    watch_vata: () => vataState,
  };
  mockIPC((command, args) => responses[command]?.(args) ?? null);
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(createElement(App)));
  await settle();
  try {
    const card = () => document.querySelector(`[data-device-id="${vata.id}"]`);
    const image = card().querySelector("img");
    assert.ok(image, "o cartão tem a imagem do periférico");
    const event = await contextmenu(image);
    assert.equal(event.defaultPrevented, true);
    assert.deepEqual(
      items().map(({ label, enabled }) => [label, enabled]),
      [
        ["Voltar", false],
        ["Recarregar", true],
      ],
    );
    await press("Escape");

    await click(card());
    assert.equal(document.querySelector("h1")?.textContent, "Iluminação");
    await contextmenu(document.querySelector("h1"));
    assert.equal(item("Voltar").disabled, false);
    await click(item("Voltar"));
    assert.equal(document.querySelector(".device-layout"), null, "Home");
    assert.equal(document.activeElement, card());
  } finally {
    await act(async () => root.unmount());
    container.remove();
    clearMocks();
  }
});
