// Seleciona o canal dos comandos da CLI do Tauri (06.6.1).
//
// `tauri dev` abre o canal Development por padrão; `tauri build` gera a Stable.
// `--channel dev|stable` escolhe explicitamente. O build Dev usa outro
// diretório de saída para nunca sobrescrever `target/release/alloy-engine`.
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
export const DEV_CONFIG = "src-tauri/tauri.dev.conf.json";
export const DEV_TARGET = path.join(root, "target", "channel-dev");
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
  if (channel === "dev" && CHANNEL_COMMANDS.has(command)) {
    args.splice(1, 0, "--config", DEV_CONFIG);
    if (command === "build") nextEnv.CARGO_TARGET_DIR = DEV_TARGET;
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
