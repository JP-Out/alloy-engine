import assert from "node:assert/strict";
import {
  mkdirSync,
  mkdtempSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import {
  PROFILE_MARKER,
  PROFILE_NAME,
  hashFile,
  previewEnv,
  profileDir,
  profileStatus,
  safeToRemove,
  stampMatches,
  stateId,
} from "../scripts/preview.mjs";

const temp = () => mkdtempSync(path.join(os.tmpdir(), "alloy-preview-"));

test("o perfil do preview é sempre um subdiretório próprio do cache", () => {
  assert.equal(
    profileDir({ XDG_CACHE_HOME: "/x/cache" }, "/home/u"),
    `/x/cache/${PROFILE_NAME}`,
  );
  assert.equal(profileDir({}, "/home/u"), `/home/u/.cache/${PROFILE_NAME}`);
  assert.equal(
    profileDir({ XDG_CACHE_HOME: "relativo" }, "/home/u"),
    `/home/u/.cache/${PROFILE_NAME}`,
  );
});

test("--fresh só apaga o perfil marcado, nunca outro diretório nem um link", () => {
  const root = temp();
  try {
    const profile = path.join(root, PROFILE_NAME);
    mkdirSync(profile);
    assert.equal(safeToRemove(profile), false, "sem marcador");
    writeFileSync(path.join(profile, PROFILE_MARKER), "");
    assert.equal(safeToRemove(profile), true);
    const other = path.join(root, "outro");
    mkdirSync(other);
    writeFileSync(path.join(other, PROFILE_MARKER), "");
    assert.equal(safeToRemove(other), false, "nome diferente");
    const link = path.join(root, "link", PROFILE_NAME);
    mkdirSync(path.dirname(link));
    symlinkSync(other, link);
    assert.equal(safeToRemove(link), false, "link simbólico");
    assert.equal(safeToRemove(path.join(root, "ausente", PROFILE_NAME)), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("o ambiente do preview descarta ALLOY_* herdado e fixa a simulação", () => {
  const env = previewEnv(
    {
      PATH: "/bin",
      ALLOY_SIMULATION_SCENARIO: "failure",
      ALLOY_ASTRO_HID_READ: "enabled",
      ALLOY_ASTRO_EQ_WRITE: "enabled",
      XDG_DATA_HOME: "/real",
    },
    { XDG_DATA_HOME: "/perfil/data" },
  );
  assert.equal(env.ALLOY_SIMULATION_SCENARIO, "present");
  assert.deepEqual(
    Object.keys(env).filter((name) => name.startsWith("ALLOY_")),
    ["ALLOY_SIMULATION_SCENARIO"],
  );
  assert.equal(env.XDG_DATA_HOME, "/perfil/data");
  assert.equal(env.PATH, "/bin");
});

test("um diretório preexistente sem marcador nunca é adotado", () => {
  const root = temp();
  try {
    const profile = path.join(root, PROFILE_NAME);
    assert.equal(profileStatus(profile), "absent");
    mkdirSync(profile);
    assert.equal(profileStatus(profile), "foreign", "sem marcador");
    writeFileSync(path.join(profile, PROFILE_MARKER), "");
    assert.equal(profileStatus(profile), "owned");
    const file = path.join(root, "x", PROFILE_NAME);
    mkdirSync(path.dirname(file));
    writeFileSync(file, "");
    assert.equal(profileStatus(file), "foreign", "arquivo");
    const dangling = path.join(root, "y", PROFILE_NAME);
    mkdirSync(path.dirname(dangling));
    symlinkSync(path.join(root, "nada"), dangling);
    assert.equal(profileStatus(dangling), "foreign", "link quebrado");
    assert.equal(profileStatus(path.join(root, "outro")), "foreign", "nome");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("--no-build só aceita o binário compilado deste mesmo estado", () => {
  const clean = stateId("abc", "");
  const stamp = (state, binary = "h1") => ({ ...state, binary });
  assert.equal(stampMatches(stamp(clean), stateId("abc", ""), "h1"), true);
  assert.equal(stampMatches(stamp(clean), stateId("def", ""), "h1"), false);
  assert.equal(stampMatches(stamp(clean), stateId("abc", "diff"), "h1"), false);
  const dirty = stateId("abc", "diff");
  assert.equal(stampMatches(stamp(dirty), stateId("abc", "diff"), "h1"), true);
  assert.equal(stampMatches(stamp(dirty), stateId("abc", "b"), "h1"), false);
  assert.equal(stampMatches(null, clean, "h1"), false);
});

test("o registro está vinculado ao hash do executável", () => {
  const clean = stateId("abc", "");
  const root = temp();
  try {
    const bin = path.join(root, "alloy-engine");
    writeFileSync(bin, "build A");
    const recorded = { ...clean, binary: hashFile(bin) };
    assert.equal(stampMatches(recorded, clean, hashFile(bin)), true);
    writeFileSync(bin, "build B");
    assert.equal(stampMatches(recorded, clean, hashFile(bin)), false);
    assert.equal(stampMatches({ ...clean }, clean, hashFile(bin)), false);
    assert.equal(stampMatches({ ...clean, binary: "" }, clean, ""), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
