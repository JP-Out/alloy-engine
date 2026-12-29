// Reúne as licenças das bibliotecas que entram no Alloy em
// THIRD_PARTY_LICENSES.txt: dependências npm de produção e crates Rust ligados
// aos binários Linux. Exige `npm ci` e os crates baixados (`cargo fetch`).
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const cargo = (...args) =>
  execFileSync("cargo", args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1 << 28,
  });

function npmPackages() {
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json")));
  return Object.entries(lock.packages)
    .filter(([path, entry]) => path && !entry.dev && !entry.optional)
    .map(([path, entry]) => ({
      name: path.split("node_modules/").pop(),
      version: entry.version,
      license: entry.license,
      directory: join(root, path),
    }));
}

function crates() {
  const target = "x86_64-unknown-linux-gnu";
  const linked = new Set(
    cargo(
      ...["tree", "--locked", "-p", "alloy-engine", "-p", "alloy-hid-helper"],
      ...["-e", "normal", "--target", target, "--prefix", "none"],
      ...["--format", "{p}"],
    )
      .split("\n")
      .map((line) => line.split(" ").slice(0, 2).join(" ")),
  );
  const metadata = JSON.parse(
    cargo(
      ...["metadata", "--locked", "--format-version", "1"],
      ...["--filter-platform", target],
    ),
  );
  return metadata.packages
    .filter(
      (item) => item.source && linked.has(`${item.name} v${item.version}`),
    )
    .map((item) => ({
      name: item.name,
      version: item.version,
      license: item.license ?? item.license_file,
      directory: dirname(item.manifest_path),
    }));
}

const isLicense = (name) =>
  /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(name);
const texts = new Map();
const missing = [];
const list = [...npmPackages(), ...crates()].sort((a, b) =>
  a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : 1,
);
for (const item of list) {
  if (!existsSync(item.directory))
    throw new Error(`Dependência ausente: ${item.name}`);
  const label = `${item.name} ${item.version}`;
  const files = readdirSync(item.directory, { withFileTypes: true })
    .filter((entry) => entry.isFile() && isLicense(entry.name))
    .map((entry) => entry.name)
    .sort();
  if (!files.length) missing.push(`${label} (${item.license})`);
  for (const file of files) {
    const text = readFileSync(join(item.directory, file), "utf8")
      .replace(/\r\n/g, "\n")
      .trim();
    texts.set(text, [...(texts.get(text) ?? []), label]);
  }
}

const rule = "=".repeat(78);
const output = [
  "Bibliotecas de terceiros usadas pelo Alloy Engine",
  "Gerado por `npm run licenses:generate`. Não editar à mão.",
  "",
  ...list.map((item) => `${item.name} ${item.version} · ${item.license}`),
  "",
  "Sem arquivo de licença no pacote publicado; vale a licença declarada:",
  ...missing,
  ...[...texts].flatMap(([text, users]) => [
    "",
    rule,
    [...new Set(users)].join(", "),
    rule,
    "",
    text,
  ]),
  "",
].join("\n");
writeFileSync(join(root, "THIRD_PARTY_LICENSES.txt"), output);
console.log(
  `${list.length} bibliotecas, ${texts.size} textos, ${missing.length} sem arquivo`,
);
