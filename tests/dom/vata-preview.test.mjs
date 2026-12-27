import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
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

let server, VataLighting, KeyboardPreview, KEYBOARD_GEOMETRIES, LocaleContext;
before(async () => {
  server = await createAppServer();
  ({ VataLighting } = await server.ssrLoadModule(
    "/src/features/vata/page.tsx",
  ));
  ({ KeyboardPreview } = await server.ssrLoadModule(
    "/src/features/vata/preview.tsx",
  ));
  ({ KEYBOARD_GEOMETRIES } = await server.ssrLoadModule(
    "/src/lib/contracts.ts",
  ));
  ({ LocaleContext } = await server.ssrLoadModule("/src/lib/i18n.ts"));
});
beforeEach(() => mockIPC(() => null));
after(async () => {
  await server?.close();
  window.close();
});

async function lighting(locale, state, check) {
  mockIPC((cmd) => (cmd === "watch_vata" ? state : null));
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  try {
    await act(async () =>
      root.render(
        createElement(
          LocaleContext.Provider,
          { value: locale },
          createElement(VataLighting, {
            device: vata,
            heading: { current: null },
            demo: false,
          }),
        ),
      ),
    );
    await settle();
    const figure = host.querySelector("figure");
    assert.equal(
      figure.querySelector('button, [role="tooltip"], [title]'),
      null,
    );
    const image = figure.querySelector('[role="img"]');
    assert.equal(
      image.getAttribute("aria-label"),
      locale === "en"
        ? "Calculated keyboard preview"
        : "Prévia calculada do teclado",
    );
    const description = document.getElementById(
      image.getAttribute("aria-describedby"),
    ).textContent;
    assert.match(description, /ABNT2 .+, .+/);
    check(host, figure.querySelector("figcaption").textContent, description);
  } finally {
    await act(async () => root.unmount());
    host.remove();
    clearMocks();
  }
}

for (const locale of ["pt-BR", "en"]) {
  test(`REF-038 · legenda, leitura e confirmação silenciosa em ${locale}`, async () => {
    const state = structuredClone(vataState);
    state.write.last = {
      kind: "confirmed",
      intent: { kind: "brightness", value: 3 },
    };
    await lighting(locale, state, (host, caption) => {
      assert.doesNotMatch(caption, / · /);
      assert.equal(host.querySelector(".vata-note"), null);
    });
    state.write = { enabled: false, access: null, pending: null, last: null };
    state.read.snapshot.reading.effect.id = 20;
    await lighting(locale, state, (host, caption, description) => {
      assert.ok(
        caption.endsWith(locale === "en" ? "No preview" : "Sem prévia"),
      );
      assert.match(description, /, (No preview|Sem prévia)$/);
      assert.equal(
        host.querySelector(".vata-note.astro-caption").textContent,
        locale === "en" ? "Read-only" : "Só leitura",
      );
    });
    await lighting(locale, null, (host, caption) => {
      assert.doesNotMatch(caption, / · /);
      assert.equal(host.querySelector(".vata-note"), null);
    });
  });
}

for (const locale of ["pt-BR", "en"]) {
  test(`REF-055: recusa e falha de confirmação em ${locale}`, async () => {
    const state = structuredClone(vataState);
    const intent = { kind: "brightness", value: 3 };
    const sent = locale === "en" ? "Nothing was sent." : "Nada foi enviado.";
    for (const reason of ["rate_limited", "no_restore", "quarantined"]) {
      state.write.last = { kind: "refused", intent, reason };
      await lighting(locale, state, (host) => {
        assert.equal(
          host.textContent.split(sent).length - 1,
          reason === "rate_limited" ? 1 : 0,
        );
      });
    }
    state.write.last = { kind: "unconfirmed", intent, fault: "readback" };
    await lighting(locale, state, (host) => {
      assert.ok(
        host.textContent.includes(
          locale === "en" ? "Unconfirmed" : "Sem confirmação",
        ),
      );
      assert.ok(!host.textContent.includes(sent));
    });
    state.read = { kind: "refused", reason: "busy" };
    state.write.last = { kind: "refused", intent, reason: "busy" };
    await lighting(locale, state, (host) =>
      assert.equal(host.textContent.split(sent).length - 1, 1),
    );
  });
}

