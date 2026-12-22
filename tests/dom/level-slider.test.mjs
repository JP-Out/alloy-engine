// REF-039 e REF-040: slider de níveis em escala percentual.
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
  vata,
  vataState,
  window,
} from "./support.mjs";

let server, VataLighting, SteppedSlider, LocaleContext;
before(async () => {
  server = await createAppServer();
  ({ VataLighting } = await server.ssrLoadModule(
    "/src/features/vata/page.tsx",
  ));
  ({ SteppedSlider } = await server.ssrLoadModule(
    "/src/features/vata/controls.tsx",
  ));
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
});
after(async () => {
  await server?.close();
  window.close();
});

async function mounted(element, check, locale = "pt-BR") {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  try {
    await act(async () =>
      root.render(
        createElement(LocaleContext.Provider, { value: locale }, element),
      ),
    );
    await settle();
    await check(host);
  } finally {
    await act(async () => root.unmount());
    host.remove();
  }
}

/** Monta o slider isolado; `check` recebe os comandos do gesto. */
async function slider(props, check, locale) {
  const sent = [];
  await mounted(
    createElement(SteppedSlider, {
      label: "Brilho",
      disabled: false,
      onCommit: (value) => sent.push(value),
      ...props,
    }),
    (host) => check(controls(host), sent),
    locale,
  );
}

function controls(host) {
  const input = host.querySelector("input[type=range]");
  const fire = (event) => act(async () => void input.dispatchEvent(event));
  const pointer = (type) =>
    fire(
      new window.PointerEvent(type, {
        pointerId: 1,
        bubbles: true,
        cancelable: true,
      }),
    );
  return {
    input,
    text: () => host.querySelector("output").textContent,
    spoken: () => input.getAttribute("aria-valuetext"),
    marks: () =>
      [...host.querySelectorAll(".astro-rail > i")].map((mark) =>
        mark.getAttribute("style").replace(/^.*?: ?|;$/g, ""),
      ),
    down: () => pointer("pointerdown"),
    up: () => pointer("pointerup"),
    cancel: () => pointer("pointercancel"),
    blur: () => fire(new window.FocusEvent("focusout", { bubbles: true })),
    move: (value) => {
      const set = Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value",
      ).set;
      set.call(input, String(value));
      return fire(new window.Event("input", { bubbles: true }));
    },
    key: async (key) => {
      for (const type of ["keydown", "keyup"])
        await fire(
          new window.KeyboardEvent(type, {
            key,
            bubbles: true,
            cancelable: true,
          }),
        );
    },
  };
}

test("mostra a porcentagem e as marcas; o nível fica no leitor de tela", async () => {
  await slider({ value: 3, levels: [1, 2, 3, 4, 5] }, (control) => {
    assert.equal(control.text(), "50%");
    assert.equal(control.spoken(), "50%, nível 3 de 1 a 5");
    assert.deepEqual(control.marks(), ["0%", "25%", "50%", "75%", "100%"]);
  });
  await slider(
    { value: 2, levels: [0, 1, 2, 3, 4, 5] },
    (control) => assert.equal(control.spoken(), "40%, level 2 from 0 to 5"),
    "en",
  );
  await slider({ value: 4, levels: [1, 4, 5] }, (control) => {
    assert.equal(control.text(), "75%");
    assert.deepEqual(control.marks(), ["0%", "75%", "100%"]);
  });
});

test("o arraste encaixa em níveis legais e envia um só ao soltar", async () => {
  await slider({ value: 5, levels: [1, 4, 5] }, async (control, sent) => {
    await control.down();
    await control.move(3.1);
    assert.equal(control.text(), "75%");
    await control.move(2.2);
    assert.equal(control.text(), "0%");
    assert.deepEqual(sent, [], "nada sai durante o arraste");
    await control.up();
    assert.deepEqual(sent, [1]);
  });
});

test("no empate vale o sentido do arraste; o clique fica com o menor", async () => {
  await slider({ value: 5, levels: [1, 4, 5] }, async (control, sent) => {
    await control.down();
    await control.move(2.5);
    assert.equal(control.text(), "0%");
    await control.move(2);
    await control.move(2.5);
    assert.equal(control.text(), "75%");
    await control.up();
    assert.deepEqual(sent, [4]);
  });
});

test("um ponteiro cancelado não envia nada, nem ao perder o foco", async () => {
  await slider({ value: 5, levels: [1, 4, 5] }, async (control, sent) => {
    await control.down();
    await control.move(1);
    await control.cancel();
    await control.blur();
    assert.equal(control.text(), "100%");
    assert.deepEqual(sent, []);
  });
});

test("teclas e tecnologia assistiva andam por níveis legais", async () => {
  await slider({ value: 1, levels: [1, 4, 5] }, async (control, sent) => {
    await control.key("ArrowRight");
    await control.key("End");
    await control.key("Home");
    // Home no menor nível, o atual: nada a enviar.
    assert.deepEqual(sent, [4, 5]);
    // Incremento sem ponteiro nem tecla, menor que a distância ao próximo.
    await control.move(1.2);
    assert.equal(control.text(), "75%");
    await control.blur();
    assert.deepEqual(sent, [4, 5, 4]);
  });
});

