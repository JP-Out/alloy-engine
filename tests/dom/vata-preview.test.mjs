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

let server, VataLighting, LocaleContext;
before(async () => {
  server = await createAppServer();
  ({ VataLighting } = await server.ssrLoadModule(
    "/src/features/vata/page.tsx",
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
