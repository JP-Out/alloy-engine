// Seleciona o canal dos comandos da CLI do Tauri (06.6.1).
//
// `tauri dev` abre o canal Development por padrão; `tauri build` gera a Stable.
// `--channel dev|stable` escolhe explicitamente. Cada canal tem seu diretório
// de saída, em execuções e builds: a Stable usa a base (`CARGO_TARGET_DIR` ou
// `target/`) e o Dev usa `<base>/channel-dev`. Assim nenhum binário de um canal
// sobrescreve o do outro.
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const root = ROOT;
export const DEV_CONFIG = "src-tauri/tauri.dev.conf.json";
const DEV_SUBDIR = "channel-dev";
export const DEV_TARGET = path.join(root, "target", DEV_SUBDIR);

/** Output directory of each channel, from the environment base if any. */
export function targetDirs(env = {}) {
  const base = env.CARGO_TARGET_DIR
    ? path.resolve(root, env.CARGO_TARGET_DIR)
    : path.join(root, "target");
  return { stable: base, dev: path.join(base, DEV_SUBDIR) };
}
const CHANNEL_COMMANDS = new Set(["dev", "build"]);

export function plan(argv, env = {}) {
  const args = [...argv];
  let channel;
  const index = args.indexOf("--channel");
  if (index !== -1) {
    channel = args[index + 1];
    args.splice(index, 2);
  }
  const command = args[0];
  if (channel !== undefined && !CHANNEL_COMMANDS.has(command)) {
    throw new Error("--channel vale apenas para `dev` e `build`");
  }
  channel ??= command === "dev" ? "dev" : "stable";
  if (channel !== "dev" && channel !== "stable") {
    throw new Error("--channel aceita `dev` ou `stable`");
  }
  // O canal vem só da configuração; outra sobreposição misturaria identidades.
  if (args.some((arg) => /^(-c|--config)(=|$)/.test(arg))) {
    throw new Error("use --channel em vez de --config");
  }
  const nextEnv = { ...env };
  if (CHANNEL_COMMANDS.has(command)) {
    const dirs = targetDirs(env);
    // A base already inside a Dev directory would put Stable over Dev.
    if (dirs.stable.split(path.sep).includes(DEV_SUBDIR)) {
      throw new Error(`CARGO_TARGET_DIR não pode apontar para ${DEV_SUBDIR}`);
    }
    nextEnv.CARGO_TARGET_DIR = channel === "dev" ? dirs.dev : dirs.stable;
    if (channel === "dev") args.splice(1, 0, "--config", DEV_CONFIG);
  }
  return { args, env: nextEnv, channel };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  let planned;
  try {
    planned = plan(process.argv.slice(2), process.env);
  } catch (error) {
    console.error(`tauri: ${error.message}`);
    process.exit(2);
  }
  const result = spawnSync("tauri", planned.args, {
    cwd: root,
    env: planned.env,
    stdio: "inherit",
  });
  if (result.error) {
    console.error(`tauri: ${result.error.message}`);
    process.exit(1);
  }
  process.exit(result.status ?? 1);
}
