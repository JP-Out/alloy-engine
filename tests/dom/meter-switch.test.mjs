// REF-015: a medição do microfone liga e desliga pelo interruptor "Nível de
// entrada", no próprio medidor. Nada liga sozinho; aguardando o microfone,
// desligar continua possível; sem medição disponível, o interruptor fica
// desabilitado. O nível só aparece com uma medida real.
// Roda em processo próprio (veja o script `test`): registra globais de DOM.
import assert from "node:assert/strict";
import { after, afterEach, before, test } from "node:test";
import {
  act,
  createAppServer,
  createElement,
  createRoot,
  document,
  window,
} from "./support.mjs";

let server;
let LevelMeter;
let root;
let container;
let toggles;

before(async () => {
  document.documentElement.lang = "pt-BR";
  server = await createAppServer();
  ({ LevelMeter } = await server.ssrLoadModule(
    "/src/features/astro/controls.tsx",
  ));
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
});

after(async () => {
  await server?.close();
  window.close();
});

async function meter(frame, available) {
  toggles = 0;
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  await act(async () =>
    root.render(
      createElement(LevelMeter, {
        frame,
        available,
        onToggle: () => (toggles += 1),
      }),
    ),
  );
  const control = container.querySelector('[role="switch"]');
  const read = {
    checked: control.getAttribute("aria-checked"),
    disabled: control.disabled,
    status: container.querySelector('[role="status"]').textContent,
    lit: container.querySelectorAll("[data-lit]").length,
    meter: container.querySelector('[role="meter"]') !== null,
  };
  assert.equal(control.getAttribute("aria-label"), "Medir nível de entrada");
  assert.equal(
    container.querySelector("label").textContent,
    "Nível de entrada",
  );
  assert.equal(container.querySelector("label").htmlFor, control.id);
  assert.equal(
    document.getElementById(control.getAttribute("aria-describedby"))
      .textContent,
    read.status,
  );
  assert.equal(container.querySelectorAll("button").length, 1);
  assert.equal(toggles, 0, "nada liga sozinho");
  await act(async () => control.click());
  return { ...read, toggles };
}

test("desligado: medidor apagado, sem legenda, pronto para ligar", async () => {
  assert.deepEqual(await meter({ state: "stopped" }, true), {
    checked: "false",
    disabled: false,
    status: "",
    lit: 0,
    meter: false,
    toggles: 1,
  });
});

test("ligado: mostra o nível e que o microfone está em uso", async () => {
  const frame = { state: "level", dbfs: -21, clipped: false };
  assert.deepEqual(await meter(frame, true), {
    checked: "true",
    disabled: false,
    status: "O medidor está usando o microfone.",
    lit: 13,
    meter: true,
    toggles: 1,
  });
});

test("aguardando o microfone: ligado, sem nível, e dá para desligar", async () => {
  assert.deepEqual(await meter({ state: "waiting" }, false), {
    checked: "true",
    disabled: false,
    status: "Aguardando o microfone…",
    lit: 0,
    meter: false,
    toggles: 1,
  });
});

test("indisponível: interruptor desabilitado e o motivo na legenda", async () => {
  assert.deepEqual(await meter({ state: "stopped" }, false), {
    checked: "false",
    disabled: true,
    status: "Medição indisponível",
    lit: 0,
    meter: false,
    toggles: 0,
  });
});

test("falha ao ligar: avisa e permite tentar de novo", async () => {
  assert.deepEqual(await meter({ state: "unavailable" }, true), {
    checked: "false",
    disabled: false,
    status: "Medição indisponível",
    lit: 0,
    meter: false,
    toggles: 1,
  });
});
