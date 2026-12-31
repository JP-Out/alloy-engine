// REF-089: o lançador e os scripts da instalação sem gerenciador de pacotes,
// com versões falsas numa pasta temporária. Nada toca a casa de quem roda.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { check } from "../packaging/appimage/conferir-assinatura.mjs";

const source = new URL("../packaging/appimage/", import.meta.url).pathname;
const read = (file) => readFileSync(file, "utf8").trim();

function home(t) {
  const directory = mkdtempSync(path.join(tmpdir(), "alloy-instalacao-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const share = path.join(directory, ".local/share");
  const root = path.join(share, "alloy-engine");
  const data = path.join(share, "com.alloyengine.desktop");
  mkdirSync(path.join(root, "versions"), { recursive: true });
  mkdirSync(data, { recursive: true });
  cpSync(path.join(source, "alloy-engine.sh"), path.join(root, "alloy-engine"));
  chmodSync(path.join(root, "alloy-engine"), 0o755);
  const env = { PATH: process.env.PATH, HOME: directory };
  return {
    root,
    data,
    env,
    version(name, body) {
      const folder = path.join(root, "versions", name);
      mkdirSync(folder, { recursive: true });
      writeFileSync(path.join(folder, "AppRun"), `#!/bin/sh\n${body}\n`);
      chmodSync(path.join(folder, "AppRun"), 0o755);
    },
    put: (name, value) => writeFileSync(path.join(root, name), `${value}\n`),
    get: (name) => read(path.join(root, name)),
    has: (name) => existsSync(path.join(root, name)),
    run: (args = [], extra = {}) =>
      spawnSync(path.join(root, "alloy-engine"), args, {
        env: { ...env, ...extra },
        encoding: "utf8",
        timeout: 20_000,
      }),
  };
}

function update(t, body) {
  const place = home(t);
  place.version("0.5.0", 'echo "0.5.0 $*"');
  place.version("0.6.0", body.replaceAll("@ROOT@", place.root));
  place.put("previous", "0.5.0");
  place.put("current", "0.6.0");
  place.put("trial", "0.6.0");
  writeFileSync(path.join(place.data, "preferences.sqlite3"), "novo");
  writeFileSync(path.join(place.data, "preferences.sqlite3-wal"), "novo");
  writeFileSync(path.join(place.root, "rollback.sqlite3"), "antigo");
  return place;
}

test("the launcher opens the current version with its arguments", (t) => {
  const place = home(t);
  place.version("0.5.0", 'echo "0.5.0 $*"');
  place.put("current", "0.5.0");
  assert.equal(place.run(["--autostart"]).stdout, "0.5.0 --autostart\n");
});

test("a version that proves it opens stays", (t) => {
  const place = update(
    t,
    'rm "@ROOT@/trial" "@ROOT@/trial.started"; echo nova',
  );
  const { status, stdout } = place.run();
  assert.equal(status, 0);
  assert.equal(stdout, "nova\n");
  assert.equal(place.get("current"), "0.6.0");
  assert.ok(!place.has("failed"));
  assert.equal(read(path.join(place.data, "preferences.sqlite3")), "novo");
});

test("a version that quits before opening gives way to the previous one", (t) => {
  const place = update(t, "exit 1");
  const { stdout } = place.run(["--autostart"]);
  assert.equal(stdout, "0.5.0 --autostart\n");
  assert.equal(place.get("current"), "0.5.0");
  assert.equal(place.get("failed"), "0.6.0");
  assert.ok(!place.has("trial") && !place.has("trial.started"));
  assert.equal(read(path.join(place.data, "preferences.sqlite3")), "antigo");
  assert.ok(!existsSync(path.join(place.data, "preferences.sqlite3-wal")));
  assert.equal(
    read(path.join(place.data, "backups/preferences-0.6.0.sqlite3")),
    "novo",
  );
});

test("a version that never shows its window is closed", (t) => {
  const place = update(t, "exec sleep 30");
  const started = Date.now();
  const { stdout } = place.run([], { ALLOY_TRIAL_SECONDS: "1" });
  assert.equal(stdout, "0.5.0 \n");
  assert.ok(Date.now() - started < 10_000);
  assert.equal(place.get("failed"), "0.6.0");
});

test("a trial cut by a power loss goes back on the next launch", (t) => {
  const place = update(t, "echo nova");
  place.put("trial.started", "999999999");
  assert.equal(place.run().stdout, "0.5.0 \n");
});

test("a second launch during the trial does not undo it", async (t) => {
  const place = update(
    t,
    'if [ -e "@ROOT@/aberta" ]; then echo avisou; exit 0; fi\n: >"@ROOT@/aberta"\nsleep 2\nrm "@ROOT@/trial"',
  );
  const first = spawn(path.join(place.root, "alloy-engine"), [], {
    env: place.env,
    stdio: "ignore",
  });
  const done = new Promise((resolve) => first.on("exit", resolve));
  while (!place.has("aberta"))
    await new Promise((next) => setTimeout(next, 20));
  assert.equal(place.run().stdout, "avisou\n");
  assert.equal(await done, 0);
  assert.equal(place.get("current"), "0.6.0");
  assert.ok(!place.has("failed"));
});

test("the trial is found again by any path to the launcher", async (t) => {
  // Aberta pelo atalho do terminal, e de novo pelo menu, com a casa por link.
  const place = update(
    t,
    'if [ -e "@ROOT@/aberta" ]; then echo avisou; exit 0; fi\n: >"@ROOT@/aberta"\nsleep 2\nrm "@ROOT@/trial"',
  );
  const link = path.join(place.env.HOME, "atalho");
  const house = path.join(place.env.HOME, "casa");
  symlinkSync(path.join(place.root, "alloy-engine"), link);
  symlinkSync(place.env.HOME, house);
  const first = spawn(link, [], { env: place.env, stdio: "ignore" });
  const done = new Promise((resolve) => first.on("exit", resolve));
  while (!place.has("aberta"))
    await new Promise((next) => setTimeout(next, 20));
  const again = spawnSync(
    path.join(house, ".local/share/alloy-engine/alloy-engine"),
    { env: { ...place.env, HOME: house }, encoding: "utf8" },
  );
  assert.equal(again.stdout, "avisou\n");
  assert.equal(await done, 0);
  assert.equal(place.get("current"), "0.6.0");
  assert.equal(read(path.join(place.data, "preferences.sqlite3")), "novo");
});

test("leaving on purpose keeps the trial for the next launch", (t) => {
  const place = update(
    t,
    '[ "$1" = --autostart ] && exit 0\nrm "@ROOT@/trial"\necho nova',
  );
  assert.equal(place.run(["--autostart"]).status, 0);
  assert.ok(place.has("trial") && !place.has("trial.started"));
  assert.ok(!place.has("failed"));
  assert.equal(place.run().stdout, "nova\n");
  assert.equal(place.get("current"), "0.6.0");
});

test("the journal of the new version never reaches the restored database", (t) => {
  const place = update(t, "exit 1");
  const file = path.join(place.data, "preferences.sqlite3");
  const kept = path.join(place.data, "backups/preferences-0.6.0.sqlite3");
  writeFileSync(`${file}-journal`, "diário");
  assert.equal(place.run().stdout, "0.5.0 \n");
  assert.equal(read(file), "antigo");
  for (const part of ["-journal", "-wal", "-shm"])
    assert.ok(!existsSync(file + part), part);
  // Guardados juntos: sem o diário, a cópia da versão nova também se perde.
  assert.equal(read(kept), "novo");
  assert.equal(read(`${kept}-journal`), "diário");
  assert.equal(read(`${kept}-wal`), "novo");
});

test("going back resumes after being cut between the two databases", (t) => {
  const place = update(t, "echo nova");
  const file = path.join(place.data, "preferences.sqlite3");
  // O banco novo já saiu, e o anterior ainda não entrou.
  rmSync(file);
  rmSync(`${file}-wal`);
  place.put("trial.started", "999999999");
  assert.equal(place.run().stdout, "0.5.0 \n");
  assert.equal(read(file), "antigo");
  assert.ok(!place.has("trial"));
});

test("ending the session during the trial does not reject the version", async (t) => {
  const place = update(t, ': >"@ROOT@/aberta"\nexec sleep 30');
  const child = spawn(path.join(place.root, "alloy-engine"), [], {
    env: place.env,
    stdio: "ignore",
  });
  const done = new Promise((resolve) => child.on("exit", resolve));
  while (!place.has("aberta"))
    await new Promise((next) => setTimeout(next, 20));
  child.kill("SIGTERM");
  await done;
  assert.equal(place.get("current"), "0.6.0");
  assert.ok(place.has("trial") && !place.has("trial.started"));
  assert.ok(!place.has("failed"));
});

test("the new version starts after the old one, without its environment", async (t) => {
  const place = update(
    t,
    'rm "@ROOT@/trial"\necho "$XDG_DATA_DIRS|${GTK_PATH:-}|${ALLOY_WAIT_PID:-}"\n[ -e "@ROOT@/saiu" ] && echo depois',
  );
  const old = spawn("sh", ["-c", `sleep 1; : >"${place.root}/saiu"`]);
  // Sem isto o processo terminado ficaria à espera de ser recolhido.
  old.on("exit", () => {});
  const child = spawn(path.join(place.root, "alloy-engine"), [], {
    env: {
      ...place.env,
      ALLOY_WAIT_PID: String(old.pid),
      APPDIR: "/velha",
      GTK_PATH: "/velha/gtk",
      XDG_DATA_DIRS: "/velha/usr/share:/usr/share:/usr/local/share:/usr/share",
    },
  });
  let output = "";
  child.stdout.on("data", (chunk) => (output += chunk));
  await new Promise((resolve) => child.on("exit", resolve));
  assert.equal(output, "/usr/share:/usr/local/share||\ndepois\n");
});

test("an old process nobody collected does not hold the new version", async (t) => {
  const place = home(t);
  place.version("0.5.0", "echo aberta");
  place.put("current", "0.5.0");
  const parent = spawn("sh", ["-c", "sleep 0.1 & echo $!; exec sleep 30"]);
  t.after(() => parent.kill());
  const old = await new Promise((resolve) =>
    parent.stdout.once("data", (data) => resolve(String(data).trim())),
  );
  while (!/^State:.Z/m.test(readFileSync(`/proc/${old}/status`, "utf8")))
    await new Promise((next) => setTimeout(next, 20));
  const start = Date.now();
  assert.equal(place.run([], { ALLOY_WAIT_PID: old }).stdout, "aberta\n");
  assert.ok(Date.now() - start < 5_000);
});

test("a broken pointer never becomes a path", (t) => {
  const place = home(t);
  place.version("0.5.0", "echo aberta");
  place.put("current", "../../fora");
  const { status, stderr } = place.run();
  assert.equal(status, 1);
  assert.match(stderr, /Instalação incompleta/);
  place.put("previous", "0.5.0");
  assert.equal(place.run().stdout, "aberta\n");
});

/** Um pacote de mentira, que responde a `--appimage-extract`. */
function release(place, version, sum) {
  const image = path.join(place.root, "..", "alloy.AppImage");
  const id = "id-de-teste";
  writeFileSync(
    image,
    `#!/bin/sh\nset -e\np=squashfs-root/usr/lib/alloy-engine\n` +
      `mkdir -p $p/icons/48x48/apps squashfs-root/usr/bin\n` +
      `echo ${version} >$p/version\necho ${id} >$p/permissions.id\n` +
      `echo '#!/bin/sh' >$p/permissoes.sh\n: >$p/icons/48x48/apps/com.alloyengine.desktop.png\n` +
      `cp "${source}alloy-engine.sh" "${source}../arch/com.alloyengine.desktop.desktop" $p/\n` +
      `printf '#!/bin/sh\\necho ${version}\\n' >squashfs-root/AppRun\nchmod +x squashfs-root/AppRun\n`,
  );
  const real = execFileSync("sha256sum", [image], { encoding: "utf8" });
  const script = path.join(place.root, "..", "instalar.sh");
  writeFileSync(
    script,
    readFileSync(path.join(source, "instalar.sh"), "utf8")
      .replace("@VERSAO@", version)
      .replace("@SOMA@", sum ?? real.slice(0, 64))
      // Fora do alvo deste teste: exigências do sistema e a senha.
      .replace("\n  check_system\n", "\n")
      .replace(/^admin\(\) \{[\s\S]*?^\}/m, "admin() { echo senha; }"),
  );
  return (...args) =>
    spawnSync("sh", [script, ...(args.length ? args : ["--arquivo", image])], {
      env: place.env,
      encoding: "utf8",
    });
}

test("the installer installs, repairs, updates and removes", (t) => {
  const place = home(t);
  rmSync(place.root, { recursive: true });
  mkdirSync(place.root);
  const first = release(place, "0.5.0")();
  assert.equal(first.status, 0, first.stderr);
  assert.match(first.stdout, /senha/);
  const link = path.join(place.env.HOME, ".local/bin/alloy-engine");
  const open = () =>
    execFileSync(link, { env: place.env, encoding: "utf8" }).trim();
  assert.equal(open(), "0.5.0");
  const entry = path.join(
    place.root,
    "../applications/com.alloyengine.desktop.desktop",
  );
  assert.match(
    read(entry),
    new RegExp(`^Exec="${place.root}/alloy-engine"$`, "m"),
  );

  assert.equal(release(place, "0.5.0")().status, 0);
  assert.equal(release(place, "0.6.0")().status, 0);
  assert.equal(open(), "0.6.0");
  assert.equal(place.get("previous"), "0.5.0");
  assert.deepEqual(readdirSync(path.join(place.root, "versions")).sort(), [
    "0.5.0",
    "0.6.0",
  ]);

  writeFileSync(path.join(place.data, "preferences.sqlite3"), "meus ajustes");
  assert.equal(release(place, "0.6.0")("remover").status, 0);
  assert.ok(!existsSync(place.root) && !existsSync(link) && !existsSync(entry));
  assert.equal(
    read(path.join(place.data, "preferences.sqlite3")),
    "meus ajustes",
  );
});

test("the installer keeps the automatic start of the package it replaces", (t) => {
  const place = home(t);
  const folder = path.join(place.env.HOME, ".config/autostart");
  const entry = path.join(folder, "com.alloyengine.desktop.desktop");
  assert.equal(release(place, "0.6.0")().status, 0);
  // Desligado, continua desligado.
  assert.ok(!existsSync(entry));

  mkdirSync(folder, { recursive: true });
  writeFileSync(
    entry,
    "[Desktop Entry]\nExec=alloy-engine --autostart\nTryExec=alloy-engine\nX-GNOME-Autostart-enabled=false\n",
  );
  assert.equal(release(place, "0.6.0")().status, 0);
  assert.equal(
    read(entry),
    `[Desktop Entry]\nExec="${place.root}/alloy-engine" --autostart\nTryExec=${place.root}/alloy-engine\nX-GNOME-Autostart-enabled=false`,
  );
  assert.deepEqual(readdirSync(folder), ["com.alloyengine.desktop.desktop"]);
});

test("the installer changes nothing when the package does not match", (t) => {
  const place = home(t);
  place.version("0.5.0", "echo 0.5.0");
  place.put("current", "0.5.0");
  const { status, stderr } = release(place, "0.6.0", "0".repeat(64))();
  assert.equal(status, 1);
  assert.match(stderr, /não confere/);
  assert.equal(place.get("current"), "0.5.0");
  assert.deepEqual(readdirSync(path.join(place.root, "versions")), ["0.5.0"]);
});

test("removing waits for the app to close, even with a linked home", async (t) => {
  const place = home(t);
  const bin = path.join(place.root, "versions/0.5.0/usr/bin");
  mkdirSync(bin, { recursive: true });
  cpSync("/bin/sleep", path.join(bin, "alloy-engine"), { dereference: true });
  place.put("current", "0.5.0");
  const house = path.join(place.env.HOME, "casa");
  symlinkSync(place.env.HOME, house);
  const app = spawn(path.join(bin, "alloy-engine"), ["30"]);
  t.after(() => app.kill());
  await new Promise((resolve) => app.once("spawn", resolve));
  place.env.HOME = house;
  const { status, stderr } = release(place, "0.5.0")("remover");
  assert.equal(status, 1);
  assert.match(stderr, /feche o Alloy/);
  assert.ok(place.has("current"));
});

test("removing the access survives an installation that was cut", (t) => {
  const place = home(t);
  const system = path.join(place.env.HOME, "sistema");
  const state = path.join(system, "var/lib/alloy-engine");
  mkdirSync(state, { recursive: true });
  for (const name of [".novo", "alloy-hid-helper", "permissions.id"])
    writeFileSync(path.join(state, name), "");
  const script = path.join(place.env.HOME, "permissoes.sh");
  writeFileSync(
    script,
    readFileSync(path.join(source, "permissoes.sh"), "utf8")
      .replaceAll(/(?<![\w$}])\/(etc|var\/lib)\//g, `${system}/$1/`)
      .replace('"$(id -u)" = 0', "0 = 0"),
  );
  const { status, stderr } = spawnSync("sh", [script, "remover"], {
    encoding: "utf8",
  });
  assert.equal(status, 0, stderr);
  assert.ok(!existsSync(state));
});

test("every file that root installs is packed", () => {
  const permissions = readFileSync(path.join(source, "permissoes.sh"), "utf8");
  const pack = readFileSync(path.join(source, "empacotar.sh"), "utf8");
  for (const rule of [
    "70-alloy-engine",
    "71-alloy-engine-vata",
    "72-alloy-engine-dex",
  ]) {
    assert.ok(permissions.includes(rule), rule);
    assert.ok(pack.includes(`${rule}.rules`), rule);
  }
  assert.ok(!/TAURI_SIGNING_PRIVATE_KEY=/.test(pack));
});

/** Uma pasta como a que `empacotar.sh` deixa, e duas chaves descartáveis. */
function unsigned(t) {
  const folder = mkdtempSync(path.join(tmpdir(), "alloy-assinatura-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const out = path.join(folder, "saida");
  mkdirSync(out);
  const tauri = `${process.execPath} ${new URL("../node_modules/@tauri-apps/cli/tauri.js", import.meta.url).pathname}`;
  const [node, cli] = tauri.split(" ");
  for (const key of ["certa", "outra"])
    execFileSync(
      node,
      [cli, "signer", "generate", "--ci", "-p", "senha", "-w", key],
      { cwd: folder, stdio: "ignore" },
    );
  const image = "Alloy-Engine-0.6.0-x86_64.AppImage";
  writeFileSync(path.join(out, image), "pacote");
  writeFileSync(path.join(out, "VERSAO"), "0.6.0\n");
  cpSync(path.join(folder, "certa.pub"), path.join(out, "update.pub"));
  writeFileSync(
    path.join(out, "latest.sem-assinatura.json"),
    JSON.stringify({
      version: "0.6.0",
      platforms: { "linux-x86_64": { signature: "", url: "x" } },
    }),
  );
  const sums = execFileSync("sha256sum", readdirSync(out), { cwd: out });
  writeFileSync(path.join(out, "SHA256SUMS"), sums);
  return {
    out,
    image: path.join(out, image),
    has: (name) => existsSync(path.join(out, name)),
    sign: (key, password = "senha") =>
      spawnSync(
        "sh",
        [path.join(source, "assinar.sh"), out, path.join(folder, key)],
        {
          env: {
            PATH: `${path.dirname(process.execPath)}:${process.env.PATH}`,
            HOME: folder,
            ALLOY_TAURI: tauri,
            TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password,
          },
          encoding: "utf8",
        },
      ),
  };
}

test("the package is signed away from where it was built", (t) => {
  const place = unsigned(t);
  // Repetir não muda o resultado.
  for (let time = 0; time < 2; time++) {
    const { status, stderr } = place.sign("certa");
    assert.equal(status, 0, stderr);
  }
  const feed = JSON.parse(read(path.join(place.out, "latest.json")));
  const { signature } = feed.platforms["linux-x86_64"];
  assert.equal(signature, read(`${place.image}.sig`));
  const key = read(path.join(place.out, "update.pub"));
  assert.match(check(key, readFileSync(place.image), signature), /0\.6\.0/);
  assert.throws(() => check(key, Buffer.from("pacotE"), signature));
  execFileSync("sha256sum", ["--quiet", "-c", "SHA256SUMS"], {
    cwd: place.out,
  });
  const sums = read(path.join(place.out, "SHA256SUMS")).split("\n");
  assert.equal(sums.length, 6);
});

test("nothing is signed with another key, password or file", (t) => {
  const place = unsigned(t);
  const refused = (key, password) => {
    assert.equal(place.sign(key, password).status, 1);
    assert.ok(!place.has("latest.json"));
    assert.deepEqual(
      readdirSync(place.out).filter((name) => /\.sig$|^\./.test(name)),
      [],
    );
  };
  refused("outra");
  refused("certa", "errada");
  writeFileSync(place.image, "trocado");
  refused("certa");
});

test("the runtime of the package has a fixed version, licences and sources", () => {
  const lines = readFileSync(path.join(source, "runtime.txt"), "utf8")
    .split("\n")
    .filter((line) => line && !line.startsWith("#"));
  const names = lines.map((line) => line.split(" ")[0]);
  assert.deepEqual(names, [
    "runtime",
    "type2-runtime-20251108.tar.gz",
    "fuse-3.15.0.tar.xz",
    "squashfuse-0.5.2.tar.gz",
  ]);
  for (const line of lines)
    assert.match(line, /^\S+ [0-9a-f]{64} https:\/\/\S+$/);
  assert.ok(!lines[0].includes("continuous"));
  const licences = read(path.join(source, "runtime-licencas.txt"));
  for (const name of [
    "type2-runtime 20251108",
    "libfuse 3.15.0",
    "squashfuse 0.5.2",
  ])
    assert.ok(licences.includes(name), name);
  assert.ok(statSync(path.join(source, "runtime-licencas.txt")).size > 40_000);
});
