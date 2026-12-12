// Abre a branch atual no canal Dev, em demonstração, com perfil descartável.
//
//   npm run preview               compila e abre o checkout atual
//   npm run preview -- --fresh    apaga o perfil de preview (e só ele) antes
//   npm run preview -- --no-build reaproveita o binário, se ele for deste estado
//                                 e o mesmo executável registrado (hash)
//
// Não altera o checkout, não troca de branch e preserva arquivos locais e não
// rastreados. Para ver outro PR, use um worktree próprio (veja a mensagem de
// `npm run preview -- <PR>`). A simulação é fixa em `present`: toda variável
// `ALLOY_*` herdada é removida antes de abrir o aplicativo, de modo que nenhuma
// habilitação física (leitura HID, escrita, medidor) chegue ao preview. Nada é
// enviado ao hardware.
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { ROOT, targetDirs } from "./tauri.mjs";

export const PROFILE_NAME = "alloy-engine-preview";
export const PROFILE_MARKER = ".alloy-engine-preview-profile";
export const STAMP_NAME = "preview-build.json";

/** Perfil do preview: sempre `<cache>/alloy-engine-preview`, nunca outro caminho. */
export function profileDir(env = process.env, home = os.homedir()) {
  const configured = env.XDG_CACHE_HOME;
  const cache =
    configured && path.isAbsolute(configured)
      ? configured
      : path.join(home, ".cache");
  return path.join(path.resolve(cache), PROFILE_NAME);
}

/**
 * Só apaga um diretório que seja o perfil do preview, não seja um link e
 * tenha sido criado por este script (marcador). Qualquer dúvida recusa.
 */
export function safeToRemove(profile) {
  return profileStatus(profile) === "owned";
}

/**
 * Classifica o caminho do perfil: `absent` (pode ser criado), `owned` (criado
 * por este script, com marcador) ou `foreign` (existe e não é nosso: diretório
 * preexistente sem marcador, arquivo, link ou nome inesperado).
 */
export function profileStatus(profile) {
  if (path.basename(profile) !== PROFILE_NAME) return "foreign";
  let info;
  try {
    info = lstatSync(profile);
  } catch (error) {
    return error.code === "ENOENT" ? "absent" : "foreign";
  }
  if (info.isSymbolicLink() || !info.isDirectory()) return "foreign";
  try {
    const marker = lstatSync(path.join(profile, PROFILE_MARKER));
    return marker.isFile() ? "owned" : "foreign";
  } catch {
    return "foreign";
  }
}

