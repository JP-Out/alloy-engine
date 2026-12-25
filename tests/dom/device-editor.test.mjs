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
let calls;
let events;
let shown;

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
  calls = [];
  events = {};
  shown = [];
  // O jsdom não tem rolagem.
  window.Element.prototype.scrollIntoView = function () {
    shown.push(this.textContent);
  };
  mockIPC((command, args) => {
    calls.push(command);
    if (args?.events) events[command] = args.events;
    return null;
  });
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
const type = (value, input = field()) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    ).set.call(input, value);
    input.dispatchEvent(new window.Event("input", { bubbles: true }));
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
    [
      A50,
      ["Aparência", "Acabamento", "Conexão", "Microfone"],
      "headset-teal-wireless-mic",
    ],
    [DEX, ["Aparência", "Acabamento", "Conexão"], "mouse-teal-wireless"],
    [
      VATA,
      ["Aparência", "Acabamento", "Conexão", "Formato"],
      "keyboard-teal-wired-numpad",
    ],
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
      picture: null,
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
  assert.deepEqual(saved, [{ name: null, appearance: null, picture: null }]);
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

// REF-066: imagem do usuário.
const INICIAL = { scale: 100, rotation: 0, x: 0, y: 0 };
const FOTO = {
  id: "0b8f4c52-7a0f-4a52-9d2b-3c1f7c1e2a10",
  name: "foto.png",
  framing: INICIAL,
};
const send = (event, command = "watch_device_picture") =>
  act(async () => events[command].onmessage(event));
const area = () => editor().querySelector(".device-editor-drop");
const alert = () => editor().querySelector("[role=alert]")?.textContent;
const source = (scope) => scope.querySelector("img").getAttribute("src");
const address = (id) => `alloy-image://localhost/${id}`;

test("Imagem personalizada: sem imagem não confirma; importar mostra a prévia e grava", async () => {
  await open();
  await click(option("Imagem personalizada"));
  assert.equal(option("Petróleo · Original"), undefined);
  assert.match(area().textContent, /Arraste e solte sua imagem/);
  assert.equal(button("Confirmar").disabled, true);
  await submit();
  assert.deepEqual(saved, []);
  assert.equal(drawn(editor()), "headset-teal-wireless-mic");

  await send({ kind: "over" });
  assert.equal(area().textContent, "Solte a imagem aqui");
  await send({ kind: "leave" });
  await click(button("Selecionar arquivo"));
  await send({ kind: "importing" }, "choose_device_picture");
  assert.equal(area().textContent, "Importando…");
  assert.equal(button("Confirmar").disabled, true);
  await send(
    { kind: "imported", id: FOTO.id, name: FOTO.name },
    "choose_device_picture",
  );
  assert.equal(area(), null);
  assert.equal(document.activeElement, button("Substituir imagem"));
  assert.equal(source(editor()), address(FOTO.id));
  assert.match(
    editor().querySelector(".device-editor-caption").textContent,
    /responsabilidade do usuário/,
  );
  await submit();
  assert.deepEqual(saved, [
    {
      name: null,
      appearance: null,
      picture: { id: FOTO.id, active: true, framing: INICIAL },
    },
  ]);
});

test("um erro mostra o motivo e mantém a imagem anterior", async () => {
  await open({ preferences: { picture: { ...FOTO, active: true } } });
  for (const [reason, text] of [
    ["format", "Use uma imagem PNG, JPEG ou WebP."],
    ["too_large", "Use uma imagem de até 20 MB e 64 megapixels."],
    ["unreadable", "Não foi possível abrir a imagem."],
    ["multiple", "Use uma imagem por vez."],
  ]) {
    await send({ kind: "importing" });
    assert.equal(alert(), undefined);
    assert.equal(button("Importando…").disabled, true);
    await send({ kind: "refused", reason });
    assert.equal(alert(), text);
    assert.equal(source(editor()), address(FOTO.id));
    assert.equal(button("Confirmar").disabled, false);
  }
  // Cada recusa traz o erro para a vista, também a repetida.
  shown.length = 0;
  await send({ kind: "refused", reason: "multiple" });
  await send({ kind: "refused", reason: "multiple" });
  assert.deepEqual(shown, [
    "Use uma imagem por vez.",
    "Use uma imagem por vez.",
  ]);
  // Soltar outro arquivo sobre a prévia substitui a imagem.
  await send({ kind: "over" });
  assert.ok(editor().querySelector(".device-editor-stage[data-over]"));
  await send({ kind: "imported", id: "outra", name: "outra.webp" });
  assert.equal(source(editor()), address("outra"));
  assert.equal(alert(), undefined);
  assert.match(editor().textContent, /outra\.webp/);
});

