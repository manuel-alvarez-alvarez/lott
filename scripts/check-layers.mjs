// Check the layer rules between the crates of the workspace.
// `docs/guardrails.md` states the rules.
import { spawnSync } from "node:child_process";

// For each crate: the workspace crates that it can use, and those that it must use.
const crates = {
  "lott-core": { can: [], must: [] },
  "lott-acp": { can: ["lott-core"], must: ["lott-core"] },
  "lott-host": { can: ["lott-core"], must: ["lott-core"] },
  "lott-tui": { can: ["lott-core"], must: ["lott-core"] },
  lott: { can: ["lott-core", "lott-acp", "lott-host", "lott-tui"], must: [] },
  // Test support. The rules do not limit the workspace crates that it uses.
  "lott-fake-agent": { can: null, must: [] },
};
const testSupport = "lott-fake-agent";

// Outside crates that only some layers can use.
const restricted = [
  {
    library: "the ACP SDK",
    matches: /^agent-client-protocol([-_]|$)/,
    owners: ["lott-acp", "lott-fake-agent"],
  },
  { library: "Ratatui", matches: /^ratatui([-_]|$)/, owners: ["lott-tui"] },
  { library: "Crossterm", matches: /^crossterm([-_]|$)/, owners: ["lott-tui"] },
];

const result = spawnSync(
  "cargo",
  ["metadata", "--format-version=1", "--all-features", "--locked"],
  { encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
);
if (result.status !== 0) {
  console.error(
    "\nCheck failed.\nRule: Cargo can read the dependency graph, and Cargo.lock is current.\n" +
      "Fix: Correct the error that Cargo shows. Then commit Cargo.lock.",
  );
  process.exit(1);
}

const metadata = JSON.parse(result.stdout);
const names = new Map(metadata.packages.map((p) => [p.id, p.name]));
const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
const members = new Set(metadata.workspace_members);
const violations = [];

function violation(message, rule, fix) {
  violations.push(`${message}\nRule: ${rule}\nFix: ${fix}`);
}

for (const member of members) {
  const crate = names.get(member);
  const layer = crates[crate];
  if (!layer) {
    violation(
      `${crate} has no layer rule.`,
      "Each workspace crate has a layer rule.",
      "Add the crate to scripts/check-layers.mjs and to docs/guardrails.md.",
    );
    continue;
  }

  const direct = nodes.get(member).deps;
  for (const { pkg, dep_kinds: kinds } of direct) {
    if (!members.has(pkg) || !layer.can) continue;
    const dependency = names.get(pkg);
    if (layer.can.includes(dependency)) continue;
    // `lott-core` uses no workspace crate, not even for tests.
    const forTests = kinds.every(({ kind }) => kind === "dev");
    if (dependency === testSupport && crate !== "lott-core") {
      if (!forTests) {
        violation(
          `${crate} depends on ${dependency} outside tests.`,
          `${testSupport} is test support. Another crate can depend on it for tests only.`,
          `Move ${dependency} to [dev-dependencies] of ${crate}.`,
        );
      }
      continue;
    }
    const allowed = layer.can.length ? `only ${layer.can.join(", ")}` : "no workspace crate";
    violation(
      `${crate} depends on ${dependency}.`,
      `${crate} can depend on ${allowed}.`,
      `Remove ${dependency} from ${crate}, or move the code to a layer that can use it.`,
    );
  }

  for (const required of layer.must) {
    const found = direct.some(
      ({ pkg, dep_kinds: kinds }) =>
        names.get(pkg) === required && kinds.some(({ kind }) => kind === null),
    );
    if (!found) {
      violation(
        `${crate} does not depend on ${required}.`,
        `${crate} depends on ${required}.`,
        `Add ${required} to [dependencies] of ${crate}.`,
      );
    }
  }

  // Follow outside crates too, because one of them can bring in a restricted library.
  // Stop at workspace crates. Each of them has its own rule.
  const paths = direct.map(({ pkg }) => [pkg]);
  const seen = new Set();
  for (const path of paths) {
    const id = path.at(-1);
    if (members.has(id) || seen.has(id)) continue;
    seen.add(id);
    const name = names.get(id);
    const rule = restricted.find(({ matches }) => matches.test(name));
    if (!rule) {
      for (const { pkg } of nodes.get(id).deps) paths.push([...path, pkg]);
    } else if (!rule.owners.includes(crate)) {
      violation(
        `${crate} depends on ${path.map((step) => names.get(step)).join(" -> ")}.`,
        `Only ${rule.owners.join(" and ")} can depend on ${rule.library}.`,
        `Remove the dependency from ${crate}, or move the code to ${rule.owners[0]}.`,
      );
    }
  }
}

if (violations.length) {
  console.error(`Check failed.\n\n${violations.join("\n\n")}`);
  process.exit(1);
}
