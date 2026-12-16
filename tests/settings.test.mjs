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

test("scroll spy seleciona a última categoria ao final", () => {
  const sections = [
    { top: 0, height: 346 },
    { top: 370, height: 306 },
    { top: 700, height: 526 },
    { top: 1250, height: 40 },
  ];
  assert.equal(activeCategory(sections, 0, 600, 1290), 0);
  assert.equal(activeCategory(sections, 370, 600, 1290), 1);
  assert.equal(activeCategory(sections, 690, 600, 1290), 3);
});

test("scroll spy antecipa a seção seguinte na metade do card anterior (REF-007)", () => {
  const sections = [
    { top: 0, height: 400 },
    { top: 424, height: 300 },
    { top: 748, height: 600 },
    { top: 1372, height: 500 },
  ];
  const at = (top) => activeCategory(sections, top, 500, 1872);
  // Geral só cede depois de metade do card ter saído pelo topo.
  assert.equal(at(199), 0);
  assert.equal(at(200), 1, "Aparência ativa com metade de Geral ainda visível");
  assert.equal(at(573), 1);
  assert.equal(at(574), 2);
  // A seção depende só da posição (não do sentido) e cresce ao descer.
  const order = [0, 100, 199, 200, 400, 573, 574, 900, 1047, 1048, 1300, 1372];
  const picked = order.map(at);
  assert.deepEqual(
    picked,
    [...picked].sort((x, y) => x - y),
    "nunca volta ao descer",
  );
  // No fim da rolagem vale a última, mesmo antes do limiar.
  assert.equal(at(1372), 3);
});

test("scroll spy espera a seção seguinte aparecer em janelas baixas", () => {
  const sections = [
    { top: 0, height: 800 },
    { top: 824, height: 300 },
    { top: 1148, height: 300 },
  ];
  const at = (top) => activeCategory(sections, top, 200, 1448);
  assert.equal(at(400), 0, "metade passou, mas Aparência ainda não aparece");
  assert.equal(at(624), 0);
  assert.equal(at(625), 1);
  assert.equal(at(0), 0, "a primeira no início da rolagem");
  assert.equal(at(1248), 2, "a última no fim da rolagem");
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