test("alternar a aparência guarda o desenho e a imagem", async () => {
  await open({ preferences: { picture: { ...FOTO, active: true } } });
  await click(option("Alloy Core"));
  await click(option("Azul · Aço temperado"));
  assert.equal(drawn(editor()), "headset-blue-wireless-mic");
  await click(option("Imagem personalizada"));
  assert.equal(source(editor()), address(FOTO.id));
  await click(option("Alloy Core"));
  assert.equal(drawn(editor()), "headset-blue-wireless-mic");
  await submit();
  assert.deepEqual(saved[0].picture, {
    id: FOTO.id,
    active: false,
    framing: INICIAL,
  });
  assert.equal(saved[0].appearance.finish, "blue");
});

test("arquivos soltos só valem com a opção escolhida; fechar interrompe e descarta", async () => {
  await open();
  assert.equal(events.watch_device_picture, undefined);
  await click(option("Imagem personalizada"));
  assert.ok(events.watch_device_picture);
  await click(option("Alloy Core"));
  assert.equal(calls.at(-1), "unwatch_device_picture");
  await click(option("Imagem personalizada"));
  await send({ kind: "importing" });
  calls = [];
  await click(button("Cancelar"));
  assert.equal(editor(), null);
  assert.deepEqual(calls.sort(), [
    "discard_device_picture",
    "unwatch_device_picture",
  ]);
  assert.deepEqual(saved, []);
});

test("Restaurar padrão avisa da remoção quando há imagem, mesmo sem uso", async () => {
  await open({ preferences: { picture: { ...FOTO, active: false } } });
  await click(button("Restaurar padrão"));
  assert.match(warning().textContent, /A imagem importada será removida\./);
  await click(button("Confirmar", warning()));
  await submit();
  assert.deepEqual(saved, [{ name: null, appearance: null, picture: null }]);
  await open();
  await click(button("Restaurar padrão"));
  assert.doesNotMatch(warning().textContent, /imagem importada/);
});

test("a imagem em uso aparece na Home e nas Configurações; sem a cópia, o desenho", async () => {
  const preferences = { picture: { ...FOTO, active: true } };
  await settings({ preferences });
  assert.equal(source(container), address(FOTO.id));
  await act(async () =>
    root.render(createElement(DeviceCard, { device: vata, ...preferences })),
  );
  assert.equal(source(container), address(FOTO.id));
  for (let attempt = 0; attempt < 3; attempt += 1)
    await act(async () =>
      container.querySelector("img").dispatchEvent(new window.Event("error")),
    );
  assert.equal(drawn(container), "keyboard-teal-wired-numpad");
});

// REF-067: enquadramento.
const AJUSTE = { scale: 115, rotation: -8, x: -120, y: 40 };
const framed = (framing = INICIAL) =>
  open({ preferences: { picture: { ...FOTO, framing, active: true } } });
const scale = () => editor().querySelector("[id$=-scale]");
const rotation = () => editor().querySelector("[id$=-rotation]");
const slider = (label = "Escala") =>
  editor().querySelector(`[type=range][aria-label="${label}"]`);
const stage = () => editor().querySelector(".device-editor-stage");
const transform = (scope = editor()) =>
  scope.querySelector("img").style.transform;
const fire = (element, event) =>
  act(async () => {
    element.dispatchEvent(event);
  });
const press = async (key, init = {}, element = stage()) => {
  const event = new window.KeyboardEvent("keydown", {
    key,
    bubbles: true,
    cancelable: true,
    ...init,
  });
  await fire(element, event);
  return event;
};
const leave = async (input) => {
  await act(async () => input.focus());
  await act(async () => input.blur());
};

