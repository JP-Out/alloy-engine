// REF-087: os painéis ficam no centro da janela, com e sem barra de rolagem. As
// margens saem dos valores que estão no CSS; a medida na tela é a do WebKitGTK,
// em TESTING.md.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = [
  "styles/alloy.css",
  "features/home/home.css",
  "features/settings/settings.css",
]
  .map((path) =>
    readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8"),
  )
  .join("\n")
  .replace(/\/\*[\s\S]*?\*\//g, "");
// Só as regras de fora dos blocos @media, @layer e afins.
const base = css.replace(/^@[^\n]*\{\n[\s\S]*?^\}/gm, "");

/** Declarações de um seletor, na ordem do arquivo: a última vale. */
function rule(selector) {
  const found = {};
  for (const [, selectors, body] of base.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!selectors.split(",").some((item) => item.trim() === selector))
      continue;
    for (const line of body.split(";")) {
      const at = line.indexOf(":");
      if (at > 0) found[line.slice(0, at).trim()] = line.slice(at + 1).trim();
    }
  }
  return found;
}

/** Calcula uma medida do CSS em pixels. */
function px(value, { vw, percent, vars = {} }) {
  assert.ok(value, "medida ausente no CSS");
  const source = value
    .replace(/var\((--[\w-]+)\)/g, (_, name) => `(${vars[name]})`)
    .replace(/([\d.]+)px/g, "$1")
    .replace(/([\d.]+)vw/g, (_, n) => `(${(n * vw) / 100})`)
    .replace(/([\d.]+)%/g, (_, n) => `(${(n * percent) / 100})`)
    .replace(/\bcalc\(/g, "(");
  assert.match(source, /^(?:[\d\s.,()+*/-]|clamp|max|min)+$/, value);
  const clamp = (low, wanted, high) => Math.max(low, Math.min(wanted, high));
  return Function(
    "clamp",
    "max",
    "min",
    `return ${source}`,
  )(clamp, Math.max, Math.min);
}

/** A barra clássica do WebKitGTK ocupa 21 px; a sobreposta, nenhum. */
function gutters(selector, bar) {
  if (!bar) return [0, 0];
  const both = rule(selector)["scrollbar-gutter"] === "stable both-edges";
  return [both ? bar : 0, bar];
}

function settings(width, bar) {
  const page = rule(".settings-page");
  const layout = rule(".settings-layout");
  const [start, end] = gutters(".settings-page", bar);
  const scope = { vw: width, percent: width };
  const vars = { "--settings-pad": px(page["--settings-pad"], scope) };
  const pad = px(page["padding-inline"], { ...scope, vars });
  const room = width - start - end - 2 * pad;
  const outer = Math.min(room, px(layout["max-inline-size"], scope));
  const free = (room - outer) / 2;
  const balance = px(layout["padding-inline-end"], { ...scope, percent: room });
  const body = rule(".settings-body");
  const list = parseFloat(body["grid-template-columns"]) + parseFloat(body.gap);
  return {
    // Da lista e dos painéis até as bordas: o recuo final é vazio visível.
    whole: [start + pad + free, end + pad + free + balance],
    panels: [start + pad + free + list, end + pad + free + balance],
    size: outer - list - balance,
  };
}

function device(width, bar, max) {
  const scroll = rule(".device-scroll");
  const side = parseFloat(rule(".device-sidebar")["inline-size"]);
  const [start, end] = gutters(".device-scroll", bar);
  const scope = { vw: width, percent: width };
  // `padding: <cima> <lados> <baixo>`: os espaços dentro dos parênteses não separam.
  const [, sides] = scroll.padding.match(/(?:[^\s(]|\([^)]*\))+/g);
  const left = side + start + px(sides, scope);
  const right = end + px(scroll["padding-inline-end"], scope);
  const free = Math.max(0, width - left - right - max) / 2;
  return [left + free, right + free];
}

const equal = ([left, right], message) =>
  assert.ok(Math.abs(left - right) < 0.01, `${message}: ${left} e ${right}`);

for (const bar of [0, 21]) {
  const name = bar ? "com a barra clássica" : "sem barra que ocupe largura";

  test(`REF-087: painéis das Configurações no centro, ${name}`, () => {
    for (let width = 1184 + 2 * bar; width <= 3840; width += 8) {
      const { panels, size } = settings(width, bar);
      equal(panels, `${width} px`);
      assert.ok(size >= 640 && size <= 800, `${width} px: painel de ${size}`);
    }
  });

  test(`REF-087: Configurações com margens iguais até 936 px, ${name}`, () => {
    for (let width = 360; width <= 936 + 2 * bar; width += 4) {
      const { whole } = settings(width, bar);
      equal(whole, `${width} px`);
      assert.ok(whole[1] >= 21, "a barra sobreposta não toca os cards");
    }
  });

  test(`REF-087: entre 937 e 1184 px os painéis vão até o centro, ${name}`, () => {
    // A margem de 3vw conta a barra clássica: com ela, começa em 981 px.
    let last = 0;
    for (let width = bar ? 981 : 937; width < 1184 + 2 * bar; width += 1) {
      const { whole, panels, size } = settings(width, bar);
      assert.ok(whole[1] > whole[0], `${width} px: vazio à direita`);
      assert.ok(panels[1] < panels[0], `${width} px: não passa do centro`);
      assert.ok(whole[1] >= last, `${width} px: o vazio só cresce`);
      assert.ok(Math.abs(size - 640) < 0.01, `${width} px: painel de ${size}`);
      last = whole[1];
    }
  });

  test(`REF-087: telas dos aparelhos no centro da janela, ${name}`, () => {
    // 1040 px no Equalizador e 1280 px nas outras telas.
    for (const max of [1040, 1280])
      for (let width = 1104; width <= 3840; width += 8)
        equal(device(width, bar, max), `${width} px, até ${max}`);
  });
}

test("REF-087: a Home reserva os dois lados da barra", () => {
  assert.equal(rule(".home-scroll")["scrollbar-gutter"], "stable both-edges");
});
