// REF-045: o WebKitGTK guarda como definitivo o quadro de uma foto pintada
// enquanto ela ainda chegava, e a foto fica em branco. O componente só a
// pinta depois do `load`, confere decodificação e pixels, troca o endereço a
// cada nova tentativa, registra o desfecho e, se nada funcionar, mostra um
// substituto em vez de área vazia.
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
  vata,
  window,
} from "./support.mjs";

const VATA = "redragon_vata_pro_abnt2";
const DEX = "logitech_superlight2_dex";
const A50 = "astro_a50_gen4_pc_xbox";

let server;
let DeviceImage;
let DeviceCard;
let DeviceSettingsTop;
let deviceVisuals;
let deviceImage;
let container;
let root;
let reports;
let decode;
let complete;
let visible;
let unsized;
let source;

before(async () => {
  document.documentElement.lang = "pt-BR";
  // O happy-dom não busca imagens: a carga e a decodificação são dos testes.
  const prototype = window.HTMLImageElement.prototype;
  prototype.decode = function () {
    return decode(this.getAttribute("src"));
  };
  // Canvas de 10 × 10 com a fração `visible(endereço)` de pixels opacos.
  window.HTMLCanvasElement.prototype.getContext = () => {
    let address;
    let share;
    return {
      // Sem tamanho, o WebKit pinta o SVG do tamanho do cartão (REF-045).
      drawImage: (image, x, y, width, height) => {
        address = image.getAttribute("src");
        share = width === undefined || height === undefined ? unsized : 1;
      },
      getImageData: () => {
        const data = new Uint8ClampedArray(400);
        // Resíduo quase transparente, como no quadro incompleto medido.
        for (let pixel = 0; pixel < 100; pixel += 1)
          data[pixel * 4 + 3] =
            pixel < visible(address) * share * 100 ? 255 : 4;
        return { data };
      },
    };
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
  ({ deviceVisuals, deviceImage } = await server.ssrLoadModule(
    "/src/lib/device-visuals.ts",
  ));
  ({ DeviceCard } = await server.ssrLoadModule(
    "/src/features/home/device-card.tsx",
  ));
  ({ DeviceSettingsTop } = await server.ssrLoadModule(
    "/src/features/settings/device-name.tsx",
  ));
  reports = [];
  complete = false;
  visible = () => 0.5;
  unsized = 1;
  decode = async () => {};
  source = deviceImage(VATA);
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
    root.render(createElement(DeviceImage, { model: VATA, ...props })),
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

test("a foto só é pintada depois de carregada, em cada tentativa", async () => {
  await render();
  assert.equal(img().style.visibility, "hidden");
  await fire("error");
  assert.equal(src(), `${source}?v=1`);
  assert.equal(img().style.visibility, "hidden");
  await fire("load");
  assert.equal(img().style.visibility, "");
});

test("um desenho num cartão pequeno não passa por quadro em branco", async () => {
  visible = () => 0.29;
  unsized = 0;
  await render({ model: A50 });
  await fire("load");
  assert.ok(img());
  assert.equal(container.textContent, "");
  assert.deepEqual(reports, []);
});

test("quadro em branco com `decode()` aceito é detectado e recuperado", async () => {
  visible = (address) => (address === source ? 0 : 0.5);
  await render();
  await fire("load");
  assert.equal(src(), `${source}?v=1`);
  await fire("load");
  assert.equal(src(), `${source}?v=1`);
  assert.deepEqual(reports, [
    [VATA, "frame_incomplete"],
    [VATA, "recovered"],
  ]);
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
      createElement(DeviceImage, { key: 1, model: A50 }),
      createElement(DeviceImage, { key: 2, model: VATA }),
    ]),
  );
  const [headset, keyboard] = container.querySelectorAll("img");
  await fire("load", headset);
  await fire("error", keyboard);
  const addresses = [...container.querySelectorAll("img")].map((element) =>
    element.getAttribute("src"),
  );
  assert.deepEqual(addresses, [deviceImage(A50), `${source}?v=1`]);
  assert.deepEqual(reports, [[VATA, "load_failed"]]);
});

/** Telas que mostram a imagem de um periférico. */
const screens = {
  Home: (model) =>
    createElement(DeviceCard, {
      device: { ...vata, model, id: model, headset: null },
      onOpen: () => {},
    }),
  Configurações: (model) =>
    createElement(DeviceSettingsTop, {
      heading: { current: null },
      model,
      editable: false,
      original: "Periférico",
      busy: false,
      error: null,
      onSave: async () => true,
    }),
};

test("todo modelo com foto recupera a carga e tem substituto, nas duas telas", async () => {
  const photographed = Object.entries(deviceVisuals).filter(
    ([, { original }]) => original !== null,
  );
  assert.deepEqual(photographed.map(([model]) => model).sort(), [
    A50,
    DEX,
    VATA,
  ]);
  for (const [model] of photographed)
    for (const [screen, element] of Object.entries(screens)) {
      const label = `${model} · ${screen}`;
      visible = (address) => (address === bad ? 0 : 0.5);
      await act(async () => root.render(element(model)));
      const bad = src();
      assert.ok(bad.startsWith(deviceImage(model)), label);
      await fire("load");
      assert.notEqual(src(), bad, label);
      await fire("load");
      assert.equal(img().style.visibility, "", label);
      for (let count = 0; count < 2; count += 1) await fire("error");
      assert.equal(img(), null, label);
      assert.match(container.textContent, /Imagem indisponível/, label);
      assert.ok(container.querySelector(".device-image-missing svg"), label);
      await act(async () => root.render(null));
    }
  for (const model of [A50, DEX, VATA])
    for (const outcome of ["frame_incomplete", "recovered", "unavailable"])
      assert.equal(
        reports.filter(([m, o]) => m === model && o === outcome).length,
        1,
        `${model} · ${outcome}`,
      );
});

test("periférico desconhecido ou sem foto mostra o substituto, sem carga nem registro", async () => {
  await act(async () => root.render(screens.Home("unknown")));
  assert.equal(img(), null);
  assert.match(container.textContent, /Dispositivo USB.*Imagem indisponível/);
  // Um modelo do catálogo que ainda não tem foto, nas duas telas.
  deviceVisuals[A50] = { ...deviceVisuals[A50], original: null };
  for (const [screen, element] of Object.entries(screens)) {
    await act(async () => root.render(element(A50)));
    assert.equal(img(), null, screen);
    assert.match(container.textContent, /Imagem indisponível/, screen);
  }
  assert.deepEqual(reports, []);
});
