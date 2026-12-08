// Each test runs one recipe of the repository `justfile` on a small fixture.
// The vulnerability check has no test here, because it needs the advisory database.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { after, describe, test } from "node:test";

const repository = resolve(import.meta.dirname, "..");
const roots = [];

after(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

// Git hooks export `GIT_*` variables. They must not reach the fixtures.
const env = Object.fromEntries(
  Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")),
);
Object.assign(env, {
  GIT_CONFIG_GLOBAL: "/dev/null",
  GIT_CONFIG_NOSYSTEM: "1",
  GIT_AUTHOR_NAME: "Test",
  GIT_AUTHOR_EMAIL: "test@example.invalid",
  GIT_COMMITTER_NAME: "Test",
  GIT_COMMITTER_EMAIL: "test@example.invalid",
});

function run(root, command, ...args) {
  const result = spawnSync(command, args, { cwd: root, env, encoding: "utf8" });
  if (result.error) throw result.error;
  return { status: result.status, output: result.stdout + result.stderr };
}

function succeed(root, command, ...args) {
  const { status, output } = run(root, command, ...args);
  assert.equal(status, 0, output);
}

function write(root, files) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
}

function fixture(files = {}) {
  const root = mkdtempSync(join(tmpdir(), "lott-guardrail-"));
  roots.push(root);
  for (const path of ["justfile", "committed.toml", "deny.toml", "rust-toolchain.toml", "scripts"]) {
    cpSync(join(repository, path), join(root, path), { recursive: true });
  }
  write(root, files);
  return root;
}

function passes(root, recipe) {
  succeed(root, "just", recipe);
}

function fails(root, recipe, ...patterns) {
  const { status, output } = run(root, "just", recipe);
  assert.notEqual(status, 0, output);
  for (const pattern of [/Rule: \S/, /Fix: \S/, ...patterns]) {
    assert.match(output, pattern);
  }
}

function manifest(name, extra = "", license = "Apache-2.0") {
  return `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2024"\nlicense = "${license}"\npublish = false\n\n${extra}`;
}

// `dependencies` maps a crate name to the dependency tables of its manifest.
function workspace(dependencies = {}, files = {}) {
  const allowed = {
    "lott-core": "",
    "lott-acp": `[dependencies]\n${local("lott-core")}${outside("agent-client-protocol")}`,
    "lott-tui": `[dependencies]\n${local("lott-core")}${outside("ratatui")}${outside("crossterm")}`,
    "lott-host": `[dependencies]\n${local("lott-core")}`,
    "lott-fake-agent": `[dependencies]\n${outside("agent-client-protocol")}`,
    lott: `[dependencies]\n${local("lott-core")}${local("lott-acp")}${local("lott-tui")}${local("lott-host")}[dev-dependencies]\n${local("lott-fake-agent")}`,
  };
  const crates = { ...allowed, ...dependencies };
  const all = {
    "Cargo.toml": `[workspace]\nmembers = ["crates/*"]\nexclude = ["outside"]\nresolver = "3"\n`,
  };
  for (const [name, extra] of Object.entries(crates)) {
    all[`crates/${name}/Cargo.toml`] = manifest(name, extra);
    all[`crates/${name}/src/lib.rs`] = "";
  }
  for (const name of ["agent-client-protocol", "ratatui", "crossterm"]) {
    all[`outside/${name}/Cargo.toml`] = manifest(name, "", "MIT");
    all[`outside/${name}/src/lib.rs`] = "";
  }
  const root = fixture({ ...all, ...files });
  succeed(root, "cargo", "generate-lockfile", "--offline");
  return root;
}

function local(name) {
  return `${name} = { path = "../${name}" }\n`;
}

function outside(name) {
  return `${name} = { path = "../../outside/${name}" }\n`;
}

