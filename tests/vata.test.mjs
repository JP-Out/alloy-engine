import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  KEYBOARD_GEOMETRIES,
  VATA_EFFECTS,
  VATA_KEYBOARD_GEOMETRY,
  VATA_LEVEL_MAX,
} from "../src/lib/contracts.ts";
import { choices } from "../src/features/settings/options.ts";
import { catalogGrid, catalogKey } from "../src/features/vata/catalog-keys.ts";
import {
  emissionTones,
  hslToRgb,
  parseHex,
  rgbToHex,
  rgbToHsv,
  hsvToRgb,
} from "../src/features/vata/color.ts";
import {
  catalog,
  clampLevel,
  clampPalette,
  detectedKeyboard,
  directionLabels,
  directionOrder,
  effectiveKeyboard,
  emissionFor,
  emissionGain,
  sameEmission,
  transitionMs,
  fieldsFor,
  geometryFor,
  identificationRows,
  initialDraft,
  isDemoInventory,
  isLit,
  keyboardName,
  keyboardView,
  levelsFor,
  lightingView,
  selectEffect,
  spectrumColor,
  spectrumCycleColor,
  spectrumStepMs,
  supportedKeyboards,
  toggleLighting,
  withBrightness,
  zeroTurnsOff,
} from "../src/features/vata/model.ts";

const ABNT2_FULL_SIZE = KEYBOARD_GEOMETRIES[0];

const demo = { demo: true, connected: true };

const kinds = (mode) =>
  fieldsFor(mode).effect.fields.map((field) => field.kind);

test("o catálogo expõe os 19 efeitos, sem duplicatas e sem o código 19", () => {
  const ids = VATA_EFFECTS.map(({ id }) => id);
  assert.equal(ids.length, 19);
  assert.equal(new Set(ids).size, 19);
  assert.deepEqual(ids, [...Array.from({ length: 18 }, (_, i) => i + 1), 20]);
});

test("campos condicionais seguem o efeito, sem inventar controles", () => {
  assert.deepEqual(kinds(4).sort(), ["brightness", "speed"].sort());
  assert.ok(kinds(6).includes("color"));
  assert.ok(!kinds(6).includes("speed"));
  assert.ok(kinds(17).includes("palette"));
  assert.equal(fieldsFor(20).effect.perKeyEditor, true);
  assert.equal(fieldsFor(4).effect.perKeyEditor, false);
});

test("modos desconhecidos não têm campos nem leitura presumida", () => {
  assert.equal(fieldsFor(19).kind, "unknown");
  assert.equal(fieldsFor(99).kind, "unknown");
  assert.equal(emissionFor({ ...initialDraft, mode: 99 }).kind, "unavailable");
});

test("leitura e escrita são perguntas independentes", () => {
  const brightness = fieldsFor(4).effect.fields.find(
    (field) => field.kind === "brightness",
  );
  assert.ok(brightness);
  assert.ok("read" in brightness);
  assert.ok("write" in brightness);
});

test("a seleção só aceita efeitos do catálogo", () => {
  assert.equal(selectEffect(initialDraft, 6).mode, 6);
  assert.equal(selectEffect(initialDraft, 19), initialDraft);
  assert.equal(selectEffect(initialDraft, 0), initialDraft);
});

test("o brilho começa em 1 onde zero apaga; a velocidade inclui o zero", () => {
  assert.deepEqual(levelsFor(4, "brightness"), [1, 2, 3, 4, 5]);
  assert.deepEqual(levelsFor(6, "brightness"), [1, 2, 3, 4, 5]);
  assert.deepEqual(levelsFor(4, "speed"), [0, 1, 2, 3, 4, 5]);
  assert.deepEqual(levelsFor(16, "brightness"), [1, 2, 3, 4, 5]);
  // Efeito desconhecido: só o domínio documentado.
  const levels = levelsFor(99, "brightness");
  assert.equal(levels[0], 0);
  assert.equal(levels.at(-1), VATA_LEVEL_MAX);
});

