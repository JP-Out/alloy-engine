import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveLocale } from "../src/lib/locale.ts";
import {
  activeCategory,
  endSpace,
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
// entre eles e a margem final variável), abaixo de um título fixo.
const heights = [389, 288, 288, 366, 310, 344, 344];
const page = (offset, height) => {
  let top = offset;
  const sections = heights.map((size) => {
    const box = { top, height: size };
    top += size + 24;
    return box;
  });
  const content = top - 24 + endSpace(sections.at(-1), height);
  return {
    sections,
    view: { offset, height, maxScroll: content - offset - height },
  };
};
// Janela padrão (1024×680).
const normal = page(99, 521);
// Áreas visíveis de 250 a 1400 px, inclusive 980 e 1022 (revisão DuoForge).
const sweep = [];
for (let height = 250; height <= 1400; height += 10)
  sweep.push(page(99, height));
// Também a janela maximizada de 1080 px e a baixa (360×460).
sweep.push(page(99, 921), page(99, 1022), page(74, 286));
const at = ({ sections, view }, scrollTop) =>
  activeCategory(sections, { ...view, scrollTop });
const ranges = (layout) => {
  const spans = heights.map(() => 0);
  for (let top = 0; top <= layout.view.maxScroll; top++)
    spans[at(layout, top)]++;
  return spans;
};
const label = ({ view }) => `área ${view.height}`;

test("scroll spy troca de seção quando o card chega ao meio da área visível", () => {
  assert.equal(at(normal, 0), 0);
  // Aparência (topo em 512) ativa quando chega ao meio (99 + 260,5).
  assert.equal(at(normal, 152), 0);
  assert.equal(at(normal, 153), 1);
  // Notificações segue ativa até Dados (topo em 1860) chegar ao meio.
  const dados = Math.ceil(1860 - 99 - 260.5);
  assert.equal(at(normal, dados - 1), 4);
  assert.equal(at(normal, dados), 5);
});

test("o destaque só passa adiante quando o card anterior sai do centro", () => {
  for (const layout of [...sweep, page(99, 1280)]) {
    const { sections, view } = layout;
    const starts = sectionStarts(sections, view);
    for (let index = 1; index < sections.length - 1; index++) {
      const previous = sections[index - 1];
      const centered =
        previous.top + previous.height - view.offset - view.height / 2;
      // Só se até a seção seguinte não restar um passo da roda (84 px) a
      // troca pode vir antes; senão a roda pularia a seção.
      if (starts[index + 1] - centered >= 84)
        assert.ok(
          starts[index] >= centered - 0.5,
          `${label(layout)}: ${index}`,
        );
    }
  }
  // Até 1300 px de área visível, nunca com o card anterior no centro.
  for (const layout of [...sweep, page(99, 1280)]) {
    const { sections, view } = layout;
    if (view.height > 1300) continue;
    for (let top = 0; top <= view.maxScroll; top++) {
      const index = at(layout, top);
      if (index === 0 || index === sections.length - 1) continue;
      const middle = top + view.offset + view.height / 2;
      const previous = sections[index - 1];
      assert.ok(
        previous.top + previous.height <= middle + 0.5,
        `${label(layout)}, ${top}`,
      );
    }
  }
  // Caso da revisão: em 1280 px, Dados entre 1097 e 1110.
  const big = page(99, 1280);
  const dados = sectionStarts(big.sections, big.view)[5];
  assert.ok(dados >= 1096.5 && dados <= 1110, `Dados em ${dados}`);
});

test("a roda passa por todas as seções nos dois sentidos", () => {
  for (const layout of sweep) {
    const max = layout.view.maxScroll;
    // Passo da roda no WebKitGTK (83 px), em que o aplicativo roda.
    for (const step of [83]) {
      const down = new Set();
      for (let top = 0; top < max + step; top += step)
        down.add(at(layout, Math.min(top, max)));
      const up = new Set();
      for (let top = max; top > -step; top -= step)
        up.add(at(layout, Math.max(top, 0)));
      assert.equal(
        down.size,
        heights.length,
        `${label(layout)}, desce ${step}`,
      );
      assert.equal(up.size, heights.length, `${label(layout)}, sobe ${step}`);
    }
    const spans = ranges(layout);
    // Pelo menos um passo da roda e um pixel (120 px quando não antecipa
    // uma troca com o card anterior ainda no centro).
    const minimum = Math.min(84, max / heights.length);
    for (let index = 1; index < heights.length - 1; index++)
      assert.ok(spans[index] >= minimum - 1, `${label(layout)}: ${index}`);
  }
  // Na janela de 980 px, Dados tinha só 42 px.
  assert.ok(ranges(page(99, 980))[5] >= 84);
});

test("a ordem é a mesma nos dois sentidos, do início ao fim", () => {
  for (const layout of sweep) {
    const down = [];
    for (let top = 0; top <= layout.view.maxScroll; top++) {
      const index = at(layout, top);
      if (down.at(-1) !== index) down.push(index);
    }
    assert.deepEqual(down, [0, 1, 2, 3, 4, 5, 6], label(layout));
    assert.equal(at(layout, layout.view.maxScroll), 6, "Sobre no fim");
  }
  const still = { ...normal, view: { ...normal.view, maxScroll: 0 } };
  assert.equal(at(still, 0), 0, "sem rolagem");
});

test("Sobre só vale inteiro na área visível ou, se não couber, cobrindo-a", () => {
  for (const layout of sweep) {
    const { sections, view } = layout;
    const sobre = sections.at(-1);
    const starts = sectionStarts(sections, view);
    const visible = (top) => [
      top + view.offset,
      top + view.offset + view.height,
    ];
    for (const top of [Math.ceil(starts.at(-1)), view.maxScroll]) {
      const [from, to] = visible(top);
      if (sobre.height <= view.height) {
        assert.ok(sobre.top >= from - 0.5, `${label(layout)}: topo em ${top}`);
        assert.ok(
          sobre.top + sobre.height <= to + 0.5,
          `${label(layout)}: base`,
        );
      } else {
        assert.ok(
          sobre.top <= from + 0.5 && sobre.top + sobre.height >= to - 0.5,
        );
      }
    }
    // Até lá, continua Dados e diagnóstico.
    assert.equal(at(layout, Math.ceil(starts.at(-1)) - 1), 5, label(layout));
  }
});

test("scroll spy só ativa uma seção com o card já visível", () => {
  for (const layout of sweep) {
    const starts = sectionStarts(layout.sections, layout.view);
    for (let index = 1; index < starts.length; index++) {
      const onScreen = layout.sections[index].top - starts[index];
      assert.ok(
        onScreen < layout.view.offset + layout.view.height,
        `${label(layout)}: seção ${index} abaixo da área visível`,
      );
    }
  }
});

test("o clique leva a cada seção e a mantém ativa", () => {
  for (const layout of sweep) {
    for (let index = 0; index < heights.length; index++) {
      const top = sectionTarget(layout.sections, index, layout.view);
      assert.ok(Number.isInteger(top), "rolagem inteira");
      assert.ok(top >= 0 && top <= layout.view.maxScroll);
      assert.equal(at(layout, top), index, `${label(layout)}: clique ${index}`);
      // O topo do card clicado fica visível, abaixo do título.
      const card = layout.sections[index];
      assert.ok(
        card.top >= top + layout.view.offset - 0.5,
        `${label(layout)}: ${index}`,
      );
    }
  }
  // Após o clique em Sobre, as duas bordas: inteiro se couber, senão com o
  // topo logo abaixo do título.
  for (const { sections, view } of sweep) {
    const sobre = sections.at(-1);
    const top = sectionTarget(sections, sections.length - 1, view);
    const [from, to] = [top + view.offset, top + view.offset + view.height];
    assert.ok(sobre.top >= from - 0.5, `área ${view.height}: topo de Sobre`);
    if (sobre.height <= view.height)
      assert.ok(sobre.top + sobre.height <= to + 0.5, `área ${view.height}`);
    else
      assert.ok(
        sobre.top <= from + 0.5,
        `área ${view.height}: junto ao título`,
      );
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
