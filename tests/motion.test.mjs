// REF-070: guarda de docs/ANIMACOES.md. Uma animação escrita fora do bloco
// `data-motion="on"` escaparia da opção "Animações da interface".
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

const root = new URL("../src/", import.meta.url);
const files = readdirSync(root, { recursive: true }).map(String);
const read = (file) => readFileSync(new URL(file, root), "utf8");
const withoutComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, "");
const moving = /(?:^|[\s;{])(?:transition|animation)(?:-[a-z]+)?\s*:/;

test("every CSS transition and animation lives in motion.css", () => {
  for (const file of files.filter((name) => name.endsWith(".css"))) {
    if (file.endsWith("motion.css")) continue;
    const css = withoutComments(read(file));
    assert.doesNotMatch(css, moving, file);
    assert.doesNotMatch(css, /@keyframes/, file);
  }
});

test("motion.css only moves things while animations are on", () => {
  const css = withoutComments(read("styles/motion.css"));
  const start = css.indexOf(':root[data-motion="on"] {');
  assert.ok(start > 0);
  let depth = 0;
  let end = css.indexOf("{", start);
  do {
    if (css[end] === "{") depth += 1;
    if (css[end] === "}") depth -= 1;
    end += 1;
  } while (depth > 0);
  assert.match(css.slice(start, end), moving);
  assert.doesNotMatch(css.slice(0, start) + css.slice(end), moving);
});

test("components do not animate outside motion.ts and motion.css", () => {
  for (const file of files.filter((name) => /\.tsx?$/.test(name))) {
    if (file.endsWith("motion.ts")) continue;
    const code = read(file);
    assert.doesNotMatch(code, /\.animate\(/, file);
    assert.doesNotMatch(code, /["\s](?:animate|transition)-[a-z]+["\s]/, file);
  }
});

test("menus and lists enter and leave like the others", () => {
  for (const file of files.filter((name) => name.endsWith(".tsx"))) {
    const code = read(file);
    if (code.includes("<Popover.Content"))
      assert.match(code, /useLeaveRef/, file);
    // Diálogos usam SettingsDialog, que já traz a entrada e a saída.
    if (code.includes("<dialog\n") || code.includes("<dialog "))
      assert.ok(file.endsWith("settings/controls.tsx"), file);
  }
});