test("trocar de efeito na demonstração leva os níveis aos do novo efeito", () => {
  const dim = withBrightness({ ...initialDraft, mode: 11, speed: 20 }, 0);
  const spectrum = selectEffect(dim, 4);
  assert.equal(spectrum.brightness, 1);
  assert.equal(spectrum.speed, 5);
  assert.equal(isLit(spectrum), true);
  assert.equal(selectEffect(initialDraft, 16).brightness, 5);
});

test("níveis e paleta são limitados aos domínios brutos", () => {
  assert.equal(clampLevel(-3), 0);
  assert.equal(clampLevel(99), VATA_LEVEL_MAX);
  assert.equal(clampLevel(3.4), 3);
  assert.equal(clampPalette(-1), 0);
  assert.equal(clampPalette(40) <= 3, true);
});

test("a emissão reflete ligado, apagado e o modelo de cada efeito", () => {
  assert.equal(emissionFor({ ...initialDraft, on: false }).kind, "off");
  assert.equal(emissionFor({ ...initialDraft, mode: 4 }).kind, "spectrum");
  const solid = emissionFor({ ...initialDraft, mode: 6 });
  assert.equal(solid.kind, "uniform");
  assert.deepEqual(solid.color, initialDraft.color);
  const runner = emissionFor({ ...initialDraft, mode: 1, speed: 0 });
  assert.equal(runner.kind, "motion");
  // Sem controle de velocidade, a demonstração usa a mais rápida.
  assert.equal(runner.stepMs, 13 * 0.8875);
  // A direção de outro efeito não vira o sentido de quem não a oferece.
  const second = { ...initialDraft, direction: "second" };
  assert.equal(emissionFor({ ...second, mode: 5 }).reverse, false);
  assert.equal(emissionFor({ ...second, mode: 12 }).reverse, true);
  assert.equal(emissionFor({ ...initialDraft, mode: 20 }).kind, "unavailable");
});

test("a posição dos botões de direção não segue o byte, e o rótulo sim", () => {
  const shown = (id) => {
    const { set } = catalog
      .find((effect) => effect.id === id)
      .fields.find(({ kind }) => kind === "direction").domain;
    return directionOrder(set).map((choice) => [
      choice,
      directionLabels[set][choice === "first" ? 0 : 1],
    ]);
  };
  // `first` é o byte `ff`.
  assert.deepEqual(shown(2), [
    ["first", "Para a esquerda"],
    ["second", "Para a direita"],
  ]);
  assert.deepEqual(shown(3), [
    ["second", "Para a esquerda"],
    ["first", "Para a direita"],
  ]);
  assert.deepEqual(shown(18), [
    ["second", "Espalhar"],
    ["first", "Convergir"],
  ]);
});

test("Spectrum com brilho zero apaga, reconcilia o interruptor e restaura o último brilho", () => {
  let draft = withBrightness(initialDraft, 9);
  assert.equal(draft.restoreBrightness, 9);
  draft = withBrightness(draft, 0);
  assert.equal(draft.brightness, 0);
  assert.equal(draft.restoreBrightness, 9);
  assert.equal(emissionFor(draft).kind, "off");
  assert.equal(draft.on, true);
  assert.equal(lightingView(draft, demo).toggle, "off");
  assert.equal(lightingView(draft, demo).locked, false);
  // Religar restaura a referência anterior válida.
  const restored = toggleLighting(draft);
  assert.equal(restored.brightness, 9);
  assert.equal(emissionFor(restored).kind, "spectrum");
  assert.equal(lightingView(restored, demo).toggle, "on");
  // Subir o brilho a partir de zero também reacende.
  assert.equal(emissionFor(withBrightness(draft, 2)).kind, "spectrum");
});

test("o interruptor desliga e religa sem tocar o brilho", () => {
  const off = toggleLighting(initialDraft);
  assert.equal(off.on, false);
  assert.equal(off.brightness, initialDraft.brightness);
  assert.equal(lightingView(off, demo).toggle, "off");
  assert.equal(lightingView(off, demo).locked, true);
  assert.deepEqual(toggleLighting(off), initialDraft);
});

