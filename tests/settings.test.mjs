import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveLocale } from "../src/lib/locale.ts";
import { activeCategory } from "../src/features/settings/scroll.ts";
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

// Cards como os das Configurações em 1024×680: título fixo de 99 px, área
// visível de 521 px e 24 px entre os cards (topos em coordenadas do conteúdo).
const heights = [389, 288, 288, 366, 310, 344, 344];
const cardsAt = (offset) => {
  let top = offset;
  return heights.map((height) => {
    const box = { top, height };
    top += height + 24;
    return box;
  });
};
const sections = cardsAt(99);
const content = sections.at(-1).top + sections.at(-1).height + 32;
const view = { offset: 99, height: 521, maxScroll: content - 620 };
const at = (scrollTop, sizes = view, boxes = sections) =>
  activeCategory(boxes, { ...sizes, scrollTop });

test("scroll spy troca de seção quando o card chega ao meio da área visível", () => {
  assert.equal(at(0), 0);
  // Aparência (topo em 512) ativa quando chega ao meio (99 + 260,5).
  assert.equal(at(152), 0);
  assert.equal(at(153), 1);
  // O clique põe o card no topo e a seção escolhida continua ativa.
  for (let index = 0; index < 4; index++)
    assert.equal(at(sections[index].top - 99), index, `clique ${index}`);
});

test("scroll spy passa por todas as seções até o fim, sem pular nenhuma", () => {
  const seen = [];
  for (let top = 0; top <= view.maxScroll; top++) {
    const index = at(top);
    if (seen.at(-1) !== index) seen.push(index);
  }
  assert.deepEqual(seen, [0, 1, 2, 3, 4, 5, 6], "ordem única ao descer");
  const up = [];
  for (let top = view.maxScroll; top >= 0; top--) {
    const index = at(top);
    if (up.at(-1) !== index) up.push(index);
  }
  assert.deepEqual(up, [6, 5, 4, 3, 2, 1, 0], "mesma sequência ao subir");
  // Dados e diagnóstico tem um trecho próprio antes de Sobre.
  const dados = [];
  for (let top = 0; top <= view.maxScroll; top++)
    if (at(top) === 5) dados.push(top);
  assert.ok(dados.length > 60, `Dados por ${dados.length} px`);
  assert.equal(at(view.maxScroll), 6, "Sobre no fim da rolagem");
});

test("scroll spy em janela baixa e sem rolagem", () => {
  const low = { offset: 74, height: 286, maxScroll: content - 360 };
  const boxes = cardsAt(74);
  const seen = [];
  for (let top = 0; top <= low.maxScroll; top++) {
    const index = at(top, low, boxes);
    if (seen.at(-1) !== index) seen.push(index);
  }
  assert.deepEqual(seen, [0, 1, 2, 3, 4, 5, 6]);
  assert.equal(at(0, { ...view, maxScroll: 0 }), 0, "tudo visível");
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