test("um só nível é somente leitura em 100%", async () => {
  await slider({ value: 3, levels: [3] }, (control) => {
    assert.equal(control.input.disabled, true);
    assert.equal(control.text(), "100%");
    assert.equal(control.spoken(), "100%, nível 3");
    assert.equal(control.input.value, control.input.max);
  });
});

test("valor fora da lista: travessão, sem posição e sem escrita", async () => {
  await slider({ value: 3, levels: [4, 5] }, (control) => {
    assert.equal(control.text(), "—");
    assert.equal(control.input.disabled, true);
    assert.equal(
      control.input.closest(".astro-slider-track").dataset.value,
      "false",
    );
  });
});

function lightingState({ brightness, access, effect = 4, lit = "on" }) {
  const state = structuredClone(vataState);
  const { reading } = state.read.snapshot;
  reading.effect.id = effect;
  reading.brightness.value.value = brightness;
  reading.lit = lit;
  state.write.access = access && { ...state.write.access, ...access };
  return state;
}

async function page(state, check) {
  const applied = [];
  mockIPC((command, args) => {
    if (command === "apply_vata") applied.push(args.intent);
    return command === "watch_vata" ? state : null;
  });
  try {
    await mounted(
      createElement(VataLighting, {
        device: vata,
        heading: { current: null },
        demo: false,
      }),
      (host) =>
        check(controls(host), applied, host.querySelector("[role=switch]")),
    );
  } finally {
    clearMocks();
  }
}

test("REF-039 · o brilho vai no mínimo ao nível 1; apagar é do interruptor", async () => {
  await page(
    lightingState({ brightness: 3, access: {} }),
    async (control, applied, toggle) => {
      assert.equal(control.text(), "50%");
      await control.key("Home");
      await settle();
      assert.deepEqual(applied, [{ kind: "brightness", value: 1 }]);
      await act(async () => toggle.click());
      await settle();
      assert.deepEqual(applied.at(-1), { kind: "lighting", on: false });
    },
  );
});

test("REF-039 · zero lido com referência: mostra o nível de religar", async () => {
  await page(
    lightingState({
      brightness: 0,
      lit: "off",
      access: { toggle: { lit: false, restore: 4 }, locked: true },
    }),
    async (control, applied, toggle) => {
      assert.equal(control.text(), "75%");
      assert.equal(control.input.disabled, true);
      assert.equal(toggle.disabled, false);
      await act(async () => toggle.click());
      await settle();
      assert.deepEqual(applied, [{ kind: "lighting", on: true }]);
    },
  );
});

test("REF-039 · zero lido sem referência: o brilho continua editável", async () => {
  const dark = lightingState({
    brightness: 0,
    lit: "off",
    access: { toggle: { lit: false, restore: null }, locked: false },
  });
  await page(dark, async (control, applied) => {
    assert.equal(control.text(), "—");
    assert.equal(control.input.disabled, false);
    // Um clique no início do trilho não muda o campo, mas escolhe o menor.
    await control.down();
    await control.up();
    await settle();
    assert.deepEqual(applied, [{ kind: "brightness", value: 1 }]);
  });
  await page(dark, async (control, applied) => {
    await control.key("End");
    await settle();
    assert.deepEqual(applied, [{ kind: "brightness", value: 5 }]);
  });
});

test("sem acesso (pendente ou só leitura), a escala é a do catálogo", async () => {
  await page(lightingState({ brightness: 3, access: null }), (control) => {
    assert.equal(control.text(), "50%");
    assert.equal(control.input.disabled, true);
  });
});

test("o foco volta ao controle quando a alteração pendente termina", async () => {
  const host = document.createElement("div");
  const other = document.createElement("button");
  document.body.append(host, other);
  const root = createRoot(host);
  const render = (disabled) =>
    act(async () =>
      root.render(
        createElement(SteppedSlider, {
          label: "Brilho",
          value: 3,
          levels: [1, 2, 3, 4, 5],
          disabled,
          onCommit: () => {},
        }),
      ),
    );
  const focused = () => document.activeElement?.tagName;
  try {
    await render(false);
    const input = host.querySelector("input");
    for (const [next, expected] of [
      [null, "INPUT"],
      [other, "BUTTON"],
    ]) {
      await act(async () => input.focus());
      await render(true);
      // O navegador tira o foco de um controle desabilitado.
      await act(async () => {
        input.disabled = false;
        input.blur();
        input.disabled = true;
      });
      assert.equal(focused(), "BODY");
      if (next) await act(async () => next.focus());
      await render(false);
      assert.equal(focused(), expected);
    }
  } finally {
    await act(async () => root.unmount());
    host.remove();
    other.remove();
  }
});