test("o zero apaga em todos os efeitos do catálogo, e só neles", () => {
  for (const { id } of catalog) {
    assert.equal(zeroTurnsOff(id), true, String(id));
    const draft = withBrightness({ ...initialDraft, mode: id }, 0);
    assert.equal(isLit(draft), false, String(id));
    assert.equal(emissionFor(draft).kind, "off", String(id));
  }
  assert.equal(zeroTurnsOff(19), false);
  const unknown = withBrightness({ ...initialDraft, mode: 19 }, 0);
  assert.equal(isLit(unknown), true);
});

test("REF-042 · brilho e duração das transições da prévia", () => {
  for (const mode of [4, 6]) {
    const gains = [1, 2, 3, 4, 5].map(
      (level) =>
        emissionFor(withBrightness({ ...initialDraft, mode }, level)).gain,
    );
    assert.ok(gains[0] > 0.3, "o mínimo continua visível");
    assert.equal(gains.at(-1), 1);
    assert.ok(gains.every((gain, i) => i === 0 || gain > gains[i - 1]));
  }
  // Sem tabela conhecida, a intensidade não é inventada.
  assert.equal(emissionGain(19, 2), 1);
  assert.equal(emissionGain(6, 25), 1);
  const red = {
    kind: "uniform",
    color: { r: 255, g: 0, b: 0 },
    gain: 1,
  };
  const blue = { ...red, color: { r: 0, g: 0, b: 255 } };
  const off = { kind: "off" };
  const spectrum = { kind: "spectrum", gain: 1, stepMs: 96, reverse: false };
  assert.equal(transitionMs(red, blue), 200);
  assert.equal(transitionMs(red, { ...red, gain: 0.5 }), 200);
  assert.equal(transitionMs(spectrum, off), 300);
  // Mudar só a velocidade não tem transição, mas é outra emissão.
  const faster = { ...spectrum, stepMs: 24 };
  assert.equal(transitionMs(spectrum, faster), 0);
  assert.equal(transitionMs(spectrum, { ...spectrum, gain: 0.5 }), 200);
  assert.ok(!sameEmission(spectrum, faster));
  assert.ok(!sameEmission(spectrum, { ...spectrum, reverse: true }));
  assert.equal(transitionMs(off, red), 300);
  assert.ok(sameEmission(red, structuredClone(red)));
  assert.ok(!sameEmission(red, blue));
  assert.ok(!sameEmission(red, { ...red, gain: 0.5 }));
  assert.ok(!sameEmission(off, { kind: "unknown" }));
});

test("inventário real sem leitura: estado desconhecido e nenhum controle físico", () => {
  for (const state of [
    { demo: false, connected: true },
    { demo: false, connected: false },
    { demo: true, connected: false },
  ]) {
    const view = lightingView(initialDraft, state);
    assert.equal(view.available, false);
    assert.equal(view.toggle, "unknown");
    assert.equal(view.emission.kind, "unknown");
    assert.equal(view.locked, true);
    assert.ok(Object.values(view.shows).every((shown) => shown === false));
  }
  const live = lightingView(initialDraft, demo);
  assert.equal(live.shows.brightness, true);
  assert.equal(live.shows.speed, true);
  assert.equal(live.shows.color, false);
  assert.equal(
    lightingView({ ...initialDraft, mode: 3 }, demo).shows.color,
    true,
  );
  assert.equal(
    lightingView({ ...initialDraft, mode: 20 }, demo).shows.perKeyEditor,
    true,
  );
});

