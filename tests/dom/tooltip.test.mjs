// REF-002: uma camada única mostra as dicas do Alloy no lugar do tooltip
// nativo. Aparece após 500 ms de hover e na hora com foco de teclado; some ao
// sair, perder o foco, clicar ou com Esc, sem navegar nem mover o foco.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { after, before, beforeEach, afterEach, test } from "node:test";
import {
  act,
  createAppServer,
  createElement,
  createRoot,
  document,
  window,
} from "./support.mjs";

const SRC = fileURLToPath(new URL("../../src", import.meta.url));

let server;
let module;
let Help;
let useEscapeBack;
let container;
let root;
let returned;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  module = await server.ssrLoadModule("/src/components/tooltip.tsx");
  ({ Help } = await server.ssrLoadModule("/src/features/astro/controls.tsx"));
  ({ useEscapeBack } = await server.ssrLoadModule(
    "/src/features/navigation/escape.ts",
  ));
});

after(async () => {
  await server?.close();
  window.close();
});

function Screen({ extra = null, removed = false }) {
  useEscapeBack(() => (returned += 1));
  return createElement(
    "div",
    null,
    !removed &&
      createElement(
        "button",
        { id: "a", "data-tooltip": "Equalizador", "aria-label": "Equalizador" },
        createElement("svg"),
      ),
    createElement("button", { id: "off", disabled: true, "data-tooltip": "B" }),
    createElement("button", { id: "plain" }, "Sem dica"),
    createElement(Help, {
      label: "Noise Gate",
      text: "Reduz a captação de ruídos entre as falas.",
    }),
    extra,
    createElement(module.TooltipLayer),
  );
}

const render = (props) =>
  act(async () => root.render(createElement(Screen, props)));

beforeEach(async () => {
  returned = 0;
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await render();
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
});

const tips = () =>
  [...document.querySelectorAll(".alloy-tooltip")].map(
    (tip) => tip.textContent,
  );
const get = (selector) => document.querySelector(selector);
const wait = (ms) =>
  act(async () => void (await new Promise((done) => setTimeout(done, ms))));
const fire = (element, type, init = {}, Type = window.PointerEvent) =>
  act(async () => {
    element.dispatchEvent(
      new Type(type, { bubbles: true, cancelable: true, ...init }),
    );
  });
const over = (element, pointerType = "mouse") =>
  fire(element, "pointerover", { pointerType });
/** Foco como o do Tab: happy-dom não calcula `:focus-visible`. */
async function keyboardFocus(element) {
  const matches = element.matches.bind(element);
  element.matches = (selector) =>
    selector === ":focus-visible" || matches(selector);
  document.documentElement.setAttribute("data-focus-ring", "");
  await act(async () => element.focus());
  document.documentElement.removeAttribute("data-focus-ring");
  delete element.matches;
}
async function escape() {
  const event = new window.KeyboardEvent("keydown", {
    key: "Escape",
    bubbles: true,
    cancelable: true,
  });
  await act(async () => {
    (document.activeElement ?? document.body).dispatchEvent(event);
  });
}

test("hover: aparece só depois de 500 ms e some ao sair", async () => {
  await over(get("#a svg"));
  await wait(400);
  assert.deepEqual(tips(), [], "antes de 500 ms");
  await wait(150);
  assert.deepEqual(tips(), ["Equalizador"]);
  await over(get("#plain"));
  assert.deepEqual(tips(), [], "sai na hora");
});

test("hover curto, toque e saída da janela não deixam dica pendente", async () => {
  await over(get("#a"));
  await wait(200);
  await over(get("#plain"));
  await wait(600);
  assert.deepEqual(tips(), []);
  await over(get("#a"), "touch");
  await wait(600);
  assert.deepEqual(tips(), []);
  await over(get("#a"));
  await fire(document.documentElement, "pointerleave", { bubbles: false });
  await wait(600);
  assert.deepEqual(tips(), []);
});

test("botão desabilitado também mostra a dica", async () => {
  await over(get("#off"));
  await wait(550);
  assert.deepEqual(tips(), ["B"]);
});

test("foco de teclado mostra na hora; perder o foco esconde", async () => {
  await keyboardFocus(get("#a"));
  assert.deepEqual(tips(), ["Equalizador"]);
  await act(async () => get("#a").blur());
  assert.deepEqual(tips(), []);
});

test("o foco devolvido depois do mouse não abre a dica (REF-078)", async () => {
  const target = get("#a");
  const matches = target.matches.bind(target);
  // O WebKit pode responder `:focus-visible` também aqui.
  target.matches = (selector) =>
    selector === ":focus-visible" || matches(selector);
  await act(async () => target.focus());
  delete target.matches;
  assert.deepEqual(tips(), []);
  await act(async () => target.blur());
});

test("o ponteiro sobre o alvo com foco não pisca nem reinicia a dica", async () => {
  await keyboardFocus(get("#a"));
  await over(get("#a svg"));
  assert.deepEqual(tips(), ["Equalizador"]);
  await over(get("#plain"));
  assert.deepEqual(tips(), [], "sair com o ponteiro esconde");
});

