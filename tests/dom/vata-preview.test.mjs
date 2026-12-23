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
    state.read.snapshot.reading.effect.id = 12;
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
    const sent = locale === "en" ? "Nothing was sent." : "Nada foi enviado.";
    for (const reason of ["rate_limited", "no_restore", "quarantined"]) {
      state.write.last = { kind: "refused", reason };
      await lighting(locale, state, (host) => {
        assert.equal(
          host.textContent.split(sent).length - 1,
          reason === "rate_limited" ? 1 : 0,
        );
      });
    }
    state.write.last = { kind: "unconfirmed", fault: "readback" };
    await lighting(locale, state, (host) => {
      assert.ok(
        host.textContent.includes(
          locale === "en" ? "Unconfirmed" : "Sem confirmação",
        ),
      );
      assert.ok(!host.textContent.includes(sent));
    });
    state.read = { kind: "refused", reason: "busy" };
    state.write.last = { kind: "refused", reason: "busy" };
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
  reading.lit = "unknown";
  reading.speed.read = "unconfirmed";
  reading.direction = {
    value: { raw: 0xff, choice: "first", physicalConfirmed: false },
    read: "confirmed",
  };
  Object.assign(state.write.access, {
    effects: [4, 6, 12, 20],
    brightness: [],
    speed: [],
    direction: true,
    toggle: null,
    ...change,
  });
  return state;
}

for (const locale of ["pt-BR", "en"]) {
  test(`REF-037 · direção da Corrida das Sombras em ${locale}`, async () => {
    const sent = [];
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
      // Houve leitura: o interruptor não pode dizer que ela faltou.
      assert.equal(
        host.querySelector(".vata-toggle-unavailable").textContent,
        locale === "en" ? "Unverified" : "Em validação",
      );
      assert.ok(
        [...host.querySelectorAll('input[type="range"]')].every(
          (input) => input.disabled,
        ),
      );
      await act(async () => up.click());
      assert.deepEqual(sent, [], "a opção atual não gera escrita");
      await act(async () => down.click());
      assert.deepEqual(sent, [{ kind: "direction", choice: "second" }]);
    });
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