test("REF-025 · só as legendas que não cabem em 1u usam o tamanho menor", async () => {
  for (const geometry of KEYBOARD_GEOMETRIES) {
    const host = document.createElement("div");
    const root = createRoot(host);
    await act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry,
          emission: { kind: "off" },
          layoutName: geometry.id,
        }),
      ),
    );
    const sizes = (legend) =>
      [...host.querySelectorAll("text")]
        .filter((text) => text.textContent === legend)
        .map((text) => Number(text.getAttribute("font-size")));
    const controls = geometry.format === "percent65" ? [11] : [11, 11];
    assert.deepEqual(sizes("Ctrl"), controls, geometry.id);
    assert.ok(
      [...sizes("Home"), ...sizes("Pause")].every((size) => size === 10),
      geometry.id,
    );
    const altGr = geometry.format === "percent75" ? 10 : 11;
    assert.ok(
      sizes("AltGr").every((size) => size === altGr),
      geometry.id,
    );
    await act(async () => root.unmount());
  }
});

/** Corrida das Sombras lida com o acesso que o núcleo publica hoje. */
function shadowRace(change = {}) {
  const state = structuredClone(vataState);
  const { reading } = state.read.snapshot;
  reading.effect.id = 12;
  reading.direction = {
    value: { raw: 0xff, choice: "first" },
    read: "confirmed",
  };
  Object.assign(state.write.access, {
    effects: [4, 6, 12, 20],
    brightness: [1, 2, 3, 4, 5],
    speed: [0, 1, 2, 3, 4, 5],
    direction: true,
    toggle: { lit: true, restore: null },
    ...change,
  });
  return state;
}

for (const locale of ["pt-BR", "en"]) {
  test(`REF-037 · controles da Corrida das Sombras em ${locale}`, async () => {
    const sent = [];
    const unverified = locale === "en" ? "Unverified" : "Em validação";
    const show = async (state, check) => {
      mockIPC((cmd, args) => {
        if (cmd === "apply_vata") sent.push(args.intent);
        return cmd === "watch_vata" ? state : null;
      });
      const host = document.createElement("div");
      document.body.append(host);
      const root = createRoot(host);
      try {
        await act(async () =>
          root.render(
            createElement(
              LocaleContext.Provider,
              { value: locale },
              createElement(VataLighting, {
                device: vata,
                heading: { current: null },
                demo: false,
              }),
            ),
          ),
        );
        await settle();
        await check(host, [
          ...host.querySelectorAll('[role="radiogroup"] [role="radio"]'),
        ]);
      } finally {
        await act(async () => root.unmount());
        host.remove();
        clearMocks();
      }
    };
    await show(shadowRace(), async (host, [up, down]) => {
      assert.equal(up.getAttribute("aria-checked"), "true");
      assert.ok(!up.disabled && !down.disabled);
      // Tudo foi ensaiado neste efeito: nada fica bloqueado nem em validação.
      const ranges = [...host.querySelectorAll('input[type="range"]')];
      assert.equal(ranges.length, 2);
      assert.ok(ranges.every((input) => !input.disabled));
      assert.ok(!host.textContent.includes(unverified));
      const toggle = host.querySelector('[role="switch"]');
      assert.ok(!toggle.disabled);
      await act(async () => toggle.click());
      assert.deepEqual(sent.splice(0), [{ kind: "lighting", on: false }]);
      await act(async () => up.click());
      assert.deepEqual(sent, [], "a opção atual não gera escrita");
      await act(async () => down.click());
      assert.deepEqual(sent, [{ kind: "direction", choice: "second" }]);
    });
    // Sem evidência de zero: houve leitura, e o interruptor não diz que faltou.
    const untested = shadowRace({ toggle: null });
    untested.read.snapshot.reading.lit = "unknown";
    await show(untested, (host) =>
      assert.equal(
        host.querySelector(".vata-toggle-unavailable").textContent,
        unverified,
      ),
    );
    // Pendente: mostra o que foi pedido e não aceita outro pedido.
    const pending = shadowRace();
    pending.write.access = null;
    pending.write.pending = { kind: "direction", choice: "second" };
    await show(pending, (host, [up, down]) => {
      assert.equal(down.getAttribute("aria-checked"), "true");
      assert.ok(up.disabled && down.disabled);
    });
    await show(shadowRace({ direction: false }), (host, [up, down]) =>
      assert.ok(up.disabled && down.disabled),
    );
  });
}