describe("layers", () => {
  test("passes on a workspace that obeys each layer rule", () => {
    passes(workspace(), "layers");
  });

  const core = (extra) => ({ "lott-core": `[dependencies]\n${extra}` });
  const cases = [
    ["lott-core on another workspace crate", { ...core(local("lott-tui")), "lott-tui": "" }, /lott-core depends on lott-tui/],
    ["lott-core on the ACP SDK", core(outside("agent-client-protocol")), /lott-core.*agent-client-protocol/],
    ["lott-core on Ratatui", core(outside("ratatui")), /lott-core.*ratatui/],
    ["lott-core on Crossterm", core(outside("crossterm")), /lott-core.*crossterm/],
    ["lott-core on a renamed Ratatui", core(`ui = { package = "ratatui", path = "../../outside/ratatui" }\n`), /lott-core.*ratatui/],
    ["lott-core on the fake agent, for tests", { "lott-core": `[dev-dependencies]\n${local("lott-fake-agent")}` }, /lott-core.*lott-fake-agent/],
    ["lott-acp without lott-core", { "lott-acp": "" }, /lott-acp.*lott-core/],
    ["lott-tui without lott-core", { "lott-tui": "" }, /lott-tui.*lott-core/],
    ["lott-acp on lott-tui", { "lott-acp": `[dependencies]\n${local("lott-core")}${local("lott-tui")}` }, /lott-acp.*lott-tui/],
    ["lott-acp on Ratatui", { "lott-acp": `[dependencies]\n${local("lott-core")}${outside("ratatui")}` }, /lott-acp.*ratatui/],
    ["lott-tui on the ACP SDK for tests", { "lott-tui": `[dependencies]\n${local("lott-core")}[dev-dependencies]\n${outside("agent-client-protocol")}` }, /lott-tui.*agent-client-protocol/],
    ["lott on Crossterm", { lott: `[dependencies]\n${outside("crossterm")}` }, /lott.*crossterm/],
    ["lott on the fake agent outside tests", { lott: `[dependencies]\n${local("lott-fake-agent")}` }, /lott.*lott-fake-agent/],
    ["a build dependency on the fake agent", { lott: `[build-dependencies]\n${local("lott-fake-agent")}` }, /lott.*lott-fake-agent/],
    ["lott-host without lott-core", { "lott-host": "" }, /lott-host.*lott-core/],
    ["lott-host on lott-tui", { "lott-host": `[dependencies]\n${local("lott-core")}${local("lott-tui")}` }, /lott-host.*lott-tui/],
    ["lott-host on the ACP SDK", { "lott-host": `[dependencies]\n${local("lott-core")}${outside("agent-client-protocol")}` }, /lott-host.*agent-client-protocol/],
    ["lott-host on Ratatui", { "lott-host": `[dependencies]\n${local("lott-core")}${outside("ratatui")}` }, /lott-host.*ratatui/],
    ["lott-host on Crossterm", { "lott-host": `[dependencies]\n${local("lott-core")}${outside("crossterm")}` }, /lott-host.*crossterm/],
    ["a crate that has no layer rule", { "lott-extra": "" }, /lott-extra/],
  ];
  for (const [name, dependencies, message] of cases) {
    test(`fails on ${name}`, () => {
      fails(workspace(dependencies), "layers", message);
    });
  }

  test("fails on Ratatui that arrives through an outside crate", () => {
    const root = workspace(core(outside("widgets")), {
      "outside/widgets/Cargo.toml": manifest("widgets", `[dependencies]\nratatui = { path = "../ratatui" }\n`, "MIT"),
      "outside/widgets/src/lib.rs": "",
    });
    fails(root, "layers", /lott-core.*widgets.*ratatui/);
  });
});

describe("deps", () => {
  const withLicense = (license, table = "dependencies") =>
    workspace(
      { "lott-core": `[${table}]\n${outside("other")}` },
      {
        "outside/other/Cargo.toml": manifest("other", "", license),
        "outside/other/src/lib.rs": "",
      },
    );

  for (const table of ["dependencies", "dev-dependencies", "build-dependencies"]) {
    test(`fails on a licence outside the allow-list in ${table}`, () => {
      fails(withLicense("GPL-3.0-only", table), "licences", /GPL-3\.0/);
    });
  }

  test("passes on licences in the allow-list", () => {
    passes(withLicense("MIT"), "licences");
  });
});

describe("spec", () => {
  const spec = (purpose) => ({
    "openspec/specs/app-shell/spec.md": `# app-shell Specification\n\n## Purpose\n${purpose}\n\n## Requirements\n\n### Requirement: Quit key\nThe application SHALL exit when the user presses \`q\`.\n\n#### Scenario: User presses q\n- **WHEN** the user presses \`q\`\n- **THEN** the application exits\n`,
  });

  test("passes on a valid spec", () => {
    passes(fixture(spec("The app shell controls the start, the layout and the exit of the application.")), "spec");
  });

  test("fails on a warning, because the mode is strict", () => {
    fails(fixture(spec("TBD - created by archiving change add-quit-key. Update Purpose after archive.")), "spec", /app-shell/);
  });
});

describe("links", () => {
  const pages = (page) => {
    const root = fixture({ "README.md": "# Read me\n", "docs/page.md": page, ".gitignore": "/ignored/\n", "ignored/x.md": "[x](none.md)\n" });
    succeed(root, "git", "init", "--quiet");
    return root;
  };

  test("passes on good relative links and skips outside sites", () => {
    passes(pages("[a](../README.md) [b](../README.md#read-me) [c](https://example.invalid/none)\n"), "links");
  });

  test("fails on a link to a missing file", () => {
    fails(pages("[a](missing.md)\n"), "links", /missing\.md/);
  });

  test("fails on a link to a missing heading", () => {
    fails(pages("[a](../README.md#no-such-heading)\n"), "links", /no-such-heading/);
  });

  test("fails on a broken link in a page in a hidden directory", () => {
    const root = pages("# Page\n");
    write(root, { ".github/note.md": "[a](gone.md)\n" });
    fails(root, "links", /gone\.md/);
  });
});

