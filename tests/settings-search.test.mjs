import assert from "node:assert/strict";
import { test } from "node:test";
import { settingsLabels } from "../src/features/settings/options.ts";
import { catalog, searchSettings } from "../src/features/settings/search.ts";

const device = (id, model, displayName) => ({ id, model, displayName });
const vata = device("v", "redragon_vata_pro_abnt2", "Redragon VATA PRO");
const astro = device("a", "astro_a50_gen4_pc_xbox", "ASTRO A50");
const all = [vata, astro, device("x", "unknown", "Teclado genérico")];
const found = (query, devices = []) => [
  ...searchSettings(query, devices).labels,
];

test("nothing typed shows the whole page", () => {
  assert.equal(searchSettings("", all), null);
  assert.equal(searchSettings("   ", all), null);
});

test("every setting is in the catalog once", () => {
  const labels = catalog.flatMap(({ entries }) =>
    entries.map(({ label }) => label),
  );
  assert.equal(new Set(labels).size, labels.length);
  for (const label of Object.values(settingsLabels))
    assert.ok(labels.includes(label), label);
});

test("the approved examples", () => {
  assert.deepEqual(found("anima"), [
    "Animações da interface",
    "Animações da prévia RGB",
    "Fluidez da prévia",
  ]);
  assert.deepEqual(found("modo noturno"), ["Tema"]);
  const layout = searchSettings("layout", all);
  assert.deepEqual(
    [...layout.labels],
    ["Detectar layout e formato", "Layout padrão"],
  );
  assert.deepEqual(
    layout.devices.map(({ device, label }) => [device.id, label]),
    [["v", "Layout"]],
  );
  assert.deepEqual(layout.counts, [0, 0, 0, 2, 0, 0, 0]);
  assert.equal(layout.total, 3);
  assert.equal(searchSettings("bluetooth", all).total, 0);
});

test("other words work in both languages, without accents or case", () => {
  for (const [query, label] of [
    ["LINGUA", "Idioma"],
    ["startup", "Iniciar com o sistema"],
    ["ligar o computador", "Iniciar com o sistema"],
    ["segundo plano", "Iniciar minimizado"],
    ["tray", "Ao fechar a janela"],
    ["continuar de onde parei", "Restaurar última visualização"],
    ["dark mode", "Tema"],
    ["escuro", "Tema"],
    ["start screen", "Visualização padrão da Home"],
    ["procurar aparelho", "Detecção automática"],
    ["offline", "Exibir desconectados"],
    ["incompativel", "Exibir identificados sem suporte"],
    ["ultimo acesso", "Ordenação dos dispositivos"],
    ["tamanho do teclado", "Formato padrão"],
    ["75%", "Formato padrão"],
    ["fps", "Fluidez da prévia"],
    ["porcentagem", "Limiar padrão"],
    ["cópia de segurança", "Exportar configurações"],
    ["log", "Registros do aplicativo"],
    ["reset", "Restaurar padrões"],
    ["versao", "Versão do Alloy Engine"],
  ])
    assert.ok(found(query).includes(label), `${query} → ${label}`);
});

test("a category or device name brings everything in it", () => {
  assert.equal(searchSettings("notificações", []).counts[4], 4);
  assert.equal(searchSettings("keyboards", []).counts[3], 5);
  assert.equal(searchSettings("about", []).counts[6], 5);
  const { devices } = searchSettings("vata", all);
  assert.equal(devices.length, 5);
  assert.ok(devices.every(({ device }) => device === vata));
});

test("only punctuation finds nothing", () => {
  assert.equal(searchSettings("?!", all).total, 0);
});
