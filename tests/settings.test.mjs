import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveLocale } from "../src/lib/locale.ts";
import {
  activeCategory,
  sectionStarts,
  sectionTarget,
} from "../src/features/settings/scroll.ts";
import { nameForSave, validDeviceName } from "../src/features/settings/name.ts";
import { moveDevice, visibleDevices } from "../src/features/home/model.ts";
import { restoredRoute } from "../src/features/navigation/routes.ts";

const a = {
  id: "sim-astro-a50-01",
  model: "astro_a50_gen4_pc_xbox",
  displayName: "Z",
  connection: "connected",
  persistentIdentity: true,
};
const b = {
  id: "sim-vata-pro-01",
  model: "redragon_vata_pro_abnt2",
  displayName: "Â",
  connection: "connected",
  persistentIdentity: true,
};

test("resolve idiomas explícitos e o fallback do ambiente", () => {
  assert.equal(resolveLocale("system", "en-US"), "en");
  assert.equal(resolveLocale("system", "fr-FR"), "pt-BR");
  assert.equal(resolveLocale("portuguese", "en"), "pt-BR");
  assert.equal(resolveLocale("english", "pt-BR"), "en");
});

// Cards como os das Configurações (topos em coordenadas do conteúdo, 24 px
// entre eles, 32 px no fim), abaixo de um título fixo de `offset` px.
const heights = [389, 288, 288, 366, 310, 344, 344];
const page = (offset, height) => {
  let top = offset;
  const sections = heights.map((size) => {
    const box = { top, height: size };
    top += size + 24;
    return box;
  });
  const content = top - 24 + 32;
  return {
    sections,
    view: { offset, height, maxScroll: content - offset - height },
  };
};
// Janela padrão (1024×680) e janela maximizada de 1080 px de altura.
const normal = page(99, 521);
const tall = page(99, 921);
const low = page(74, 286);
const at = ({ sections, view }, scrollTop) =>
  activeCategory(sections, { ...view, scrollTop });
const ranges = (layout) => {
  const spans = heights.map(() => 0);
  for (let top = 0; top <= layout.view.maxScroll; top++)
    spans[at(layout, top)]++;
  return spans;
};

test("scroll spy troca de seção quando o card chega ao meio da área visível", () => {
  assert.equal(at(normal, 0), 0);
  // Aparência (topo em 512) ativa quando chega ao meio (99 + 260,5).
  assert.equal(at(normal, 152), 0);
  assert.equal(at(normal, 153), 1);
  // Notificações (topo em 1526) segue ativa até Dados chegar ao meio.
  const dados = 1860 - 99 - 260.5;
  assert.equal(at(normal, 1167), 4);
  assert.equal(at(normal, Math.ceil(dados) - 1), 4);
  assert.equal(at(normal, Math.ceil(dados)), 5);
});

test("Sobre só vale com o card inteiro visível, no fim da rolagem", () => {
  for (const layout of [normal, tall, low]) {
    const { sections, view } = layout;
    const sobre = sections.at(-1);
    const whole = sobre.top + sobre.height - view.offset - view.height;
    assert.equal(whole, view.maxScroll - 32, "o fim menos a margem final");
    assert.equal(at(layout, whole - 1), 5, "Dados até lá");
    assert.equal(at(layout, whole), 6);
    assert.equal(at(layout, view.maxScroll), 6);
  }
  // Na janela alta, Dados vale desde o meio da tela até o fim (102 px), mais
  // que um passo da roda (83 px no WebKitGTK).
  const spans = ranges(tall);
  assert.ok(spans[5] > 83, `Dados com ${spans[5]} px`);
  for (const step of [83, 100]) {
    const seen = new Set();
    for (let top = 0; top < tall.view.maxScroll + step; top += step)
      seen.add(at(tall, Math.min(top, tall.view.maxScroll)));
    assert.equal(seen.size, heights.length, `passo ${step}`);
  }
});

test("janelas muito altas não pulam seções intermediárias", () => {
  const huge = page(99, 1281);
  const starts = sectionStarts(huge.sections, huge.view);
  for (let index = 1; index < starts.length; index++)
    assert.ok(starts[index] > starts[index - 1], `seção ${index} em ordem`);
  assert.ok(ranges(huge).every((span) => span > 0));
});