test("o enquadramento salvo vale na prévia, na Home e nas Configurações", async () => {
  const expected = "translate(-12%, 4%) rotate(-8deg) scale(1.15)";
  await framed(AJUSTE);
  assert.equal(transform(), expected);
  assert.equal(transform(container), expected);
  assert.deepEqual([scale().value, rotation().value], ["115%", "−8°"]);
  await submit();
  assert.deepEqual(saved[0].picture.framing, AJUSTE);
  const picture = { ...FOTO, framing: AJUSTE, active: true };
  await act(async () =>
    root.render(createElement(DeviceCard, { device: vata, picture })),
  );
  // O recorte do teclado tem o dobro da largura: a vertical é da altura.
  assert.equal(transform(container), expected.replace("4%", "8%"));
  assert.ok(container.querySelector('.device-picture[data-size="wide"]'));
});

test("campo, controle e prévia mudam juntos; texto incompleto mantém o último valor", async () => {
  await framed();
  await type("1", scale());
  assert.equal(alert(), undefined);
  assert.match(transform(), /scale\(1\)$/);
  await type("140%", scale());
  assert.equal(slider().value, "140");
  assert.match(transform(), /scale\(1\.4\)$/);
  await type("60", slider());
  assert.equal(scale().value, "60%");
  await type("-", rotation());
  assert.match(transform(), /rotate\(0deg\)/);
  await type("−100", rotation());
  await leave(rotation());
  assert.equal(rotation().value, "−100°");
  await click(button("Girar 90° para a direita"));
  assert.equal(rotation().value, "−10°");
  await submit();
  assert.deepEqual(saved[0].picture.framing, {
    ...INICIAL,
    scale: 60,
    rotation: -10,
  });
});

test("a rotação muda pelo controle deslizante e gira 90° para os dois lados", async () => {
  await framed();
  await type("30", slider("Rotação"));
  assert.equal(rotation().value, "30°");
  assert.equal(slider("Rotação").getAttribute("aria-valuetext"), "30°");
  await click(button("Girar 90° para a esquerda"));
  await click(button("Girar 90° para a esquerda"));
  assert.equal(rotation().value, "−150°");
  await click(button("Girar 90° para a esquerda"));
  assert.equal(rotation().value, "120°");
  assert.match(transform(), /rotate\(120deg\)/);
});

// Ao encolher, ou ao girar uma foto estreita, o limite aproxima a posição.
for (const [label, from, away, back, width] of [
  ["Escala", { scale: 192, rotation: 0, x: 700, y: 0 }, "63", "192", 1000],
  ["Rotação", { scale: 200, rotation: 0, x: 0, y: 900 }, "90", "0", 300],
])
  test(`${label}: voltar no mesmo gesto, ou Esc, devolve também a posição`, async () => {
    await framed(from);
    const image = editor().querySelector("img");
    Object.defineProperty(image, "naturalWidth", { value: width });
    Object.defineProperty(image, "naturalHeight", { value: 1000 });
    const initial = transform();
    const control = slider(label);
    const pointer = (kind) =>
      fire(
        control,
        new window.PointerEvent(kind, { bubbles: true, pointerId: 1 }),
      );
    const place = (text) => /translate\([^)]*\)/.exec(text)[0];
    await pointer("pointerdown");
    await type(away, control);
    assert.notEqual(place(transform()), place(initial));
    await type(back, control);
    assert.equal(transform(), initial);
    await type(away, control);
    assert.ok((await press("Escape", {}, control)).defaultPrevented);
    assert.equal(transform(), initial);
    await pointer("pointerup");
    // Solto, o próximo ajuste parte do que está na tela.
    await pointer("pointerdown");
    await type(away, control);
    await pointer("pointerup");
    const kept = place(transform());
    await type(back, control);
    assert.equal(place(transform()), kept);
  });