test("clicar esconde e não reabre com o ponteiro parado", async () => {
  await over(get("#a"));
  await wait(550);
  await fire(get("#a"), "pointerdown");
  assert.deepEqual(tips(), []);
  await fire(get("#a"), "click", {}, window.MouseEvent);
  await over(get("#a svg"));
  await wait(600);
  assert.deepEqual(tips(), []);
});

test("Esc fecha a dica sem voltar de tela nem mover o foco; o seguinte volta", async () => {
  await keyboardFocus(get("#a"));
  await escape();
  assert.deepEqual(tips(), []);
  assert.equal(returned, 0);
  assert.equal(document.activeElement, get("#a"));
  await escape();
  assert.equal(returned, 1);
});

test("ajuda: o clique alterna a dica e a descrição fica sempre no DOM", async () => {
  const button = get(".astro-help button");
  const text = "Reduz a captação de ruídos entre as falas.";
  assert.equal(
    document.getElementById(button.getAttribute("aria-describedby"))
      .textContent,
    text,
  );
  const click = async () => {
    await fire(button, "pointerdown");
    await fire(button, "click", {}, window.MouseEvent);
  };
  await click();
  assert.deepEqual(tips(), [text]);
  await click();
  assert.deepEqual(tips(), []);
});

test("a dica é só visual e fica dentro do diálogo modal do alvo", async () => {
  await render({
    extra: createElement(
      "dialog",
      { open: true },
      createElement("button", { id: "in", "data-tooltip": "Fechar" }),
    ),
  });
  await keyboardFocus(get("#in"));
  const tip = get(".alloy-tooltip");
  assert.equal(tip.parentElement.tagName, "DIALOG");
  assert.equal(tip.getAttribute("aria-hidden"), "true");
  assert.equal(get("#in").hasAttribute("aria-describedby"), false);
});

test("o controle que sai da tela leva a dica junto", async () => {
  await keyboardFocus(get("#a"));
  assert.deepEqual(tips(), ["Equalizador"]);
  await render({ removed: true });
  await wait(0);
  assert.deepEqual(tips(), []);
});

test("texto já visível por inteiro não ganha dica; cortado ganha", async () => {
  await render({
    extra: createElement(
      "button",
      { id: "name", "data-tooltip": "Meu preset" },
      createElement("span", null, "Meu preset"),
    ),
  });
  const label = get("#name span");
  let width = 80;
  label.getClientRects = () => [{}];
  Object.defineProperty(label, "clientWidth", { get: () => 80 });
  Object.defineProperty(label, "scrollWidth", { get: () => width });
  await keyboardFocus(get("#name"));
  assert.deepEqual(tips(), []);
  await act(async () => get("#name").blur());
  width = 140;
  await keyboardFocus(get("#name"));
  assert.deepEqual(tips(), ["Meu preset"]);
  const resize = () =>
    act(async () => window.dispatchEvent(new window.Event("resize")));
  await resize();
  assert.deepEqual(tips(), ["Meu preset"], "continua cortado");
  width = 80;
  await resize();
  assert.deepEqual(tips(), [], "passou a caber com a dica aberta");
  assert.equal(document.activeElement, get("#name"));
});

test("posição: 8 px do alvo, lado oposto sem espaço e 8 px das bordas", () => {
  const { tooltipPosition } = module;
  const view = { width: 800, height: 600 };
  const box = (left, top, width, height) => ({
    left,
    top,
    right: left + width,
    bottom: top + height,
  });
  const tip = { width: 280, height: 54 };
  assert.deepEqual(
    tooltipPosition(
      box(10, 176, 44, 44),
      { width: 96, height: 36 },
      view,
      "right",
    ),
    { left: 62, top: 180 },
    "à direita na barra lateral",
  );
  assert.deepEqual(
    tooltipPosition(box(300, 100, 36, 36), tip, view, "bottom"),
    { left: 178, top: 144 },
    "abaixo e centrada",
  );
  assert.deepEqual(
    tooltipPosition(box(740, 540, 40, 36), tip, view, "bottom"),
    { left: 512, top: 478 },
    "acima e deslizada na borda direita",
  );
  assert.equal(
    tooltipPosition(box(700, 20, 40, 40), tip, view, "right").left,
    412,
    "à esquerda quando não cabe à direita",
  );
  assert.equal(
    tooltipPosition(
      box(4, 590, 20, 20),
      tip,
      { width: 300, height: 60 },
      "right",
    ).left,
    12,
    "janela mínima: nunca além da margem",
  );
});

test("nenhum elemento da interface usa o tooltip nativo", () => {
  const files = readdirSync(SRC, { recursive: true }).filter((file) =>
    file.endsWith(".tsx"),
  );
  for (const file of files) {
    const source = readFileSync(path.join(SRC, file), "utf8");
    // `title` em minúscula num elemento do DOM ou no Button; em componentes
    // como DeviceHeader ele é o título visível.
    for (const [tag] of source.matchAll(/<(?:[a-z][\w]*|Button)\b[^<]*?>/g))
      assert.doesNotMatch(tag, /\stitle=/, `${file}: ${tag}`);
  }
});
