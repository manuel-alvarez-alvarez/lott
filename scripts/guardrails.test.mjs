// Each test runs one recipe of the repository `justfile` on a small fixture.
// The vulnerability check has no test here, because it needs the advisory database.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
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

describe("install script", () => {
  const script = join(repository, "scripts/install.sh");
  const tools = ["cat", "chmod", "cp", "dirname", "ls", "mkdir", "mv", "readlink", "rm"];

  // `cargo` is a stub that logs its arguments and makes a fake program. No test makes a real build.
  function setup({ cargo = true, readlink = true } = {}) {
    const root = mkdtempSync(join(tmpdir(), "lott-install-"));
    roots.push(root);
    const bin = join(root, "bin");
    mkdirSync(bin);
    for (const tool of tools.filter((name) => readlink || name !== "readlink")) {
      const found = spawnSync("sh", ["-c", `command -v ${tool}`], { encoding: "utf8" }).stdout.trim();
      symlinkSync(found, join(bin, tool));
    }
    if (cargo) {
      write(root, {
        "bin/cargo": `#!/bin/sh\necho "$@" >> "${root}/cargo.log"\nmkdir -p "$CARGO_TARGET_DIR/release"\nprintf '#!/bin/sh\\necho built\\n' > "$CARGO_TARGET_DIR/release/lott"\n`,
      });
      chmodSync(join(bin, "cargo"), 0o755);
    }
    const home = join(root, "home");
    mkdirSync(home);
    return { root, bin, home };
  }

  function install({ root, bin, home }, args, extra = {}) {
    const environment = {
      PATH: bin, HOME: home, CARGO_TARGET_DIR: join(root, "target"), ...extra,
    };
    const result = spawnSync("/bin/sh", [script, ...args], { env: environment, encoding: "utf8" });
    return { status: result.status, out: result.stdout, err: result.stderr, both: result.stdout + result.stderr };
  }

  // Scenario: installation > Install from the checkout > Default install
  test("default install builds with --locked and copies to ~/.local/bin", () => {
    const s = setup();
    const r = install(s, []);
    assert.equal(r.status, 0, r.both);
    assert.match(readFileSync(join(s.root, "cargo.log"), "utf8"), /build --release --locked/);
    const target = join(s.home, ".local/bin/lott");
    assert.ok(statSync(target).mode & 0o100, "the program is executable");
    assert.equal(readFileSync(target, "utf8"), readFileSync(join(s.root, "target/release/lott"), "utf8"));
  });

  // Scenario: installation > Install from the checkout > Install with a prefix
  test("--prefix makes the directory and installs into it", () => {
    const s = setup();
    const prefix = join(s.root, "p/bin");
    const r = install(s, ["--prefix", prefix]);
    assert.equal(r.status, 0, r.both);
    assert.ok(statSync(join(prefix, "lott")).mode & 0o100);
  });

  // Scenario: installation > Install warnings and errors > Directory not on PATH
  test("warns when the directory is not on PATH", () => {
    const s = setup();
    const prefix = join(s.root, "off");
    const r = install(s, ["--prefix", prefix]);
    assert.equal(r.status, 0, r.both);
    assert.match(r.err, /warning:.*off is not in PATH/);
  });

  // Scenario: installation > Install warnings and errors > Directory on PATH
  test("prints no PATH warning when the directory is on PATH", () => {
    const s = setup();
    const r = install(s, ["--prefix", s.bin]);
    assert.equal(r.status, 0, r.both);
    assert.doesNotMatch(r.both, /PATH/);
  });

  // Scenario: installation > Install warnings and errors > Cargo missing
  test("fails with a message about cargo when cargo is missing", () => {
    const s = setup({ cargo: false });
    const prefix = join(s.root, "p");
    const r = install(s, ["--prefix", prefix]);
    assert.notEqual(r.status, 0);
    assert.match(r.err, /cargo/);
    assert.equal(existsSync(join(prefix, "lott")), false);
  });

  function installed(s) {
    const prefix = join(s.root, "p");
    assert.equal(install(s, ["--prefix", prefix]).status, 0);
    return prefix;
  }

  function lottFiles(s, state, cache) {
    write(s.root, {
      [`${state}/lott/history.jsonl`]: "",
      [`${cache}/lott/registry.json`]: "",
      [`${state}/other/keep`]: "",
      "home/.config/lott/config.toml": "",
    });
  }

  // Scenario: installation > Uninstall > Uninstall
  test("--uninstall removes only the program and obeys --prefix", () => {
    const s = setup();
    const prefix = installed(s);
    lottFiles(s, "home/.local/state", "home/.cache");
    const r = install(s, ["--uninstall", "--prefix", prefix]);
    assert.equal(r.status, 0, r.both);
    assert.equal(existsSync(join(prefix, "lott")), false);
    for (const path of ["home/.local/state/lott/history.jsonl", "home/.cache/lott/registry.json", "home/.config/lott/config.toml"]) {
      assert.ok(existsSync(join(s.root, path)), path);
    }
  });

  // Scenario: installation > Uninstall > Purge
  test("--uninstall --purge removes the XDG state and cache and keeps the configuration", () => {
    const s = setup();
    const prefix = installed(s);
    lottFiles(s, "xs", "xc");
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: join(s.root, "xc"),
    });
    assert.equal(r.status, 0, r.both);
    assert.equal(existsSync(join(prefix, "lott")), false);
    assert.equal(existsSync(join(s.root, "xs/lott")), false);
    assert.equal(existsSync(join(s.root, "xc/lott")), false);
    assert.ok(existsSync(join(s.root, "xs/other/keep")));
    assert.ok(existsSync(join(s.root, "home/.config/lott/config.toml")));
  });

  // Scenario: installation > Uninstall > Purge with the default directories
  test("--purge falls back to ~/.local/state/lott and ~/.cache/lott", () => {
    const s = setup();
    const prefix = installed(s);
    lottFiles(s, "home/.local/state", "home/.cache");
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix]);
    assert.equal(r.status, 0, r.both);
    assert.equal(existsSync(join(s.root, "home/.local/state/lott")), false);
    assert.equal(existsSync(join(s.root, "home/.cache/lott")), false);
    assert.ok(existsSync(join(s.root, "home/.config/lott/config.toml")));
  });

  // The state directory holds the configuration file, so --purge must refuse and delete nothing.
  function refuses(s, prefix, environment) {
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], environment);
    assert.notEqual(r.status, 0, r.both);
    assert.match(r.err, /configuration path .* reaches .*Nothing was removed/);
    assert.ok(existsSync(join(prefix, "lott")), "the program stays");
    assert.equal(readFileSync(join(s.root, "shared/lott/config.toml"), "utf8"), "keep");
    assert.ok(existsSync(join(s.root, "shared/lott/history.jsonl")), "the state stays");
    assert.ok(existsSync(join(s.root, "xc/lott/registry.json")), "the cache stays");
  }

  function overlapping() {
    const s = setup();
    const prefix = installed(s);
    write(s.root, {
      "shared/lott/config.toml": "keep", "shared/lott/history.jsonl": "", "xc/lott/registry.json": "",
    });
    return { s, prefix, shared: join(s.root, "shared"), cache: join(s.root, "xc") };
  }

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration in the state directory
  test("--purge refuses and deletes nothing when the configuration is in the state directory", () => {
    const { s, prefix, shared, cache } = overlapping();
    refuses(s, prefix, { XDG_CONFIG_HOME: shared, XDG_STATE_HOME: shared, XDG_CACHE_HOME: cache });
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration in the cache directory
  test("--purge refuses and deletes nothing when the configuration is in the cache directory", () => {
    const { s, prefix, shared } = overlapping();
    write(s.root, { "xs/lott/history.jsonl": "" });
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_CONFIG_HOME: shared, XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: shared,
    });
    assert.notEqual(r.status, 0, r.both);
    assert.ok(existsSync(join(prefix, "lott")));
    assert.ok(existsSync(join(s.root, "xs/lott/history.jsonl")));
    assert.equal(readFileSync(join(shared, "lott/config.toml"), "utf8"), "keep");
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration through a symbolic link
  test("--purge refuses when XDG_CONFIG_HOME is a symbolic link to the state directory", () => {
    const { s, prefix, shared, cache } = overlapping();
    symlinkSync(shared, join(s.root, "link"));
    refuses(s, prefix, { XDG_CONFIG_HOME: join(s.root, "link"), XDG_STATE_HOME: shared, XDG_CACHE_HOME: cache });
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration through a symbolic link
  test("--purge refuses when LOTT_CONFIG is a symbolic link to a file in the state directory", () => {
    const { s, prefix, shared, cache } = overlapping();
    mkdirSync(join(s.root, "own"));
    symlinkSync("../shared/lott/config.toml", join(s.root, "own/config.toml"));
    refuses(s, prefix, {
      LOTT_CONFIG: join(s.root, "own/config.toml"), XDG_STATE_HOME: shared, XDG_CACHE_HOME: cache,
    });
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration through a symbolic link
  test("--purge refuses when the state directory is a symbolic link to the configuration directory", () => {
    const { s, prefix, shared, cache } = overlapping();
    symlinkSync(shared, join(s.root, "state-link"));
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_CONFIG_HOME: shared, XDG_STATE_HOME: join(s.root, "state-link"), XDG_CACHE_HOME: cache,
    });
    assert.notEqual(r.status, 0, r.both);
    assert.ok(existsSync(join(prefix, "lott")));
    assert.equal(readFileSync(join(shared, "lott/config.toml"), "utf8"), "keep");
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Link name with an arrow
  test("--purge reads a link whose name holds ' -> ' when readlink is missing", () => {
    const s = setup({ readlink: false });
    const prefix = installed(s);
    write(s.root, {
      "shared/lott/config.toml": "keep", "shared/lott/history.jsonl": "", "xc/lott/registry.json": "",
      "b -> ../shared/lott/config.toml": "decoy",
    });
    mkdirSync(join(s.root, "own"));
    symlinkSync("../shared/lott/config.toml", join(s.root, "own/a -> b"));
    refuses(s, prefix, {
      LOTT_CONFIG: join(s.root, "own/a -> b"), XDG_STATE_HOME: join(s.root, "shared"), XDG_CACHE_HOME: join(s.root, "xc"),
    });
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration link in a purged directory
  test("--purge refuses when LOTT_CONFIG is a link inside the state directory to a file outside", () => {
    const { s, prefix, shared, cache } = overlapping();
    write(s.root, { "own/config.toml": "own" });
    symlinkSync(join(s.root, "own/config.toml"), join(shared, "lott/pointer.toml"));
    refuses(s, prefix, {
      LOTT_CONFIG: join(shared, "lott/pointer.toml"), XDG_STATE_HOME: shared, XDG_CACHE_HOME: cache,
      XDG_CONFIG_HOME: join(s.root, "unused"),
    });
    assert.ok(lstatSync(join(shared, "lott/pointer.toml")).isSymbolicLink(), "the link stays");
    assert.equal(readFileSync(join(s.root, "own/config.toml"), "utf8"), "own");
  });

  // Scenario: installation > Purge refuses an overlapping configuration > State directory as a link
  test("--purge removes the directory that a state link names, and the link", () => {
    const s = setup();
    const prefix = installed(s);
    write(s.root, { "real-state/history.jsonl": "", "xs/keep": "", "xc/lott/registry.json": "" });
    symlinkSync(join(s.root, "real-state"), join(s.root, "xs/lott"));
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: join(s.root, "xc"),
    });
    assert.equal(r.status, 0, r.both);
    assert.equal(existsSync(join(s.root, "real-state")), false);
    assert.throws(() => lstatSync(join(s.root, "xs/lott")), /ENOENT/);
    assert.ok(existsSync(join(s.root, "xs/keep")));
  });

  // Scenario: installation > Purge refuses an overlapping configuration > State directory as a link to the home directory
  test("--purge refuses when the state directory is a link to the home directory", () => {
    const s = setup();
    const prefix = installed(s);
    write(s.root, { "home/notes.txt": "keep", "xs/keep": "" });
    symlinkSync(s.home, join(s.root, "xs/lott"));
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: join(s.root, "xc"), XDG_CONFIG_HOME: join(s.root, "cfg"),
    });
    assert.notEqual(r.status, 0, r.both);
    assert.match(r.err, /home directory.*Nothing was removed/);
    assert.equal(readFileSync(join(s.home, "notes.txt"), "utf8"), "keep");
    assert.ok(existsSync(join(prefix, "lott")));
  });

  // Scenario: installation > Purge through a directory link > State directory as a link to the root
  test("--purge refuses when the state directory is a link to the root", () => {
    const s = setup();
    const prefix = installed(s);
    // A stub rm logs each call and removes nothing, so a broken guard cannot touch the root.
    rmSync(join(s.bin, "rm"));
    write(s.root, { "bin/rm": `#!/bin/sh\necho "$@" >> "${s.root}/rm.log"\n`, "xs/keep": "" });
    chmodSync(join(s.bin, "rm"), 0o755);
    symlinkSync("/", join(s.root, "xs/lott"));
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: join(s.root, "xc"), XDG_CONFIG_HOME: join(s.root, "cfg"),
    });
    assert.notEqual(r.status, 0, r.both);
    assert.match(r.err, /would remove \/\. Nothing was removed/);
    assert.equal(existsSync(join(s.root, "rm.log")), false, "the script called rm");
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Configuration outside the purged directories
  test("--purge removes the state and cache when the configuration is elsewhere", () => {
    const { s, prefix, cache } = overlapping();
    write(s.root, { "xs/lott/history.jsonl": "" });
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_CONFIG_HOME: join(s.root, "shared"), XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: cache,
    });
    assert.equal(r.status, 0, r.both);
    assert.equal(existsSync(join(s.root, "xs/lott")), false);
    assert.equal(existsSync(join(cache, "lott")), false);
    assert.equal(readFileSync(join(s.root, "shared/lott/config.toml"), "utf8"), "keep");
  });

  // Scenario: installation > Purge refuses an overlapping configuration > Purge with a newline in a name
  test("--purge removes only the files in the purged directories when a name has a newline", () => {
    const s = setup();
    const prefix = installed(s);
    const outside = join(s.root, "outside.txt");
    write(s.root, { "outside.txt": "keep", "xs/lott/history.jsonl": "" });
    // The directory name ends in a newline. The next path component then looks like an absolute path.
    const nested = `${join(s.root, "xs/lott")}/a\n${outside}`;
    mkdirSync(dirname(nested), { recursive: true });
    writeFileSync(nested, "");
    const r = install(s, ["--uninstall", "--purge", "--prefix", prefix], {
      XDG_STATE_HOME: join(s.root, "xs"), XDG_CACHE_HOME: join(s.root, "xc"),
    });
    assert.equal(r.status, 0, r.both);
    assert.equal(readFileSync(outside, "utf8"), "keep");
    assert.equal(existsSync(join(s.root, "xs/lott")), false);
  });

  // Scenario: installation > Install from the checkout > Relative target directory
  test("a relative CARGO_TARGET_DIR is read from the checkout, not the current directory", () => {
    const s = setup();
    mkdirSync(join(s.root, "elsewhere"));
    const prefix = join(s.root, "p");
    // The stub builds in the checkout, so the test removes that directory.
    const relative = `target-test-${process.pid}`;
    roots.push(join(repository, relative));
    const result = spawnSync("/bin/sh", [script, "--prefix", prefix], {
      cwd: join(s.root, "elsewhere"),
      env: { PATH: s.bin, HOME: s.home, CARGO_TARGET_DIR: relative },
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stdout + result.stderr);
    assert.ok(statSync(join(prefix, "lott")).mode & 0o100);
  });

  test("--purge without --uninstall is a usage error and removes nothing", () => {
    const s = setup();
    lottFiles(s, "home/.local/state", "home/.cache");
    const r = install(s, ["--purge"]);
    assert.notEqual(r.status, 0);
    assert.match(r.err, /Usage:/);
    assert.ok(existsSync(join(s.root, "home/.local/state/lott/history.jsonl")));
  });

  // Scenario: installation > Usage > Help
  test("--help prints the usage and succeeds", () => {
    const r = install(setup({ cargo: false }), ["--help"]);
    assert.equal(r.status, 0, r.both);
    assert.match(r.out, /Usage:.*install\.sh/);
  });

  // Scenario: installation > Usage > Unknown option
  test("an unknown option prints the usage and fails", () => {
    const r = install(setup(), ["--bogus"]);
    assert.notEqual(r.status, 0);
    assert.match(r.err, /Usage:/);
  });
});
