// REF-083: direção e paleta do VATA pelo teclado, como um grupo de rádio.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import {
  act,
  createAppServer,
  createElement,
  createRoot,
  document,
  window,
} from "./support.mjs";

let server, DirectionControl, PaletteControl;
before(async () => {
  server = await createAppServer();
  ({ DirectionControl, PaletteControl } = await server.ssrLoadModule(
    "/src/features/vata/controls.tsx",
  ));
});
after(async () => {
  await server?.close();
  window.close();
});

/** Monta o grupo; `check` recebe os comandos e as escolhas enviadas. */
async function group(control, initial, check) {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const sent = [];
  let props = { labelId: "rotulo", disabled: false, ...initial };
  const render = (next = {}) => {
    props = { ...props, ...next };
    return act(async () =>
      root.render(
        createElement(control, {
          ...props,
          onChange: (value) => {
            sent.push(value);
            void render({ value });
          },
        }),
      ),
    );
  };
  const options = () => [...host.querySelectorAll('[role="radio"]')];
  try {
    await render();
    await check({
      sent,
      render,
      options,
      tabbable: () =>
        options().flatMap((option, index) =>
          option.tabIndex === 0 ? [index] : [],
        ),
      focused: () => options().indexOf(document.activeElement),
      focus: (index) => act(async () => options()[index].focus()),
      key: async (key, init = {}) => {
        const event = new window.KeyboardEvent("keydown", {
          key,
          bubbles: true,
          cancelable: true,
          ...init,
        });
        await act(async () => void document.activeElement.dispatchEvent(event));
        return event.defaultPrevented;
      },
    });
  } finally {
    await act(async () => root.unmount());
    host.remove();
  }
}

test("Tab entra só pela opção marcada, ou pela primeira sem valor reconhecido", async () => {
  await group(PaletteControl, { value: 2 }, async (control) => {
    assert.deepEqual(control.tabbable(), [2]);
    await control.render({ value: null });
    assert.deepEqual(control.tabbable(), [0]);
  });
  // A ordem na tela é a contrária da ordem dos valores neste conjunto.
  await group(
    DirectionControl,
    { set: "right_left", value: "first" },
    async (control) => {
      assert.deepEqual(control.tabbable(), [1]);
      await control.render({ value: null });
      assert.deepEqual(control.tabbable(), [0]);
    },
  );
});

test("as setas escolhem a vizinha e dão a volta nas pontas", async () => {
  await group(PaletteControl, { value: 0 }, async (control) => {
    await control.focus(0);
    for (const [key, index] of [
      ["ArrowRight", 1],
      ["ArrowDown", 2],
      ["ArrowUp", 1],
      ["ArrowLeft", 0],
      ["ArrowLeft", 3],
      ["ArrowRight", 0],
    ]) {
      assert.equal(await control.key(key), true);
      assert.equal(control.focused(), index);
      assert.deepEqual(control.tabbable(), [index]);
    }
    assert.deepEqual(control.sent, [1, 2, 1, 0, 3, 0]);
  });
  await group(
    DirectionControl,
    { set: "right_left", value: "second" },
    async (control) => {
      await control.focus(0);
      await control.key("ArrowRight");
      assert.equal(control.focused(), 1);
      assert.deepEqual(control.sent, ["first"]);
    },
  );
});

test("segurar a seta vale um passo; atalhos e outras teclas não escolhem", async () => {
  await group(PaletteControl, { value: 0 }, async (control) => {
    await control.focus(0);
    assert.equal(await control.key("ArrowRight", { repeat: true }), true);
    for (const init of [{ altKey: true }, { ctrlKey: true }, { metaKey: true }])
      assert.equal(await control.key("ArrowRight", init), false);
    assert.equal(await control.key("a"), false);
    assert.deepEqual(control.sent, []);
    assert.equal(control.focused(), 0);
  });
});

test("o foco volta à opção escolhida quando a alteração pendente termina", async () => {
  await group(PaletteControl, { value: 0 }, async (control) => {
    await control.focus(0);
    await control.key("ArrowRight");
    await control.render({ disabled: true });
    // O navegador tira o foco de um controle desabilitado.
    await act(async () => {
      const [, chosen] = control.options();
      chosen.disabled = false;
      chosen.blur();
      chosen.disabled = true;
    });
    assert.equal(control.focused(), -1);
    await control.render({ disabled: false });
    assert.equal(control.focused(), 1);
    await control.key("ArrowRight");
    assert.deepEqual(control.sent, [1, 2]);
  });
});
