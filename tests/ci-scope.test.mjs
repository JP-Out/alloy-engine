import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const SCRIPT = fileURLToPath(
  new URL("../scripts/ci-scope.py", import.meta.url),
);

/**
 * Environment for the Git calls below. Hooks and `git rebase -x` export GIT_DIR
 * and GIT_INDEX_FILE, which override `cwd`: inherited, they send the seed
 * commits to the repository running the tests. Read on each call so that the
 * regression test can inject them.
 */
function isolatedEnv() {
  const inherited = Object.entries(process.env).filter(
    ([name]) => !name.startsWith("GIT_"),
  );
  return {
    ...Object.fromEntries(inherited),
    GIT_CONFIG_GLOBAL: "/dev/null",
    GIT_CONFIG_NOSYSTEM: "1",
  };
}

/** A temporary seed repository. Throws before writing anywhere else. */
function seedRepo() {
  const dir = realpathSync(mkdtempSync(path.join(tmpdir(), "ci-scope-")));
  const git = (...args) =>
    execFileSync(
      "git",
      ["-c", "user.name=ci", "-c", "user.email=ci@localhost", ...args],
      { cwd: dir, env: isolatedEnv(), encoding: "utf8", stdio: "pipe" },
    ).trim();
  const write = (file, content = `${file}\n`) => {
    mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    writeFileSync(path.join(dir, file), content);
  };
  const commit = () => {
    git("add", "-A");
    git("commit", "-q", "--allow-empty", "--no-gpg-sign", "-m", "c");
  };
  const remove = () => rmSync(dir, { recursive: true, force: true });
  try {
    // `git init` is already a write: with the GIT_DIR of a linked worktree it
    // marks the caller's repository as bare.
    assert.throws(
      () => git("rev-parse", "--git-dir"),
      "Git resolves a repository from an empty directory",
    );
    git("init", "-q");
    const resolved = git(
      "rev-parse",
      "--path-format=absolute",
      "--git-dir",
      "--git-path",
      "index",
      "--git-path",
      "objects",
    );
    assert.deepEqual(
      resolved.split("\n"),
      [".git", ".git/index", ".git/objects"].map((p) => path.join(dir, p)),
    );
    write("README.md", "seed\n");
    write("src/app.ts", "export const seed = 1;\n");
    commit();
  } catch (error) {
    remove();
    throw error;
  }
  return { dir, git, write, commit, remove };
}

/** Runs the classifier over one commit that applies `change` to a seed repo. */
function classify(change, env = {}) {
  const { dir, git, write, commit, remove } = seedRepo();
  try {
    change({ write, git });
    commit();
    const output = path.join(dir, ".git", "output");
    execFileSync("python3", ["-I", SCRIPT], {
      cwd: dir,
      env: {
        PATH: process.env.PATH,
        GIT_CONFIG_NOSYSTEM: "1",
        GITHUB_EVENT_NAME: "pull_request",
        GITHUB_OUTPUT: output,
        GITHUB_STEP_SUMMARY: path.join(dir, ".git", "summary"),
        ...env,
      },
    });
    return readFileSync(output, "utf8").trim() === "docs_only=true";
  } finally {
    remove();
  }
}

const touching =
  (...files) =>
  ({ write }) =>
    files.forEach((file) => write(file, "changed\n"));

test("root Markdown and audited paths are documentation", () => {
  assert.equal(classify(touching("README.md", "AGENTS.md")), true);
  assert.equal(classify(touching(".github/pull_request_template.md")), true);
  assert.equal(classify(touching("docs/NOTAS-USO.md", "AGENTS.md")), true);
});

test("mixed and unaudited changes run the full suite", () => {
  for (const files of [
    ["README.md", "src/app.ts"],
    ["docs/NOTAS-USO.md", "package.json"],
    ["docs/NOVO.md"],
    ["docs/script.py"],
    ["diagnosticos/redragon/PROTOCOL.md"],
    [".github/workflows/ci.yml"],
  ]) {
    assert.equal(classify(touching(...files)), false, files.join(", "));
  }
});

test("a rename counts both the old and the new path", () => {
  assert.equal(
    classify(({ git }) => git("mv", "src/app.ts", "NOTES.md")),
    false,
  );
  assert.equal(
    classify(({ git }) => git("mv", "README.md", "GUIDE.md")),
    true,
  );
});

test("an empty or unavailable diff runs the full suite", () => {
  assert.equal(
    classify(() => {}),
    false,
  );
  // An orphan commit has no HEAD^1 to compare with.
  assert.equal(
    classify(({ git }) => git("checkout", "-q", "--orphan", "lone")),
    false,
  );
});

test("pushes and tags always run the full suite", () => {
  const push = { GITHUB_EVENT_NAME: "push" };
  assert.equal(classify(touching("README.md"), push), false);
});

test("inherited Git variables never reach the caller's repository", () => {
  const host = seedRepo();
  const names = ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"];
  const previous = names.map((name) => [name, process.env[name]]);
  try {
    // A linked worktree is the case in which hooks export GIT_DIR.
    host.git("worktree", "add", "-q", "linked", "-b", "linked");
    const gitDir = path.join(host.dir, ".git", "worktrees", "linked");
    const snapshot = () => [
      host.git("show-ref"),
      readFileSync(path.join(host.dir, ".git", "config"), "utf8"),
      readFileSync(path.join(gitDir, "index"), "base64"),
    ];
    const before = snapshot();
    process.env.GIT_DIR = gitDir;
    process.env.GIT_INDEX_FILE = path.join(gitDir, "index");
    process.env.GIT_WORK_TREE = path.join(host.dir, "linked");
    assert.equal(classify(touching("README.md")), true);
    assert.deepEqual(snapshot(), before);
  } finally {
    for (const [name, value] of previous) {
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
    host.remove();
  }
});

test("Markdown stays out of the Tailwind content scan", () => {
  const css = readFileSync(
    new URL("../src/styles/alloy.css", import.meta.url),
    "utf8",
  );
  assert.match(css, /^@source not "\.\.\/\.\.\/\*\*\/\*\.md";$/m);
});