test("REF-042 · transição por tipo de mudança, sem piscar durante a leitura", async () => {
  const host = document.createElement("div");
  const root = createRoot(host);
  const red = { kind: "uniform", color: { r: 255, g: 0, b: 0 }, gain: 1 };
  const blue = { ...red, color: { r: 0, g: 0, b: 255 } };
  const show = async (emission, props = {}) => {
    await act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry: KEYBOARD_GEOMETRIES[0],
          emission: structuredClone(emission),
          layoutName: "ABNT2",
          ...props,
        }),
      ),
    );
    const figure = host.querySelector("figure");
    return {
      kind: figure.getAttribute("data-emission"),
      duration: figure.style.getPropertyValue("--vata-transition"),
      lit: host.querySelectorAll('.vata-key[data-lit="true"]').length > 0,
    };
  };
  const lit = (duration) => ({ kind: "uniform", duration, lit: true });
  assert.deepEqual(await show(red), lit("0ms"), "abre sem animar");
  assert.deepEqual(await show(blue), lit("200ms"));
  assert.deepEqual(await show({ kind: "off" }), {
    kind: "off",
    duration: "300ms",
    lit: false,
  });
  assert.deepEqual(await show(red), lit("300ms"));
  // Reler ao focar a janela não apaga a prévia; perder a leitura, sim.
  assert.deepEqual(
    await show({ kind: "unknown" }, { reading: true }),
    lit("300ms"),
  );
  assert.equal((await show({ kind: "unknown" })).lit, false);
  // Preferência "Animações da prévia RGB" desligada.
  assert.deepEqual(await show(red, { animate: false }), lit("0ms"));
  await act(async () => root.unmount());
});

test("REF-042 · o Spectrum percorre as cores, para fora de vista e retoma do ponto", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const spectrum = {
    kind: "spectrum",
    gain: 1,
    stepMs: 24,
    reverse: false,
  };
  const show = (emission, props = {}) =>
    act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry: KEYBOARD_GEOMETRIES[0],
          emission,
          layoutName: "ABNT2",
          rate: "high",
          ...props,
        }),
      ),
    );
  const group = () => host.querySelector(".vata-key").parentElement;
  const color = () => group().style.getPropertyValue("--glow-light");
  const own = () =>
    new Set(
      [...host.querySelectorAll(".vata-key")].map((key) =>
        key.style.getPropertyValue("--glow-light"),
      ),
    );
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  await show(spectrum);
  assert.equal(color(), "#FF0000");
  assert.deepEqual([...own()], [""], "uma cor só, do grupo");
  await wait(300);
  assert.notEqual(color(), "#FF0000");
  assert.equal(group().dataset.moving, "true");

  // Direção `00` no teclado: do vermelho para o magenta, não para o amarelo.
  const mirrored = document.createElement("div");
  const other = createRoot(mirrored);
  await act(async () =>
    other.render(
      createElement(KeyboardPreview, {
        geometry: KEYBOARD_GEOMETRIES[0],
        emission: { ...spectrum, reverse: true },
        layoutName: "ABNT2",
        rate: "high",
      }),
    ),
  );
  await wait(300);
  const back = mirrored
    .querySelector(".vata-key")
    .parentElement.style.getPropertyValue("--glow-light");
  assert.match(back, /^#FF00(?!00)/, "vermelho para magenta");
  await act(async () => other.unmount());

  // Configurações abertas por cima: para.
  await show(spectrum, { active: false });
  const paused = color();
  assert.equal(group().dataset.moving, undefined);
  await wait(200);
  assert.equal(color(), paused);

  // Apagar esmaece a partir da cor atual e ligar retoma dela.
  await show(spectrum);
  await show({ kind: "off" });
  const dark = color();
  await wait(200);
  assert.equal(color(), dark);
  await show(spectrum);
  assert.equal(color(), dark);
  assert.equal(group().dataset.moving, undefined, "espera os 300 ms");
  await wait(600);
  assert.notEqual(color(), dark);

  // Sem animação, ou com velocidade desconhecida: faixas paradas.
  for (const [emission, props] of [
    [spectrum, { animate: false }],
    [{ ...spectrum, stepMs: null }, {}],
  ]) {
    await show(emission, props);
    assert.ok(own().size > 10);
    assert.equal(group().dataset.moving, undefined);
  }
  await act(async () => root.unmount());
  host.remove();
});

test("Surmount · a digitação reforça a cor, que volta sozinha e para", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const show = (props = {}) =>
    act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry: KEYBOARD_GEOMETRIES[0],
          emission: { kind: "palette", position: 1, gain: 1 },
          layoutName: "ABNT2",
          rate: "high",
          ...props,
        }),
      ),
    );
  const group = () => host.querySelector(".vata-key").parentElement;
  const color = () => group().style.getPropertyValue("--glow-light");
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const type = () =>
    document.body.dispatchEvent(
      new window.KeyboardEvent("keydown", { code: "KeyH", bubbles: true }),
    );
  try {
    await show();
    await wait(300);
    assert.equal(color(), "#FFFF28");
    assert.equal(group().dataset.moving, undefined, "em repouso, nada roda");
    for (let press = 0; press < 12; press++) type();
    await wait(200);
    assert.equal(color(), "#FF5000");
    assert.equal(group().dataset.moving, "true");
    await wait(3600);
    assert.equal(color(), "#FFFF28");
    assert.equal(group().dataset.moving, undefined);
    // Sem animação, a digitação não muda a cor.
    await show({ animate: false });
    type();
    await wait(100);
    assert.equal(color(), "#FFFF28");
  } finally {
    await act(async () => root.unmount());
    host.remove();
  }
});

