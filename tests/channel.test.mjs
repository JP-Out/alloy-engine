import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DEV_CONFIG, DEV_TARGET, ROOT, plan } from "../scripts/tauri.mjs";

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("tauri dev opens the Development channel by default", () => {
  const dev = plan(["dev"]);
  assert.equal(dev.channel, "dev");
  assert.deepEqual(dev.args, ["dev", "--config", DEV_CONFIG]);
  assert.equal(dev.env.CARGO_TARGET_DIR, DEV_TARGET);
  const stable = plan(["dev", "--channel", "stable"]);
  assert.deepEqual(stable.args, ["dev"]);
});

test("Stable and Dev builds never share the output binary", () => {
  const stable = plan(["build", "--no-bundle"], { CARGO_TARGET_DIR: "" });
  assert.equal(stable.channel, "stable");
  assert.deepEqual(stable.args, ["build", "--no-bundle"]);
  assert.match(stable.env.CARGO_TARGET_DIR, /target$/);
  const dev = plan(["build", "--channel", "dev", "--no-bundle"]);
  assert.deepEqual(dev.args, ["build", "--config", DEV_CONFIG, "--no-bundle"]);
  assert.match(dev.env.CARGO_TARGET_DIR, /target[/\\]channel-dev$/);
  assert.equal(dev.env.CARGO_TARGET_DIR, DEV_TARGET);
});

test("the channel cannot be mixed with another configuration", () => {
  for (const argv of [
    ["dev", "--config", "other.json"],
    ["build", "-c", "x.json"],
    ["build", "--config=x.json"],
    ["dev", "--channel", "beta"],
    ["info", "--channel", "dev"],
  ]) {
    assert.throws(() => plan(argv));
  }
  assert.deepEqual(plan(["info"]).args, ["info"]);
});

test("package scripts name both channels explicitly", () => {
  const { scripts } = JSON.parse(read("package.json"));
  assert.equal(scripts.tauri, "node scripts/tauri.mjs");
  assert.match(scripts["build:stable"], /build --no-bundle$/);
  assert.match(scripts["build:dev"], /build --channel dev --no-bundle$/);
});

test("the Dev overlay only changes the channel identity", () => {
  const overlay = JSON.parse(read(DEV_CONFIG));
  assert.deepEqual(overlay, {
    $schema: "https://schema.tauri.app/config/2",
    identifier: "com.alloyengine.desktop.dev",
    productName: "Alloy Engine Dev",
  });
  const base = JSON.parse(read("src-tauri/tauri.conf.json"));
  assert.equal(base.identifier, "com.alloyengine.desktop");
  assert.equal(base.productName, "Alloy Engine");
  assert.equal(base.app.enableGTKAppId, undefined);
});

test("the badge states the channel and never assumes Stable", async () => {
  const { channelBadge, channelTitle, parseChannel, initialChannel } =
    await import("../src/lib/channel.ts");
  assert.equal(channelBadge("development")?.text, "DEV");
  assert.equal(channelBadge("stable"), null);
  // Review of PR #10, item 4: a pending or failed read is shown as unknown.
  for (const state of ["pending", "unavailable"]) {
    assert.deepEqual(channelBadge(state), {
      text: "?",
      title: "Canal não identificado",
      tone: "unknown",
    });
    assert.notEqual(channelTitle(state), channelTitle("stable"));
  }
  assert.equal(channelTitle("development"), "Alloy Engine Dev");
  assert.equal(channelTitle("stable"), "Alloy Engine");
  assert.equal(parseChannel("beta"), null);
  assert.equal(parseChannel(undefined), null);
  // Outside the app (no init script) the identity is pending, not Stable.
  assert.equal(initialChannel(), "pending");
});

// Review of PR #10, item 2: every run and build of a channel has its own
// output directory, also with CARGO_TARGET_DIR set in the environment.
test("dev runs and builds of both channels never share a target directory", async () => {
  const path = await import("node:path");
  for (const env of [
    {},
    { CARGO_TARGET_DIR: "/tmp/alloy-target" },
    { CARGO_TARGET_DIR: "out" },
  ]) {
    const dirs = [
      plan(["dev"], env),
      plan(["dev", "--channel", "stable"], env),
      plan(["build", "--no-bundle"], env),
      plan(["build", "--channel", "dev", "--no-bundle"], env),
    ].map((planned) => planned.env.CARGO_TARGET_DIR);
    assert.ok(
      dirs.every((dir) => dir && path.isAbsolute(dir)),
      JSON.stringify(dirs),
    );
    const [devRun, stableRun, stableBuild, devBuild] = dirs;
    assert.equal(devRun, devBuild);
    assert.equal(stableRun, stableBuild);
    assert.notEqual(devRun, stableRun);
    assert.ok(
      !stableRun.startsWith(devRun) &&
        !devRun.startsWith(stableRun + path.sep + "debug"),
    );
    if (env.CARGO_TARGET_DIR) {
      const base = path.resolve(ROOT, env.CARGO_TARGET_DIR);
      assert.equal(stableRun, base);
      assert.equal(devRun, path.join(base, "channel-dev"));
    }
  }
  // Pointing the Stable output at the Dev directory is refused.
  assert.throws(() =>
    plan(["build"], { CARGO_TARGET_DIR: "target/channel-dev" }),
  );
});
