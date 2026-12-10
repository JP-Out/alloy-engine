import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

/** Every command the shell registers must also be declared in the app
 * manifest and allowed for the main window. A missing entry makes Tauri deny
 * the call at runtime, which the frontend cannot tell apart from a failure
 * (06.6.2: "Tentar novamente" never reached the backend). */
test("every registered command is in the manifest and the main capability", () => {
  const handler = read("src-tauri/src/main.rs").match(
    /generate_handler!\[([\s\S]*?)\]/,
  );
  assert.ok(handler);
  const registered = [...handler[1].matchAll(/(\w+),?\s*$/gm)]
    .map((match) => match[1])
    .sort();
  const manifest = [...read("src-tauri/build.rs").matchAll(/^\s*"(\w+)",$/gm)]
    .map((match) => match[1])
    .sort();
  const allowed = JSON.parse(read("src-tauri/capabilities/main.json"))
    .permissions.filter((permission) => permission.startsWith("allow-"))
    .map((permission) => permission.slice("allow-".length).replaceAll("-", "_"))
    .sort();
  assert.ok(registered.includes("retry_astro_hardware"));
  assert.deepEqual(manifest, registered);
  assert.deepEqual(allowed, registered);
});