/** SHA-256 do conteúdo do executável. */
export function hashFile(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

/** Ambiente do aplicativo: sem `ALLOY_*` herdado e com a simulação fixa. */
export function previewEnv(base, xdg) {
  const kept = Object.fromEntries(
    Object.entries(base).filter(([name]) => !name.startsWith("ALLOY_")),
  );
  return { ...kept, ...xdg, ALLOY_SIMULATION_SCENARIO: "present" };
}

/** Identifica o estado compilado: commit, diff dos rastreados e se havia alterações. */
export function stateId(head, diff) {
  const digest = createHash("sha256").update(diff).digest("hex").slice(0, 16);
  return { head, diff: digest, dirty: diff.length > 0 };
}

/**
 * O binário só vale se foi compilado exatamente deste estado e se o executável
 * atual é o mesmo que foi registrado (hash), não outro build no mesmo caminho.
 */
export function stampMatches(stamp, state, binaryHash) {
  return (
    !!stamp &&
    typeof stamp.binary === "string" &&
    stamp.binary.length > 0 &&
    stamp.binary === binaryHash &&
    stamp.head === state.head &&
    stamp.diff === state.diff &&
    stamp.dirty === state.dirty
  );
}

function run(command, argv, options = {}) {
  return spawnSync(command, argv, {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    ...options,
  });
}

function git(...argv) {
  const result = run("git", argv);
  return result.status === 0 ? result.stdout.trim() : "";
}

function main(args) {
  const fresh = args.includes("--fresh");
  const build = !args.includes("--no-build");
  const pr = args.find((arg) => /^\d+$/.test(arg));
  const unknown = args.filter(
    (arg) => !["--fresh", "--no-build"].includes(arg) && arg !== pr,
  );
  if (unknown.length > 0) {
    console.error(`Argumento desconhecido: ${unknown.join(" ")}`);
    process.exit(2);
  }
  if (pr) {
    console.error(
      `Este comando não troca o checkout. Para ver o PR #${pr}, crie um worktree próprio:\n` +
        `  git fetch origin pull/${pr}/head:pr-${pr}\n` +
        `  git worktree add ../alloy-engine-pr-${pr} pr-${pr}\n` +
        `  cd ../alloy-engine-pr-${pr} && npm ci && npm run preview\n` +
        "(ou faça o checkout você mesmo e rode `npm run preview` nele).",
    );
    process.exit(2);
  }

  const head = git("rev-parse", "HEAD");
  const diff = git("diff", "HEAD");
  const state = stateId(head, diff);
  console.log(`\nBranch: ${git("rev-parse", "--abbrev-ref", "HEAD")}`);
  console.log(
    git("log", "-1", "--stat", "--format=Último commit: %h %s (%cr)"),
  );
  if (state.dirty) {
    console.log(
      "\nHá alterações rastreadas não commitadas: o preview as inclui e não corresponde a um commit.",
    );
  }
  const base = ["origin/main", "main"].find((ref) =>
    git("rev-parse", "--verify", "--quiet", ref),
  );
  if (base) {
    const summary = git("diff", "--stat", `${base}...HEAD`).split("\n").at(-1);
    console.log(`\nA branch muda, em relação a ${base}:\n${summary}\n`);
  }

  const dirs = targetDirs(process.env);
  const binary = path.join(dirs.dev, "release", "alloy-engine");
  const stampPath = path.join(dirs.dev, STAMP_NAME);

  const missing = () => {
    console.error(
      `Binário Dev não encontrado: ${binary}\nRode sem --no-build.`,
    );
    process.exit(1);
  };
  if (build) {
    const compiled = run(
      process.execPath,
      ["scripts/tauri.mjs", "build", "--channel", "dev", "--no-bundle"],
      { stdio: "inherit" },
    );
    if (compiled.status !== 0) process.exit(compiled.status ?? 1);
    if (!existsSync(binary)) missing();
    writeFileSync(
      stampPath,
      JSON.stringify({
        ...state,
        binary: hashFile(binary),
        builtAt: new Date().toISOString(),
      }),
    );
  } else {
    if (!existsSync(binary)) missing();
    const stamp = (() => {
      try {
        return JSON.parse(readFileSync(stampPath, "utf8"));
      } catch {
        return null;
      }
    })();
    if (!stampMatches(stamp, state, hashFile(binary))) {
      console.error(
        stamp
          ? `O binário Dev não corresponde ao registro de compilação (${String(stamp.head).slice(0, 7)}${stamp.dirty ? " com alterações" : ""}, ${stamp.builtAt}): estado ou executável diferentes. Rode sem --no-build.`
          : "Não há registro de uma compilação deste estado. Rode sem --no-build.",
      );
      process.exit(1);
    }
    console.log(`Binário Dev compilado em ${stamp.builtAt} deste estado.`);
  }

  const profile = profileDir();
  const status = profileStatus(profile);
  if (status === "foreign") {
    console.error(
      `Recusado: ${profile} já existe e não é um perfil de preview criado por este script (sem marcador). Nada foi adotado nem apagado; mova ou remova esse caminho manualmente.`,
    );
    process.exit(1);
  }
  if (fresh && status === "owned") {
    rmSync(profile, { recursive: true, force: true });
  }
  mkdirSync(profile, { recursive: true });
  writeFileSync(path.join(profile, PROFILE_MARKER), "perfil descartável\n");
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
    env: previewEnv(process.env, xdg),
  });
  for (const signal of ["SIGINT", "SIGTERM"]) {
    process.on(signal, () => app.kill(signal));
  }
  app.on("exit", (code) => process.exit(code ?? 0));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2));
}