test("a identificação não apresenta constantes da bancada como dados lidos", () => {
  const rows = identificationRows({ transport: "usb" });
  const text = JSON.stringify(rows);
  assert.ok(!/0c45|5004|1\.05|0105/i.test(text));
  for (const title of ["ID USB", "Revisão USB"]) {
    const row = rows.find((candidate) => candidate.title === title);
    assert.equal(row.value, null);
    assert.equal(row.source, "unavailable");
  }
  for (const row of rows.filter(({ source }) => source === "catalog")) {
    assert.ok(row.value);
  }
  assert.equal(
    identificationRows({ transport: "wireless" }).find(
      ({ title }) => title === "Conexão",
    ).value,
    null,
  );
});

test("a representação desenha a geometria que ela nomeia", () => {
  for (const preference of [
    undefined,
    { mode: "global" },
    { mode: "custom", layout: "abnt2", format: "full_size" },
  ]) {
    const view = keyboardView(preference, null, detectedKeyboard);
    assert.equal(view.limited, false);
    assert.equal(view.geometry, VATA_KEYBOARD_GEOMETRY);
    assert.equal(
      view.name,
      keyboardName(view.geometry.layout, view.geometry.format),
    );
  }
  assert.equal(supportedKeyboards.length, 15);
  assert.equal(geometryFor("abnt2", "full_size"), ABNT2_FULL_SIZE);
});

test("o desenho do VATA tem o zero largo e só o ponto; o ABNT2 genérico mantém ponto e vírgula", () => {
  const numpadRow = (geometry) =>
    geometry.keys
      .filter(({ id }) =>
        ["key.num_0", "key.num_period", "key.num_comma"].includes(id),
      )
      .map(({ legend, rects }) => [legend, rects[0].w]);
  assert.deepEqual(numpadRow(VATA_KEYBOARD_GEOMETRY), [
    ["0", 68],
    [".", 32],
  ]);
  assert.deepEqual(numpadRow(ABNT2_FULL_SIZE), [
    ["0", 32],
    [".", 32],
    [",", 32],
  ]);
});

test("um par ainda não suportado é preservado e a prévia declara a limitação", () => {
  const stored = { mode: "custom", layout: "jis", format: "tkl" };
  const view = keyboardView(stored, null, detectedKeyboard);
  assert.equal(view.limited, true);
  assert.deepEqual(view.requested, { layout: "jis", format: "tkl" });
  assert.equal(view.geometry, VATA_KEYBOARD_GEOMETRY);
  assert.equal(view.name, "ABNT2 Full Size");
  assert.equal(geometryFor("jis", "tkl"), null);
});

test("teclas da lista de efeitos: navegação, escolha, Escape e Tab", () => {
  assert.deepEqual(catalogKey("ArrowDown", 0, 18), { type: "move", index: 1 });
  assert.deepEqual(catalogKey("ArrowDown", 18, 18), {
    type: "move",
    index: 18,
  });
  assert.deepEqual(catalogKey("ArrowUp", 0, 18), { type: "move", index: 0 });
  assert.deepEqual(catalogKey("Home", 7, 18), { type: "move", index: 0 });
  assert.deepEqual(catalogKey("End", 7, 18), { type: "move", index: 18 });
  assert.deepEqual(catalogKey("Enter", 3, 18), { type: "choose" });
  assert.deepEqual(catalogKey(" ", 3, 18), { type: "choose" });
  assert.deepEqual(catalogKey("Escape", 3, 18), { type: "close" });
  // Shift+Tab chega com a mesma `key` e segue o mesmo caminho.
  assert.deepEqual(catalogKey("Tab", 3, 18), { type: "leave" });
  assert.equal(catalogKey("a", 3, 18), null);
});

test("REF-041 · colunas de 7, limitadas ao que cabe no cartão", () => {
  for (const [count, fit, columns, rows] of [
    [4, 3, 1, 4],
    [7, 3, 1, 7],
    [8, 3, 2, 7],
    [14, 3, 2, 7],
    [15, 3, 3, 7],
    [19, 5, 3, 7],
    // Menos colunas que o necessário: as linhas crescem e a lista rola.
    [19, 2, 2, 10],
    [19, 1, 1, 19],
    [19, 0, 1, 19],
  ])
    assert.deepEqual(
      catalogGrid(count, fit),
      { columns, rows },
      `${count} efeitos, ${fit} colunas`,
    );
});

