import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DEV_CONFIG, DEV_TARGET, plan } from "../scripts/tauri.mjs";

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("tauri dev opens the Development channel by default", () => {
  const dev = plan(["dev"]);
  assert.equal(dev.channel, "dev");
  assert.deepEqual(dev.args, ["dev", "--config", DEV_CONFIG]);
  assert.equal(dev.env.CARGO_TARGET_DIR, undefined);
  const stable = plan(["dev", "--channel", "stable"]);
  assert.deepEqual(stable.args, ["dev"]);
});

test("Stable and Dev builds never share the output binary", () => {
  const stable = plan(["build", "--no-bundle"], { CARGO_TARGET_DIR: "" });
  assert.equal(stable.channel, "stable");
  assert.deepEqual(stable.args, ["build", "--no-bundle"]);
  assert.equal(stable.env.CARGO_TARGET_DIR, "");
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

test("only the Development channel shows the badge", async () => {
  const { channelTitle, showsChannelBadge } =
    await import("../src/lib/channel.ts");
  assert.equal(channelTitle("development"), "Alloy Engine Dev");
  assert.equal(channelTitle("stable"), "Alloy Engine");
  assert.equal(channelTitle(null), "Alloy Engine");
  assert.equal(showsChannelBadge("development"), true);
  assert.equal(showsChannelBadge("stable"), false);
  // Unknown until the backend answers: keep the Stable presentation.
  assert.equal(showsChannelBadge(null), false);
});
