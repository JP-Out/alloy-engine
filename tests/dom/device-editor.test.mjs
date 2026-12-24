// REF-065: janela Editar dispositivo. Nome e desenho são um rascunho só, com
// prévia; Confirmar grava os dois juntos, e a Home e as Configurações mostram o
// desenho salvo. Roda em processo próprio (veja o script `test`): registra
// globais de DOM.
import assert from "node:assert/strict";
import { readdir } from "node:fs/promises";
import { after, afterEach, before, beforeEach, test } from "node:test";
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

const VATA = "redragon_vata_pro_abnt2";
const DEX = "logitech_superlight2_dex";
const A50 = "astro_a50_gen4_pc_xbox";
const finishes = ["teal", "green", "black", "white", "blue", "red", "yellow"];

let server;
let visuals;
let DeviceSettingsTop;
let DeviceCard;
let container;
let root;
let saved;
let outcome;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  visuals = await server.ssrLoadModule("/src/lib/device-visuals.ts");
  ({ DeviceSettingsTop } = await server.ssrLoadModule(
    "/src/features/settings/device-name.tsx",
  ));
  ({ DeviceCard } = await server.ssrLoadModule(
    "/src/features/home/device-card.tsx",
  ));
});

after(async () => {
  await server?.close();
  window.close();
});

beforeEach(() => {
  mockIPC(() => null);
  saved = [];
  outcome = async () => true;
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
});

const settings = (props = {}) =>
  act(async () =>
    root.render(
      createElement(DeviceSettingsTop, {
        heading: { current: null },
        model: A50,
        editable: true,
        original: "ASTRO A50",
        preferences: undefined,
        busy: false,
        error: null,
        onSave: (next) => {
          saved.push(next);
          return outcome();
        },
        ...props,
      }),
    ),
  );
const editor = () => document.querySelector("dialog.device-editor");
const warning = () => document.querySelector("dialog.device-editor-confirm");
const button = (label, scope = editor()) =>
  [...scope.querySelectorAll("button")].find(
    (item) =>
      item.textContent === label || item.getAttribute("aria-label") === label,
  );
const click = async (element) => {
  assert.ok(element, "o controle existe");
  await act(async () => element.click());
  await settle();
};
const open = async (props) => {
  await settings(props);
  await click(button("Editar dispositivo", container));
};
const option = (label) =>
  [...editor().querySelectorAll("[type=radio]")].find(
    (input) =>
      (input.getAttribute("aria-label") ?? input.parentElement.textContent) ===
      label,
  );
const drawn = (scope) =>
  scope
    .querySelector("img")
    .getAttribute("src")
    .match(/([^/]+)\.svg/)[1];
const caption = () =>
  editor().querySelector(".device-editor-caption").firstElementChild
    .textContent;
const field = () => editor().querySelector("input:not([type=radio])");
const type = (value) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    ).set.call(field(), value);
    field().dispatchEvent(new window.Event("input", { bubbles: true }));
  });
const submit = async () => {
  await act(async () =>
    editor()
      .querySelector("form")
      .dispatchEvent(
        new window.Event("submit", { bubbles: true, cancelable: true }),
      ),
  );
  await settle();
};
const escape = (dialog) =>
  act(async () => {
    dialog.dispatchEvent(new window.Event("cancel", { cancelable: true }));
  });

/** Todas as aparências possíveis de cada modelo. */
function* appearances() {
  for (const finish of finishes)
    for (const wireless of [true, false]) {
      yield [DEX, { kind: "mouse", finish, wireless }];
      for (const extra of [true, false]) {
        yield [A50, { kind: "headset", finish, wireless, microphone: extra }];
        yield [VATA, { kind: "keyboard", finish, wireless, numpad: extra }];
      }
    }
}

test("as 70 combinações têm um desenho próprio, sem arquivo faltando ou sobrando", async () => {
  const files = await readdir(
    new URL("../../src/assets/alloy-core/", import.meta.url),
  );
  const names = [];
  for (const [model, appearance] of appearances()) {
    const name = visuals.drawingName(appearance);
    names.push(`${name}.svg`);
    assert.ok(visuals.deviceImage(model, appearance)?.includes(`/${name}.svg`));
  }
  assert.equal(names.length, 70);
  assert.deepEqual(names.sort(), files.sort());
});

test("um desenho de outra categoria não vale: fica o inicial do modelo", () => {
  const mouse = { kind: "mouse", finish: "red", wireless: true };
  assert.equal(visuals.deviceImage(A50, mouse), visuals.deviceImage(A50));
  assert.equal(visuals.deviceImage("unknown", mouse), null);
});

test("cada aparelho tem só as opções da sua categoria", async () => {
  const groups = () =>
    [...editor().querySelectorAll("[role=radiogroup]")].map(
      (group) =>
        document.getElementById(group.getAttribute("aria-labelledby"))
          .textContent,
    );
  for (const [model, expected, initial] of [
    [A50, ["Acabamento", "Conexão", "Microfone"], "headset-teal-wireless-mic"],
    [DEX, ["Acabamento", "Conexão"], "mouse-teal-wireless"],
    [VATA, ["Acabamento", "Conexão", "Formato"], "keyboard-teal-wired-numpad"],
  ]) {
    await open({ model });
    assert.deepEqual(groups(), expected);
    assert.equal(drawn(editor()), initial);
    await click(button("Cancelar"));
  }
});