for (const [first, second, from, away] of [
  ["Escala", "Rotação", { scale: 200, rotation: 0, x: 0, y: 900 }, "90"],
  ["Rotação", "Escala", { scale: 192, rotation: 0, x: 700, y: 0 }, "63"],
])
  test(`de ${first} direto para ${second}: Esc desfaz o gesto sem fechar a janela`, async () => {
    await framed(from);
    const image = editor().querySelector("img");
    Object.defineProperty(image, "naturalWidth", {
      value: second === "Rotação" ? 300 : 1000,
    });
    Object.defineProperty(image, "naturalHeight", { value: 1000 });
    const initial = transform();
    const control = slider(second);
    const pointer = (kind) =>
      fire(
        control,
        new window.PointerEvent(kind, { bubbles: true, pointerId: 1 }),
      );
    await act(async () => slider(first).focus());
    // Ordem do WebKitGTK: o primeiro só perde o foco depois do `pointerdown`.
    await pointer("pointerdown");
    await act(async () => control.focus());
    await type(away, control);
    assert.notEqual(transform(), initial);
    assert.ok((await press("Escape", {}, control)).defaultPrevented);
    assert.equal(transform(), initial);
    assert.ok(editor());
    // O resto do gesto descartado não muda nada.
    await type(away, control);
    assert.equal(transform(), initial);
    await pointer("pointerup");
  });

/** Um evento sintético não traz a hora do evento real: `at` a define. */
let clock = 1e6;
const wheel = async (deltaY, element = stage(), at = (clock += 1000)) => {
  const event = new window.WheelEvent("wheel", {
    deltaY,
    bubbles: true,
    cancelable: true,
  });
  Object.defineProperty(event, "timeStamp", { value: at });
  await fire(element, event);
  return event;
};

test("a roda sobre a foto muda a escala, sem rolar a janela nem perder a posição", async () => {
  await framed({ scale: 110, rotation: 0, x: 540, y: 0 });
  const image = editor().querySelector("img");
  for (const side of ["naturalWidth", "naturalHeight"])
    Object.defineProperty(image, side, { value: 1000 });
  const initial = transform();
  await type("300", scale());
  assert.ok((await wheel(100)).defaultPrevented);
  assert.equal(scale().value, "105%");
  assert.equal(slider().value, "105");
  await wheel(100);
  await wheel(100);
  assert.match(transform(), /^translate\(47\.5%/);
  for (let step = 0; step < 3; step += 1) await wheel(-100);
  assert.equal(transform(), initial);
  // Outra mudança encerra a sequência: a posição nova é a que vale.
  await wheel(100);
  await press("ArrowLeft");
  const moved = /translate\([^)]*\)/.exec(transform())[0];
  await wheel(-100);
  assert.ok(transform().startsWith(moved));
  // Vários eventos antes de a tela atualizar não se perdem.
  await act(async () => {
    for (let step = 0; step < 4; step += 1)
      stage().dispatchEvent(
        new window.WheelEvent("wheel", { deltaY: -100, cancelable: true }),
      );
  });
  assert.equal(scale().value, "130%");
  await act(async () => {
    for (const deltaY of [100, -100])
      stage().dispatchEvent(
        new window.WheelEvent("wheel", { deltaY, cancelable: true }),
      );
  });
  assert.equal(scale().value, "130%");
  for (let step = 0; step < 20; step += 1) await wheel(-100);
  assert.equal(scale().value, "200%");
  assert.ok((await wheel(-100)).defaultPrevented);
  assert.equal((await wheel(0)).defaultPrevented, false);
  assert.equal((await wheel(100, scale())).defaultPrevented, false);
  assert.equal(scale().value, "200%");
  await click(option("Alloy Core"));
  assert.equal((await wheel(100)).defaultPrevented, false);
});

test("rolar a janela não muda a foto que passa sob o ponteiro", async () => {
  await framed();
  const from = scale().value;
  await wheel(100, scale(), 5000);
  for (const at of [5200, 5400, 5600])
    assert.equal((await wheel(100, stage(), at)).defaultPrevented, false);
  assert.equal(scale().value, from);
  assert.ok((await wheel(100, stage(), 5900)).defaultPrevented);
  assert.notEqual(scale().value, from);
});

