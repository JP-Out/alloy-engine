// REF-045: a foto do periférico que chega incompleta dispara `load` com o
// tamanho certo e não pinta nada (medido no WebKitGTK 2.52). O componente
// confere a decodificação, troca o endereço a cada nova tentativa, registra o
// desfecho e, se nada funcionar, mostra um substituto em vez de área vazia.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, mock, test } from "node:test";
import {
  act,
  clearMocks,
  createAppServer,
  createElement,
  createRoot,
  document,
  mockIPC,
  window,
} from "./support.mjs";

const VATA = "redragon_vata_pro_abnt2";
const A50 = "astro_a50_gen4_pc_xbox";

let server;
let DeviceImage;
let container;
let root;
let reports;
let decode;
let complete;
let sequence = 0;
let source;

before(async () => {
  document.documentElement.lang = "pt-BR";
  // O happy-dom não busca imagens: a carga e a decodificação são dos testes.
  const prototype = window.HTMLImageElement.prototype;
  prototype.decode = function () {
    return decode(this.getAttribute("src"));
  };
  Object.defineProperty(prototype, "complete", { get: () => complete });
  server = await createAppServer();
});

after(async () => {
  await server?.close();
  window.close();
});

beforeEach(async () => {
  // Módulo novo: endereços e registros são guardados por sessão.
  server.moduleGraph.invalidateAll();
  ({ DeviceImage } = await server.ssrLoadModule(
    "/src/components/device-image.tsx",
  ));
  reports = [];
  complete = false;
  decode = async () => {};
  source = `/teclado-${(sequence += 1)}.webp`;
  mockIPC((command, args) => {
    if (command === "report_device_image")
      reports.push([args.model, args.outcome]);
    return null;
  });
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  clearMocks();
  mock.timers.reset();
});

const render = (props = {}) =>
  act(async () =>
    root.render(createElement(DeviceImage, { model: VATA, source, ...props })),
  );
const img = () => container.querySelector("img");
const src = () => img()?.getAttribute("src");
const fire = (type, element = img()) =>
  act(async () => {
    element.dispatchEvent(new window.Event(type));
  });

test("imagem íntegra: um endereço só, sem registro", async () => {
  await render({ width: 418, height: 166 });
  await fire("load");
  assert.equal(src(), source);
  assert.equal(img().getAttribute("width"), "418");
  assert.equal(img().getAttribute("alt"), "");
  assert.deepEqual(reports, []);
});

test("`load` com dados incompletos é detectado e outro endereço recupera", async () => {
  decode = async (address) => {
    if (address === source) throw new Error("Decoding error.");
  };
  await render();
  await fire("load");
  assert.equal(src(), `${source}?v=1`);
  await fire("load");
  assert.equal(src(), `${source}?v=1`);
  assert.deepEqual(reports, [
    [VATA, "decode_failed"],
    [VATA, "recovered"],
  ]);
  // Outra tela já abre com o endereço que funcionou, sem repetir a falha.
  await act(async () => root.unmount());
  root = createRoot(container);
  await render();
  assert.equal(src(), `${source}?v=1`);
  await fire("load");
  assert.equal(reports.length, 2);
});

test("falha persistente: três cargas e o substituto no lugar da foto", async () => {
  await render();
  const addresses = [];
  while (img()) {
    addresses.push(src());
    assert.ok(addresses.length <= 3, "sem tentativas infinitas");
    await fire("error");
  }
  assert.deepEqual(addresses, [source, `${source}?v=1`, `${source}?v=2`]);
  assert.equal(container.textContent, "Imagem indisponível");
  assert.ok(container.querySelector(".device-image-missing svg"));
  assert.deepEqual(reports, [
    [VATA, "load_failed"],
    [VATA, "unavailable"],
  ]);
});

test("carga sem resposta também é tentada de novo", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  const real = window.setTimeout;
  const clear = window.clearTimeout;
  window.setTimeout = globalThis.setTimeout;
  window.clearTimeout = globalThis.clearTimeout;
  try {
    await render();
    await act(async () => mock.timers.tick(4999));
    assert.equal(src(), source);
    await act(async () => mock.timers.tick(1));
    assert.equal(src(), `${source}?v=1`);
    await fire("load");
    await act(async () => mock.timers.tick(60000));
    assert.equal(src(), `${source}?v=1`);
    assert.deepEqual(reports, [
      [VATA, "timed_out"],
      [VATA, "recovered"],
    ]);
  } finally {
    await act(async () => root.unmount());
    root = createRoot(container);
    window.setTimeout = real;
    window.clearTimeout = clear;
  }
});

test("fechar a tela durante a decodificação não conta como falha", async () => {
  let reject;
  decode = () => new Promise((_, no) => (reject = no));
  await render();
  await fire("load");
  await act(async () => root.unmount());
  await act(async () => reject(new Error("aborted")));
  root = createRoot(container);
  assert.deepEqual(reports, []);
  await render();
  assert.equal(src(), source);
});

test("a falha de um periférico não troca a imagem do outro", async () => {
  await act(async () =>
    root.render([
      createElement(DeviceImage, { key: 1, model: A50, source: "/fone.webp" }),
      createElement(DeviceImage, { key: 2, model: VATA, source }),
    ]),
  );
  const [headset, keyboard] = container.querySelectorAll("img");
  await fire("load", headset);
  await fire("error", keyboard);
  const addresses = [...container.querySelectorAll("img")].map((element) =>
    element.getAttribute("src"),
  );
  assert.deepEqual(addresses, ["/fone.webp", `${source}?v=1`]);
  assert.deepEqual(reports, [[VATA, "load_failed"]]);
});
