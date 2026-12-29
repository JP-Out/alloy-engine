import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  existsSync,
  globSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const recipe = readFileSync("packaging/arch/PKGBUILD", "utf8");
const packaged = recipe.slice(recipe.indexOf("\npackage() {"));

test("the package installs every udev rule of the repository", () => {
  const rules = globSync("packaging/**/*.rules");
  assert.equal(rules.length, 3);
  for (const rule of rules) assert.ok(packaged.includes(` ${rule} `), rule);
});

test("every file the package takes from the repository exists", () => {
  const files = packaged.match(/(?:packaging\/[\w./-]+|\b[A-Z_\d]+\.md)\b/g);
  assert.ok(files.includes("LOGITECH_DEX.md"));
  for (const file of files) assert.ok(existsSync(file), file);
});

test("the DEX rule covers only the nodes the application opens", () => {
  const rule = readFileSync(
    "packaging/logitech-dex/72-alloy-engine-dex.rules",
    "utf8",
  );
  const granted = [
    ...rule.matchAll(
      /ID_MODEL_ID\}=="(\w+)", ENV\{ID_REVISION\}=="(\w+)", TAG\+="uaccess"/g,
    ),
  ].map(([, product, bcd]) => [product, bcd]);
  const source = readFileSync(
    "src-tauri/src/platform/linux/discovery/dex.rs",
    "utf8",
  );
  const opened = [
    ...source.matchAll(/product: "(\w+)",\s+bcd: "(\w+)",\s+interface: "02"/g),
  ].map(([, product, bcd]) => [product, bcd]);
  assert.deepEqual(granted, opened);
  assert.equal(rule.match(/^[^#].*uaccess/gm).length, 2);
});

test("the local repository refuses a package with the wrong hash", () => {
  const dir = mkdtempSync(join(tmpdir(), "alloy-repo-"));
  try {
    const name = "alloy-engine-9.9.9-1-x86_64.pkg.tar.zst";
    writeFileSync(join(dir, name), "changed");
    writeFileSync(join(dir, "SHA256SUMS"), `${"0".repeat(64)}  ${name}\n`);
    // A recusa vem antes do sudo: este só deixa uma marca.
    writeFileSync(join(dir, "sudo"), `#!/bin/sh\ntouch "${dir}/root"\n`, {
      mode: 0o755,
    });
    // O script recusa o root, e o CI ou um contêiner pode ser root.
    const script = readFileSync("packaging/arch/repositorio.sh", "utf8");
    const copy = join(dir, "repositorio.sh");
    writeFileSync(copy, script.replace("((EUID != 0)) ||", "true ||"));
    const run = spawnSync("bash", [copy, "atualizar", "--de", dir], {
      encoding: "utf8",
      env: { ...process.env, PATH: `${dir}:${process.env.PATH}` },
    });
    assert.equal(run.status, 1);
    assert.match(run.stderr, /SHA256 .* não confere/);
    assert.equal(existsSync(join(dir, "root")), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
