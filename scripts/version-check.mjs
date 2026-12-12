#!/usr/bin/env node
// Checks that every manifest declares the same version (RELEASE_POLICY §6)
// and, for a tag, that the tag is `v<version>` with a changelog section.
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));

const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

/** Every declaration of the application version, by source. */
export function declaredVersions(read, exists) {
  const found = [];
  const cargo = read("Cargo.toml");
  const section = cargo.split(/^\[workspace\.package\]$/m)[1]?.split(/^\[/m)[0];
  found.push([
    "Cargo.toml [workspace.package]",
    section?.match(/^version\s*=\s*"([^"]*)"/m)?.[1],
  ]);
  const lock = read("Cargo.lock");
  for (const crate of ["alloy-core", "alloy-engine", "alloy-hid-helper"]) {
    const pattern = new RegExp(`name = "${crate}"\\nversion = "([^"]*)"`);
    found.push([`Cargo.lock ${crate}`, lock.match(pattern)?.[1]]);
  }
  found.push(["package.json", JSON.parse(read("package.json")).version]);
  const npmLock = JSON.parse(read("package-lock.json"));
  found.push(["package-lock.json", npmLock.version]);
  found.push([
    'package-lock.json packages[""]',
    npmLock.packages?.[""]?.version,
  ]);
  found.push([
    "src-tauri/tauri.conf.json",
    JSON.parse(read("src-tauri/tauri.conf.json")).version,
  ]);
  const pkgbuild = "packaging/arch/PKGBUILD";
  if (exists(pkgbuild)) {
    found.push([pkgbuild, read(pkgbuild).match(/^pkgver=(\S+)$/m)?.[1]]);
  }
  return found;
}

/** Problems found, empty when the version is consistent. */
export function versionProblems(read, exists, tag) {
  const declared = declaredVersions(read, exists);
  const problems = declared
    .filter(([, version]) => typeof version !== "string")
    .map(([source]) => `${source}: versão ausente`);
  const versions = new Set(declared.map(([, version]) => version));
  const [source, expected] = declared[0];
  if (versions.size > 1) {
    problems.push(
      `Versões divergentes: ${declared.map(([source, value]) => `${source}=${value}`).join(", ")}`,
    );
  } else if (typeof expected === "string" && !SEMVER.test(expected)) {
    problems.push(`${source}: "${expected}" não segue MAJOR.MINOR.PATCH`);
  }
  if (tag !== undefined) {
    if (tag !== `v${expected}`) {
      problems.push(`A tag ${tag} não corresponde à versão ${expected}`);
    }
    const changelog = exists("CHANGELOG.md") ? read("CHANGELOG.md") : "";
    if (!changelog.includes(`\n## [${expected}]`)) {
      problems.push(`CHANGELOG.md sem a seção ## [${expected}]`);
    }
  }
  return { version: expected, problems };
}

/** `--tag vX.Y.Z`, or the tag GitHub Actions is building. */
export function tagFrom(argv, env) {
  const index = argv.indexOf("--tag");
  if (index !== -1) return argv[index + 1] ?? "";
  return env.GITHUB_REF_TYPE === "tag" ? env.GITHUB_REF_NAME : undefined;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const read = (file) => readFileSync(path.join(ROOT, file), "utf8");
  const exists = (file) => existsSync(path.join(ROOT, file));
  const tag = tagFrom(process.argv.slice(2), process.env);
  const { version, problems } = versionProblems(read, exists, tag);
  if (problems.length > 0) {
    for (const problem of problems) console.error(problem);
    process.exit(1);
  }
  console.log(
    `Versão ${version} consistente${tag ? ` com a tag ${tag}` : ""}.`,
  );
}
