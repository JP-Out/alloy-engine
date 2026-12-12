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
  previewEnv,
  profileDir,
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

test("--no-build só aceita o binário compilado deste mesmo estado", () => {
  const clean = stateId("abc", "");
  assert.equal(stampMatches(clean, stateId("abc", "")), true);
  assert.equal(stampMatches(clean, stateId("def", "")), false);
  assert.equal(stampMatches(clean, stateId("abc", "diff")), false);
  assert.equal(
    stampMatches(stateId("abc", "diff"), stateId("abc", "diff")),
    true,
  );
  assert.equal(stampMatches(stateId("abc", "a"), stateId("abc", "b")), false);
  assert.equal(stampMatches(null, clean), false);
});