test("Redefinir só fica ativo quando há o que desfazer e leva o foco à foto", async () => {
  await framed();
  assert.equal(button("Redefinir").disabled, true);
  await press("ArrowLeft");
  assert.equal(button("Redefinir").disabled, false);
  await click(button("Redefinir"));
  assert.equal(button("Redefinir").disabled, true);
  assert.equal(document.activeElement, stage());
  await type("300", scale());
  assert.equal(button("Redefinir").disabled, false);
});

test("valor fora da faixa: erro ao sair do campo; Confirmar foca o primeiro e não grava", async () => {
  await framed(AJUSTE);
  await type("270", rotation());
  await leave(rotation());
  assert.equal(alert(), "Use de −180° a 180°.");
  assert.equal(rotation().getAttribute("aria-invalid"), "true");
  await type("", scale());
  await submit();
  assert.deepEqual(saved, []);
  assert.equal(document.activeElement, scale());
  assert.equal(alert(), "Use de 50 a 200%.");
  assert.deepEqual(shown, ["Use de 50 a 200%."]);
  assert.match(transform(), /rotate\(-8deg\) scale\(1\.15\)/);
  // Trocar a aparência não esconde um campo inválido: volta o último valor.
  await click(option("Alloy Core"));
  await click(option("Imagem personalizada"));
  assert.deepEqual([scale().value, rotation().value], ["115%", "−8°"]);
  assert.equal(alert(), undefined);
});

test("as setas movem 1%, com Shift 10%, e a posição é anunciada", async () => {
  await framed();
  assert.ok((await press("ArrowRight")).defaultPrevented);
  await press("ArrowUp", { shiftKey: true });
  assert.match(transform(), /^translate\(1%, -10%\)/);
  assert.equal(
    stage().querySelector("output").textContent,
    "Horizontal 1%, vertical −10%",
  );
  for (let step = 0; step < 9; step += 1)
    await press("ArrowRight", { shiftKey: true });
  assert.match(transform(), /^translate\(50%, -10%\)/);
  assert.equal(
    (await press("ArrowLeft", { altKey: true })).defaultPrevented,
    false,
  );
  assert.equal((await press("a")).defaultPrevented, false);
});

test("arrastar move a imagem; Esc volta ao começo do gesto sem fechar a janela", async () => {
  await framed(AJUSTE);
  const area = stage();
  area.setPointerCapture = () => undefined;
  Object.defineProperty(
    area.querySelector(".device-editor-crop"),
    "offsetWidth",
    { value: 200 },
  );
  const pointer = (type, x, y, init = {}) =>
    fire(
      area,
      new window.PointerEvent(type, {
        bubbles: true,
        cancelable: true,
        pointerId: 1,
        button: 0,
        clientX: x,
        clientY: y,
        ...init,
      }),
    );
  await pointer("pointermove", 90, 90);
  await pointer("pointerdown", 10, 10, { button: 2 });
  await pointer("pointermove", 90, 90);
  assert.match(transform(), /^translate\(-12%, 4%\)/);
  await pointer("pointerdown", 10, 10);
  assert.equal(document.activeElement, area);
  await pointer("pointermove", 30, 0);
  assert.match(transform(), /^translate\(-2%, -1%\)/);
  await pointer("pointermove", 90, 90, { pointerId: 2 });
  assert.ok((await press("Escape")).defaultPrevented);
  await pointer("pointermove", 60, 60);
  await pointer("pointerup", 60, 60);
  assert.match(transform(), /^translate\(-12%, 4%\)/);
  assert.ok(editor());
  assert.equal((await press("Escape")).defaultPrevented, false);
});

test("Redefinir só mexe no enquadramento; imagem nova começa no inicial", async () => {
  await framed(AJUSTE);
  await type("Meu mouse");
  await type("300", scale());
  await click(button("Redefinir"));
  assert.equal(transform(), "translate(0%, 0%) rotate(0deg) scale(1)");
  assert.equal(scale().value, "100%");
  assert.equal(caption(), "Meu mouse");
  assert.ok(source(editor()).startsWith(address(FOTO.id)));
  await click(button("Girar 90° para a direita"));
  await send({ kind: "refused", reason: "format" });
  assert.equal(rotation().value, "90°");
  await send({ kind: "imported", id: "outra", name: "outra.webp" });
  assert.equal(rotation().value, "0°");
});
