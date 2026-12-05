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

test("scroll spy seleciona o último título e a última categoria ao final", () => {
  const positions = [16, 370, 700, 1250];
  assert.equal(activeCategory(positions, 0, 600, 1290), 0);
  assert.equal(activeCategory(positions, 346, 600, 1290), 1);
  assert.equal(activeCategory(positions, 690, 600, 1290), 3);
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