test("scroll spy segue a ordem nos dois sentidos, do início ao fim", () => {
  for (const layout of [normal, tall, low]) {
    const down = [];
    for (let top = 0; top <= layout.view.maxScroll; top++) {
      const index = at(layout, top);
      if (down.at(-1) !== index) down.push(index);
    }
    assert.deepEqual(down, [0, 1, 2, 3, 4, 5, 6]);
    const up = [];
    for (let top = layout.view.maxScroll; top >= 0; top--) {
      const index = at(layout, top);
      if (up.at(-1) !== index) up.push(index);
    }
    assert.deepEqual(up, [6, 5, 4, 3, 2, 1, 0]);
    assert.equal(at(layout, layout.view.maxScroll), 6, "Sobre no fim");
  }
  const still = { ...normal, view: { ...normal.view, maxScroll: 0 } };
  assert.equal(at(still, 0), 0, "sem rolagem");
});

test("scroll spy só ativa uma seção com o card já visível", () => {
  for (const layout of [normal, tall, low]) {
    const starts = sectionStarts(layout.sections, layout.view);
    for (let index = 1; index < starts.length; index++) {
      const onScreen = layout.sections[index].top - starts[index];
      assert.ok(
        onScreen < layout.view.offset + layout.view.height,
        `seção ${index} abaixo da área visível`,
      );
    }
  }
});

test("o clique leva a cada seção e a mantém ativa", () => {
  for (const layout of [normal, tall, low]) {
    for (let index = 0; index < heights.length; index++) {
      const top = sectionTarget(layout.sections, index, layout.view);
      assert.ok(top >= 0 && top <= layout.view.maxScroll);
      assert.equal(at(layout, top), index, `clique ${index}`);
    }
  }
  // Fora do fim, o card clicado fica logo abaixo do título.
  assert.equal(sectionTarget(normal.sections, 2, normal.view), 824 - 99);
});

test("valida renomeação com os mesmos domínios do núcleo", () => {
  const name = "e\u0301🧑‍💻".repeat(32);
  assert.equal(validDeviceName(`\u2003${name} `), name);
  assert.equal(validDeviceName(`${name}é`), null);
  for (const invalid of ["  ", "a\nb", "a\u2028b"])
    assert.equal(validDeviceName(invalid), null);
});

test("ordenação, edição de ordem e fallback de rota são determinísticos", () => {
  const devices = [b, a];
  const options = {
    locale: "pt-BR",
    preferences: [
      { id: a.id, lastAccess: 2 },
      { id: b.id, lastAccess: 1 },
    ],
    customOrder: [b.id],
  };
  assert.deepEqual(
    visibleDevices(devices, true, { ...options, order: "name_asc" }),
    [b, a],
  );
  assert.deepEqual(
    visibleDevices(devices, true, { ...options, order: "name_desc" }),
    [a, b],
  );
  assert.deepEqual(
    visibleDevices(devices, true, { ...options, order: "category" }),
    [a, b],
  );
  assert.deepEqual(
    visibleDevices(devices, true, { ...options, order: "last_access" }),
    [a, b],
  );
  assert.deepEqual(
    visibleDevices(devices, true, { ...options, order: "custom" }),
    [b, a],
  );
  assert.deepEqual(moveDevice([b.id, a.id], a.id, b.id), [a.id, b.id]);
  assert.deepEqual(
    restoredRoute({ kind: "device", id: a.id, view: "lighting" }, devices),
    { kind: "home" },
  );
  assert.equal(
    restoredRoute({ kind: "device", id: a.id, view: "controls" }, devices).kind,
    "device",
  );
  assert.equal(
    restoredRoute({ kind: "device", id: a.id, view: "controls" }, [
      { ...a, persistentIdentity: false },
    ]).kind,
    "home",
  );
});

test("a restauração do nome é um rascunho e só a confirmação pede null", () => {
  const original = "Nome de fábrica";
  const confirmed = "Meu dispositivo";
  const restored = { value: original, restoreOriginal: true };
  assert.equal(nameForSave(restored), null);
  assert.equal(nameForSave({ value: confirmed }), confirmed);
  // Editar depois de restaurar representa um novo nome, inclusive se igual ao original.
  assert.equal(
    nameForSave({ value: " Nome após restaurar " }),
    "Nome após restaurar",
  );
  assert.equal(nameForSave({ value: original }), original);
  assert.equal(nameForSave({ value: "  " }), undefined);
});
