// Abre o último estado da branch no canal Dev, em demonstração.
//
//   npm run preview                 branch atual
//   npm run preview -- 17           faz checkout do PR #17 (árvore limpa) e abre
//   npm run preview -- --fresh      apaga o perfil de preview antes de abrir
//   npm run preview -- --no-build   reaproveita o último binário Dev
//
// Mostra o último commit e o que a branch muda em relação à `main`, compila o
// canal Dev e abre o aplicativo com `ALLOY_SIMULATION_SCENARIO=present` e um
// perfil XDG descartável. Não toca o canal Stable nem os dados reais do Dev, e
// não envia nada ao hardware: a simulação é restrita ao canal Dev.
import { spawnSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ROOT, targetDirs } from "./tauri.mjs";

const args = process.argv.slice(2);
const fresh = args.includes("--fresh");
const build = !args.includes("--no-build");
const pr = args.find((arg) => /^\d+$/.test(arg));

function run(command, argv, options = {}) {
  return spawnSync(command, argv, { cwd: ROOT, encoding: "utf8", ...options });
}

function git(...argv) {
  const result = run("git", argv);
  return result.status === 0 ? result.stdout.trim() : "";
}

if (pr) {
  const dirty = git("status", "--porcelain", "--untracked-files=no");
  if (dirty) {
    console.error(
      "Há alterações não commitadas. Commite ou descarte antes de trocar de PR.",
    );
    process.exit(1);
  }
  const checkout = run("gh", ["pr", "checkout", pr], { stdio: "inherit" });
  if (checkout.status !== 0) process.exit(checkout.status ?? 1);
}

console.log(`\nBranch: ${git("rev-parse", "--abbrev-ref", "HEAD")}`);
console.log(git("log", "-1", "--stat", "--format=Último commit: %h %s (%cr)"));
const base = ["origin/main", "main"].find((ref) =>
  git("rev-parse", "--verify", "--quiet", ref),
);
if (base) {
  const summary = git("diff", "--stat", `${base}...HEAD`).split("\n").at(-1);
  console.log(`\nA branch muda, em relação a ${base}:\n${summary}\n`);
}

if (build) {
  const compiled = run(
    process.execPath,
    ["scripts/tauri.mjs", "build", "--channel", "dev", "--no-bundle"],
    { stdio: "inherit" },
  );
  if (compiled.status !== 0) process.exit(compiled.status ?? 1);
}

const binary = path.join(
  targetDirs(process.env).dev,
  "release",
  "alloy-engine",
);
if (!existsSync(binary)) {
  console.error(`Binário Dev não encontrado: ${binary}\nRode sem --no-build.`);
  process.exit(1);
}

const cache = process.env.XDG_CACHE_HOME ?? path.join(os.homedir(), ".cache");
const profile = path.join(cache, "alloy-engine-preview");
if (fresh) rmSync(profile, { recursive: true, force: true });
const xdg = Object.fromEntries(
  ["data", "config", "cache", "state"].map((kind) => [
    `XDG_${kind.toUpperCase()}_HOME`,
    path.join(profile, kind),
  ]),
);
for (const dir of Object.values(xdg)) mkdirSync(dir, { recursive: true });

console.log(`Abrindo o canal Dev em demonstração. Perfil: ${profile}`);
console.log("Feche a janela ou use Ctrl+C para encerrar.\n");
const app = spawn(binary, [], {
  stdio: "inherit",
  env: {
    ...process.env,
    ...xdg,
    ALLOY_SIMULATION_SCENARIO:
      process.env.ALLOY_SIMULATION_SCENARIO ?? "present",
  },
});
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => app.kill(signal));
}
app.on("exit", (code) => process.exit(code ?? 0));