test("REF-041 · ← e → trocam de coluna", () => {
  const press = (key, active) => catalogKey(key, active, 18, 7)?.index;
  assert.equal(press("ArrowRight", 3), 10);
  assert.equal(press("ArrowLeft", 10), 3);
  assert.equal(press("ArrowRight", 13), 18, "coluna mais curta: o último");
  assert.equal(press("ArrowRight", 18), 18, "já na última coluna");
  assert.equal(press("ArrowLeft", 2), 2, "já na primeira coluna");
  assert.equal(press("ArrowDown", 6), 7, "a ordem segue pela coluna seguinte");
  assert.equal(catalogKey("ArrowRight", 1, 3), null, "uma coluna só");
});

test("a acessibilidade dos controles segue o contrato do componente", () => {
  const source = readFileSync(
    new URL("../src/features/vata/controls.tsx", import.meta.url),
    "utf8",
  );
  assert.ok(!source.includes("aria-pressed"));
  assert.ok(!source.includes("aria-description"));
  assert.ok(source.includes("aria-labelledby={`${labelId} ${valueId}`}"));
  assert.ok(source.includes("aria-labelledby={`${labelId} ${hexId}`}"));
  assert.ok(source.includes("aria-describedby={invalid ?"));
  assert.ok(source.includes("onBlur"));
});

test("o Spectrum varia do magenta ao laranja ao longo da posição", () => {
  assert.notDeepEqual(spectrumColor(0), spectrumColor(1));
  assert.deepEqual(spectrumColor(-5), spectrumColor(0));
  assert.deepEqual(spectrumColor(5), spectrumColor(1));
});

test("REF-042 · ciclo do Spectrum como no firmware 0105", () => {
  // Nível 5 grava o byte 0 (40 tiques por passo); nível 0, o byte 5 (240).
  assert.deepEqual([5, 2, 0].map(spectrumStepMs), [35.5, 142, 213]);
  assert.deepEqual([null, -1, 6].map(spectrumStepMs), [null, null, null]);
  const hex = (step) => rgbToHex(spectrumCycleColor(step));
  assert.deepEqual([0, 32, 64, 96, 128, 160, 192].map(hex), [
    "#FF0000",
    "#FFFF00",
    "#00FF00",
    "#00FFFF",
    "#0000FF",
    "#FF00FF",
    "#FF0000",
  ]);
});

test("cor: HEX aceita só seis dígitos e faz ida e volta", () => {
  assert.deepEqual(parseHex("#ff8000"), { r: 255, g: 128, b: 0 });
  assert.deepEqual(parseHex("FF8000"), { r: 255, g: 128, b: 0 });
  assert.equal(parseHex("#fff"), null);
  assert.equal(parseHex("#GG0000"), null);
  assert.equal(parseHex("#ff80001"), null);
  assert.equal(rgbToHex({ r: 255, g: 128, b: 0 }), "#FF8000");
  for (const rgb of [
    { r: 0, g: 0, b: 0 },
    { r: 12, g: 200, b: 99 },
    { r: 255, g: 255, b: 255 },
  ]) {
    assert.deepEqual(hsvToRgb(rgbToHsv(rgb)), rgb);
  }
  assert.deepEqual(hslToRgb(0, 1, 0.5), { r: 255, g: 0, b: 0 });
});

test("o matiz anterior é preservado em cores sem matiz", () => {
  assert.equal(rgbToHsv({ r: 0, g: 0, b: 0 }, 210).h, 210);
  assert.equal(rgbToHsv({ r: 128, g: 128, b: 128 }, 75).h, 75);
});