/** Surmount lido na posição `position`, com o acesso que o núcleo publica. */
function surmount(raw) {
  const state = shadowRace();
  const { reading } = state.read.snapshot;
  reading.effect.id = 17;
  reading.direction = null;
  reading.speed = null;
  reading.palette = {
    value: { raw, position: raw < 4 ? raw : null },
    read: "confirmed",
  };
  Object.assign(state.write.access, {
    direction: false,
    speed: [],
    palette: raw < 4,
  });
  return state;
}

test("Surmount · a paleta lida aparece escolhida e um clique grava a outra", async () => {
  const sent = [];
  const show = async (state, check) => {
    mockIPC((cmd, args) => {
      if (cmd === "apply_vata") sent.push(args.intent);
      return cmd === "watch_vata" ? state : null;
    });
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    const props = { device: vata, heading: { current: null }, demo: false };
    try {
      await act(async () => root.render(createElement(VataLighting, props)));
      await settle();
      await check(host, [...host.querySelectorAll(".vata-palette button")]);
    } finally {
      await act(async () => root.unmount());
      host.remove();
      clearMocks();
    }
  };
  await show(surmount(3), async (host, choices) => {
    assert.deepEqual(
      choices.map((choice) => choice.textContent),
      ["Vermelho", "Amarelo", "Verde", "Azul"],
    );
    assert.deepEqual(
      choices.map((choice) => choice.getAttribute("aria-checked")),
      ["false", "false", "false", "true"],
    );
    assert.equal(
      host.querySelector(".vata-preview").dataset.emission,
      "palette",
    );
    await act(async () => choices[3].click());
    assert.deepEqual(sent, [], "a opção atual não gera escrita");
    await act(async () => choices[1].click());
    assert.deepEqual(sent, [{ kind: "palette", position: 1 }]);
  });
  // Byte fora das quatro posições: em bruto, sem escolha e sem desenho.
  await show(surmount(9), (host, choices) => {
    assert.ok(
      choices.every(
        (choice) =>
          choice.disabled && choice.getAttribute("aria-checked") === "false",
      ),
    );
    assert.match(host.textContent, /Valor bruto 9/);
    assert.equal(
      host.querySelector(".vata-preview").dataset.emission,
      "unknown",
    );
  });
});

test("REF-042 · os outros efeitos se movem tecla a tecla e devolvem as teclas ao sair", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const geometry = KEYBOARD_GEOMETRIES[0];
  const motion = (mode, change) => ({
    kind: "motion",
    mode,
    color: { r: 0, g: 0, b: 255 },
    gain: 0.5,
    stepMs: 4,
    reverse: false,
    ...change,
  });
  const show = (emission, props = {}) =>
    act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry,
          emission,
          layoutName: "ABNT2",
          rate: "high",
          ...props,
        }),
      ),
    );
  const read = (name) =>
    [...host.querySelectorAll(".vata-key")].map((key) =>
      key.style.getPropertyValue(name),
    );
  const levels = () => read("--vata-level");
  const moving = () =>
    host.querySelector(".vata-key").parentElement.dataset.moving;
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  // A Nuvem: a cor escolhida em todas, e a claridade de cada uma muda.
  await show(motion(2));
  assert.deepEqual([...new Set(read("--glow-light"))], ["#0000FF"]);
  const first = levels();
  assert.ok(new Set(first).size > 3);
  await wait(300);
  assert.notDeepEqual(levels(), first);
  assert.equal(moving(), "true");

  // Tela coberta: para onde está.
  await show(motion(2), { active: false });
  const paused = levels();
  await wait(100);
  assert.deepEqual(levels(), paused);
  assert.equal(moving(), undefined);

  // Rainbow: cada tecla com o próprio matiz, no brilho do efeito.
  await show(motion(11));
  assert.ok(new Set(read("--glow-light")).size > 20);
  assert.deepEqual([...new Set(levels())], [""]);
  // Sair dele devolve as cores ao React, inclusive para a mesma cor.
  const [stale] = read("--glow-light");
  const rgb = [1, 3, 5].map((at) => parseInt(stale.slice(at, at + 2), 16));
  await show({
    kind: "uniform",
    color: { r: rgb[0], g: rgb[1], b: rgb[2] },
    gain: 1,
  });
  assert.equal(new Set(read("--glow-light")).size, 1);
  assert.deepEqual([...new Set(levels())], [""]);

  // Sem animação ou sem velocidade conhecida: um quadro parado.
  for (const [emission, props] of [
    [motion(3), { animate: false }],
    [motion(3, { stepMs: null }), {}],
  ]) {
    await show(emission, props);
    const still = levels();
    assert.ok(new Set(still).size > 3);
    await wait(100);
    assert.deepEqual(levels(), still);
    assert.equal(moving(), undefined);
  }
  await act(async () => root.unmount());
  host.remove();
});