test("a prévia acompanha o rascunho e Confirmar grava nome e aparência juntos", async () => {
  await open();
  await type("  Fone da mesa ");
  await click(option("Azul · Aço temperado"));
  await click(option("Com fio"));
  await click(option("Sem microfone"));
  assert.equal(caption(), "Fone da mesa");
  assert.equal(drawn(editor()), "headset-blue-wired-no-mic");
  assert.equal(
    drawn(container.querySelector(".device-identity")),
    "headset-teal-wireless-mic",
    "fora da janela nada muda",
  );
  await submit();
  assert.deepEqual(saved, [
    {
      name: "Fone da mesa",
      appearance: {
        kind: "headset",
        finish: "blue",
        wireless: false,
        microphone: false,
      },
    },
  ]);
  assert.equal(editor(), null);
});

test("mudar só a aparência não transforma o nome original em personalizado", async () => {
  await open();
  await click(option("Verde · Oliva mineral"));
  await submit();
  assert.equal(saved[0].name, null);
  assert.equal(saved[0].appearance.finish, "green");
});

test("Cancelar, X e Esc não gravam nada e o rascunho não volta", async () => {
  for (const leave of [
    () => click(button("Cancelar")),
    () => click(button("Fechar")),
    () => escape(editor()),
  ]) {
    await open();
    await type("Descartado");
    await click(option("Vermelho · Óxido acetinado"));
    await leave();
    assert.equal(editor(), null);
    await open();
    assert.equal(field().value, "ASTRO A50");
    assert.equal(drawn(editor()), "headset-teal-wireless-mic");
    await click(button("Cancelar"));
  }
  assert.deepEqual(saved, []);
});

test("nome inválido: Confirmar segue ativo, mostra o erro, foca o campo e não grava", async () => {
  await open();
  await type(" ");
  assert.equal(button("Confirmar").disabled, false);
  button("Confirmar").focus();
  await submit();
  assert.match(
    editor().querySelector("[role=alert]").textContent,
    /Use de 1 a 64 caracteres/,
  );
  assert.equal(document.activeElement, field());
  assert.equal(caption(), "ASTRO A50");
  assert.deepEqual(saved, []);
  await type("Fone");
  assert.equal(editor().querySelector("[role=alert]"), null);
});

test("durante a gravação nada fecha a janela; a falha mantém o rascunho", async () => {
  let finish;
  outcome = () => new Promise((resolve) => (finish = resolve));
  await open();
  await type("Fone");
  await click(option("Preto · Titânio escovado"));
  await submit();
  for (const label of ["Cancelar", "Fechar", "Salvando…"])
    assert.equal(button(label).disabled, true, label);
  await escape(editor());
  await submit();
  assert.ok(editor());
  assert.equal(saved.length, 1);

  await settings({ error: "Falha ao salvar. Seu rascunho foi preservado." });
  await act(async () => finish(false));
  await settle();
  assert.match(
    editor().querySelector("[role=alert]").textContent,
    /Falha ao salvar/,
  );
  assert.equal(field().value, "Fone");
  assert.equal(drawn(editor()), "headset-black-wireless-mic");
  assert.equal(document.activeElement, button("Confirmar"));
});

test("Restaurar padrão muda só o rascunho; Esc fecha só o aviso", async () => {
  const preferences = {
    customName: "Fone",
    appearance: {
      kind: "headset",
      finish: "yellow",
      wireless: false,
      microphone: true,
    },
  };
  await open({ preferences });
  assert.equal(drawn(editor()), "headset-yellow-wired-mic");
  await type("Outro");
  await click(button("Restaurar padrão"));
  await escape(warning());
  assert.equal(warning(), null);
  assert.equal(field().value, "Outro", "o rascunho continua");
  await click(button("Restaurar padrão"));
  await click(button("Confirmar", warning()));
  assert.equal(field().value, "ASTRO A50");
  assert.equal(drawn(editor()), "headset-teal-wireless-mic");
  assert.deepEqual(saved, [], "falta o Confirmar da janela");
  await submit();
  assert.deepEqual(saved, [{ name: null, appearance: null }]);
});

test("a Home e as Configurações mostram o desenho salvo", async () => {
  const appearance = {
    kind: "keyboard",
    finish: "white",
    wireless: true,
    numpad: false,
  };
  await settings({ model: VATA, preferences: { appearance } });
  assert.equal(drawn(container), "keyboard-white-wireless-compact");
  await act(async () =>
    root.render(createElement(DeviceCard, { device: vata, appearance })),
  );
  assert.equal(drawn(container), "keyboard-white-wireless-compact");
});

test("aparelho não reconhecido: sem o botão e com o nome original", async () => {
  await settings({ editable: false, preferences: { customName: "Fone" } });
  assert.equal(container.querySelector("button"), null);
  assert.equal(
    container.querySelector(".device-local-name").textContent,
    "ASTRO A50",
  );
});