test("a geometria ABNT2 Full Size tem 107 teclas, ids únicos e moldura consistente", () => {
  assert.equal(ABNT2_FULL_SIZE.keys.length, 107);
  assert.equal(new Set(ABNT2_FULL_SIZE.keys.map(({ id }) => id)).size, 107);
  assert.equal(ABNT2_FULL_SIZE.width + 2 * ABNT2_FULL_SIZE.paddingX, 864);
  assert.equal(ABNT2_FULL_SIZE.height + 2 * ABNT2_FULL_SIZE.paddingY, 258);
  for (const key of ABNT2_FULL_SIZE.keys) {
    for (const rect of key.rects) {
      assert.ok(rect.x >= 0 && rect.x + rect.w <= ABNT2_FULL_SIZE.width);
      assert.ok(rect.y >= 0 && rect.y + rect.h <= ABNT2_FULL_SIZE.height);
    }
  }
});

test("a representação do teclado respeita preferência, detecção e padrão global", () => {
  const detected = detectedKeyboard;
  const global = {
    detectKeyboard: true,
    keyboardLayout: "abnt2",
    keyboardFormat: "full_size",
  };
  assert.deepEqual(effectiveKeyboard(undefined, null, detected), detected);
  assert.deepEqual(
    effectiveKeyboard({ mode: "global" }, global, detected),
    detected,
  );
  assert.deepEqual(
    effectiveKeyboard(
      { mode: "custom", layout: "abnt2", format: "full_size" },
      { ...global, detectKeyboard: false },
      detected,
    ),
    { layout: "abnt2", format: "full_size" },
  );
  assert.equal(keyboardName("abnt2", "full_size"), "ABNT2 Full Size");
});

test("todo par de layout e formato das opções tem desenho próprio", () => {
  const layouts = Object.keys(choices.keyboardLayout);
  const formats = Object.keys(choices.keyboardFormat);
  assert.equal(layouts.length * formats.length, KEYBOARD_GEOMETRIES.length);
  for (const layout of layouts) {
    for (const format of formats) {
      const view = keyboardView(
        { mode: "custom", layout, format },
        null,
        detectedKeyboard,
      );
      assert.equal(view.limited, false);
      assert.equal(view.geometry.layout, layout);
      assert.equal(view.geometry.format, format);
    }
  }
  assert.equal(keyboardName("ansi", "percent75"), "ANSI 75%");
});

test("o padrão global escolhido só vale com a detecção desligada", () => {
  const global = {
    detectKeyboard: true,
    keyboardLayout: "ansi",
    keyboardFormat: "tkl",
  };
  assert.equal(
    keyboardView(undefined, global, detectedKeyboard).name,
    "ABNT2 Full Size",
  );
  assert.equal(
    keyboardView(
      undefined,
      { ...global, detectKeyboard: false },
      detectedKeyboard,
    ).name,
    "ANSI TKL",
  );
});

test("os controles de demonstração só existem no inventário simulado", () => {
  assert.equal(isDemoInventory({ source: "simulation" }), true);
  assert.equal(isDemoInventory({ source: "system" }), false);
  assert.equal(isDemoInventory({ source: "" }), false);
  assert.equal(isDemoInventory(null), false);
  assert.equal(isDemoInventory(undefined), false);
});

test("a prévia mantém neutros o branco e o cinza e reforça só as cores", () => {
  const neutral = (hex) => {
    const value = parseHex(hex);
    return value.r === value.g && value.g === value.b;
  };
  for (const hex of ["#FFFFFF", "#808080", "#000000"]) {
    for (const theme of ["dark", "light"]) {
      const tones = emissionTones(parseHex(hex), theme);
      assert.ok(
        neutral(tones.legend),
        `${hex} ${theme} legenda ${tones.legend}`,
      );
      assert.ok(neutral(tones.glow), `${hex} ${theme} halo ${tones.glow}`);
    }
  }
  const red = emissionTones(parseHex("#FF0000"), "dark");
  assert.equal(red.glow, "#FF3D3D");
  const blue = emissionTones(parseHex("#0000FF"), "dark");
  assert.ok(parseHex(blue.glow).b > parseHex(blue.glow).r);
});