test("REF-042 · nos efeitos reativos, a tecla de exemplo e as apertadas acendem", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const geometry = KEYBOARD_GEOMETRIES[0];
  const reactive = {
    kind: "motion",
    mode: 7,
    color: { r: 255, g: 0, b: 0 },
    gain: 1,
    stepMs: 20,
    reverse: false,
  };
  const show = (props = {}) =>
    act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry,
          emission: reactive,
          layoutName: "ABNT2",
          rate: "high",
          ...props,
        }),
      ),
    );
  const lit = () =>
    [...host.querySelectorAll(".vata-key")].flatMap((key, index) =>
      Number(key.style.getPropertyValue("--vata-level")) > 0
        ? [geometry.keys[index].id]
        : [],
    );
  const press = (init, target = document.body) =>
    target.dispatchEvent(
      new window.KeyboardEvent("keydown", { bubbles: true, ...init }),
    );
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  await show();
  assert.deepEqual(lit(), ["key.letra_h"]);
  press({ code: "KeyP" });
  // Segurar a tecla não repete, e o que se digita num campo não aparece.
  press({ code: "KeyQ", repeat: true });
  const field = document.createElement("input");
  document.body.append(field);
  press({ code: "KeyW" }, field);
  field.remove();
  await wait(150);
  assert.deepEqual(lit().sort(), ["key.letra_h", "key.letra_p"]);

  // Tela coberta ou sem animação: não escuta. O quadro parado é o exemplo.
  await show({ animate: false });
  press({ code: "KeyM" });
  await wait(60);
  assert.deepEqual(lit(), ["key.letra_h"]);
  await act(async () => root.unmount());
  host.remove();
});

test("REF-042 · a prévia para com a janela fora de vista e segue quando ela volta", async () => {
  const calls = [];
  mockIPC((cmd, args) => {
    if (cmd.endsWith("watch_window_shown")) calls.push([cmd, args]);
    return null;
  });
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const show = (props = {}) =>
    act(async () =>
      root.render(
        createElement(KeyboardPreview, {
          geometry: KEYBOARD_GEOMETRIES[0],
          emission: { kind: "spectrum", gain: 1, stepMs: 5, reverse: false },
          layoutName: "ABNT2",
          rate: "high",
          ...props,
        }),
      ),
    );
  const moves = async () => {
    const tone = () =>
      host
        .querySelector(".vata-key")
        .parentElement.style.getPropertyValue("--glow-light");
    const before = tone();
    await new Promise((resolve) => setTimeout(resolve, 200));
    return tone() !== before;
  };
  let index = 0;
  const report = (message) =>
    act(async () =>
      window.__TAURI_INTERNALS__.runCallback(calls.at(-1)[1].changes.id, {
        message,
        index: index++,
      }),
    );
  const hide = (hidden) =>
    act(async () => {
      Object.defineProperty(document, "hidden", {
        configurable: true,
        value: hidden,
      });
      document.dispatchEvent(new window.Event("visibilitychange"));
    });

  await show();
  assert.deepEqual(
    calls.map(([cmd]) => cmd),
    ["watch_window_shown"],
  );
  assert.equal(await moves(), true);
  // Outra área de trabalho: só o sistema percebe.
  await report(false);
  assert.equal(await moves(), false);
  await report(true);
  assert.equal(await moves(), true);

  // Bandeja: a página percebe e deixa de observar.
  const { id } = calls[0][1].changes;
  await hide(true);
  assert.deepEqual(calls.at(-1), ["unwatch_window_shown", { id }]);
  assert.equal(await moves(), false);
  index = 0;
  await hide(false);
  assert.equal(calls.at(-1)[0], "watch_window_shown");
  assert.equal(await moves(), true);

  // Prévia parada não observa a janela.
  await show({ animate: false });
  assert.equal(calls.at(-1)[0], "unwatch_window_shown");
  await act(async () => root.unmount());
  delete document.hidden;
  host.remove();
  clearMocks();
});
