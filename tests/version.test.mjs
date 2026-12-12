import { test } from "node:test";
import assert from "node:assert/strict";
import { tagFrom, versionProblems } from "../scripts/version-check.mjs";
import { buildVersionText } from "../src/lib/build-info.ts";

const manifests = (version = "0.1.0", overrides = {}) => ({
  "Cargo.toml": `[workspace]\nmembers = []\n\n[workspace.package]\nversion = "${version}"\nedition = "2024"\n\n[workspace.dependencies]\nserde = "1"\n`,
  "Cargo.lock": `[[package]]\nname = "alloy-core"\nversion = "${version}"\n\n[[package]]\nname = "alloy-engine"\nversion = "${version}"\n\n[[package]]\nname = "alloy-hid-helper"\nversion = "${version}"\n`,
  "package.json": JSON.stringify({ version }),
  "package-lock.json": JSON.stringify({
    version,
    packages: { "": { version } },
  }),
  "src-tauri/tauri.conf.json": JSON.stringify({ version }),
  ...overrides,
});

const check = (files, tag) =>
  versionProblems(
    (file) => files[file],
    (file) => file in files,
    tag,
  );

test("consistent manifests pass outside a tag", () => {
  assert.deepEqual(check(manifests()), { version: "0.1.0", problems: [] });
});

test("one diverging manifest fails the check", () => {
  for (const [file, content] of Object.entries({
    "package.json": JSON.stringify({ version: "0.1.1" }),
    "src-tauri/tauri.conf.json": JSON.stringify({ version: "0.2.0" }),
    "packaging/arch/PKGBUILD": "pkgname=alloy-engine\npkgver=0.0.9\n",
  })) {
    const { problems } = check(manifests("0.1.0", { [file]: content }));
    assert.equal(problems.length, 1, file);
    assert.match(problems[0], /Versões divergentes/);
  }
});

test("a missing or non-SemVer version fails", () => {
  assert.match(
    check(manifests("0.1.0", { "package.json": "{}" })).problems[0],
    /package.json: versão ausente/,
  );
  assert.match(check(manifests("0.1")).problems[0], /MAJOR.MINOR.PATCH/);
});

test("a tag must match the version and have a changelog section", () => {
  const changelog = "# Changelog\n\n## [0.1.0] - 2026-12-10\n";
  const released = manifests("0.1.0", { "CHANGELOG.md": changelog });
  assert.deepEqual(check(released, "v0.1.0").problems, []);
  assert.match(check(released, "v0.1.1").problems[0], /não corresponde/);
  assert.match(
    check(manifests(), "v0.1.0").problems[0],
    /CHANGELOG.md sem a seção/,
  );
});

test("the tag comes from the argument or from a GitHub tag build", () => {
  assert.equal(tagFrom(["--tag", "v0.1.0"], {}), "v0.1.0");
  assert.equal(
    tagFrom([], { GITHUB_REF_TYPE: "tag", GITHUB_REF_NAME: "v0.2.0" }),
    "v0.2.0",
  );
  assert.equal(
    tagFrom([], { GITHUB_REF_TYPE: "branch", GITHUB_REF_NAME: "main" }),
    undefined,
  );
});

test("Sobre shows version and commit, plus the channel outside Stable", () => {
  const t = (label) => label;
  const build = { version: "0.1.0", commit: "cd816a4" };
  assert.equal(buildVersionText(build, "stable", t), "0.1.0 · cd816a4");
  assert.equal(
    buildVersionText(build, "development", t),
    "0.1.0 · cd816a4 · Dev",
  );
  assert.equal(
    buildVersionText(build, "unavailable", t),
    "0.1.0 · cd816a4 · Canal não identificado",
  );
  assert.equal(
    buildVersionText({ version: "0.1.0", commit: null }, "stable", t),
    "0.1.0 · Commit não identificado",
  );
  assert.equal(buildVersionText(undefined, "stable", t), "—");
});