describe("commits", () => {
  const commit = (root, message) => succeed(root, "git", "commit", "--quiet", "--allow-empty", "-m", message);

  function branch(...messages) {
    const root = fixture();
    succeed(root, "git", "init", "--quiet", "--initial-branch=main");
    commit(root, "an old message on the base branch");
    succeed(root, "git", "switch", "--quiet", "--create", "work");
    for (const message of messages) commit(root, message);
    return root;
  }

  test("passes on Conventional Commits and ignores the base branch", () => {
    passes(branch("feat(core): add a thing", "fix!: remove a thing"), "commits");
  });

  test("passes on a branch with no commit", () => {
    passes(branch(), "commits");
  });

  test("fails on a message that is not a Conventional Commit", () => {
    fails(branch("add a thing", "feat: add another thing"), "commits", /add a thing/);
  });

  test("fails on an unknown commit type", () => {
    fails(branch("wibble: add a thing"), "commits", /wibble/);
  });

  test("fails when the repository has no base branch", () => {
    const root = fixture();
    succeed(root, "git", "init", "--quiet", "--initial-branch=work");
    commit(root, "feat: add a thing");
    fails(root, "commits", /main/);
  });
});

describe("check-once", () => {
  // A branch whose tree passed `just check` before. The worktree ignores each file.
  function checked(message) {
    const root = fixture();
    succeed(root, "git", "init", "--quiet", "--initial-branch=main");
    succeed(root, "git", "commit", "--quiet", "--allow-empty", "-m", "an old message on the base branch");
    succeed(root, "git", "switch", "--quiet", "--create", "work");
    writeFileSync(join(root, ".gitignore"), "*\n");
    succeed(root, "git", "commit", "--quiet", "--allow-empty", "-m", message);
    const tree = run(root, "git", "rev-parse", "HEAD^{tree}").output.trim();
    write(root, { [`.git/lott-checked/${tree}`]: "" });
    return root;
  }

  test("runs only the commit check on a tree that passed before", () => {
    const root = checked("feat: add a thing");
    const { status, output } = run(root, "just", "check-once");
    assert.equal(status, 0, output);
    assert.match(output, /Only the commit check runs/);
  });

  test("runs each check on a changed tree", () => {
    const root = checked("feat: add a thing");
    writeFileSync(join(root, ".gitignore"), "*\n!new.txt\n");
    writeFileSync(join(root, "new.txt"), "a change\n");
    const { output } = run(root, "just", "check-once");
    assert.doesNotMatch(output, /Only the commit check runs/);
  });

  test("still fails on a bad commit message", () => {
    fails(checked("add a thing"), "check-once", /add a thing/);
  });
});

describe("cargo checks", () => {
  const crate = (source) =>
    workspace({}, { "crates/lott-core/src/lib.rs": source });

  test("fmt-check fails on bad format", () => {
    fails(crate("pub  fn f() {}\n"), "fmt-check");
  });

  test("lint fails on a Clippy warning", () => {
    fails(crate("pub fn f(v: bool) -> bool {\n    v == true\n}\n"), "lint", /bool_comparison/);
  });

  test("test fails on a failed test", () => {
    fails(crate("#[test]\nfn broken() {\n    panic!();\n}\n"), "test", /broken/);
  });
});

// Scenario: ci-checkout > Compatible checkout object format > Fetch SHA-256 history
test("CI checkout fetches SHA-256 history", () => {
  const workflow = readFileSync(join(repository, ".github/workflows/check.yml"), "utf8");
  const checkout = workflow.split("- name: Check out the repository")[1].split("- name:")[0];
  const format = checkout.match(/GIT_DEFAULT_HASH: (\w+)/)?.[1] ?? "sha1";
  const remote = fixture();
  succeed(remote, "git", "init", "--quiet", "--object-format=sha256", "--initial-branch=main");
  succeed(remote, "git", "commit", "--quiet", "--allow-empty", "-m", "test: add history");
  const client = fixture();
  const initialized = spawnSync("git", ["init", "--quiet"], {
    cwd: client, env: { ...env, GIT_DEFAULT_HASH: format }, encoding: "utf8",
  });
  assert.equal(initialized.status, 0, initialized.stderr);
  succeed(client, "git", "fetch", remote, "main");
  assert.equal(run(client, "git", "rev-parse", "FETCH_HEAD").output,
    run(remote, "git", "rev-parse", "HEAD").output);
});
