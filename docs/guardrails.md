# Guardrails

One command runs the eight local checks:

```sh
just check
```

The command stops at the first check that fails.
Each failure message states the rule and the fix.

## Tools

`mise.toml` pins the tools. `rust-toolchain.toml` pins Rust.
Install [rustup](https://rustup.rs) and [mise](https://mise.jdx.dev).
Then run these commands from the repository root:

```sh
mise trust
mise install
mise exec -- just check
```

If your shell activates mise, run `just check` directly.
The dependency check downloads the advisory database, so it needs a network connection.

## Checks

| Check | Recipe | Rule | Fix |
| --- | --- | --- | --- |
| Format | `just fmt-check` | Rust code has the rustfmt format. | Run `cargo fmt --all`. |
| Lint | `just lint` | Clippy gives no warning. | Correct the code at each location that Clippy shows. |
| Tests | `just test` | Each test of the crates, each documentation test and each guardrail test passes. | Correct the code or the test that failed. |
| Specs | `just spec` | Each OpenSpec change and spec is valid in strict mode. | Correct each item that the validator shows. See [Spec workflow](spec-workflow.md). |
| Layers | `just layers` | Each crate obeys the [layer rules](#layer-rules). | Remove or move the dependency that the message names. |
| Dependencies | `just deps` | No dependency has a security advisory or a licence outside the allow-list. | See [Dependencies](#dependencies). |
| Links | `just links` | Each relative link in a Markdown page points to a file and heading that exist. | Correct the path or the heading of each link in the list. |
| Commits | `just commits` | Each commit message on the branch follows Conventional Commits. | Reword each commit in the list. See [Commits](#commits). |

## Check once for each tree

`just check-once` runs `just check` and then records the tree in `.git/lott-checked/`.
The tree is the tree of the files in the worktree, with each change, as the next commit would hold it.
So a check before a commit counts for that commit. Each worktree of the repository shares the records.
A tree that has a record runs only the commit check, because a squash changes the messages and keeps the tree.
A rebase onto a new base changes the tree, so each check runs again.
See [AGENTS.md](../AGENTS.md#test-loop).

## Tests

`just test` runs the tests of the crates with [cargo-nextest](https://nexte.st). It runs each test in its own process.
nextest does not run documentation tests, so `cargo test --doc` runs them.
[Testing](testing.md) tells how the tests are laid out and how to run a part of them.

## Layer rules

| Crate | Workspace crates that it can use |
| --- | --- |
| `lott-core` | None, not even for tests. |
| `lott-acp` | `lott-core`, which it must use. |
| `lott-host` | `lott-core`, which it must use. |
| `lott-tui` | `lott-core`, which it must use. |
| `lott` | `lott-core`, `lott-acp`, `lott-host` and `lott-tui`. |
| `lott-fake-agent` | No limit. |

- The example program `gallery` of `lott-tui` has no rule of its own. It belongs to `lott-tui`, so the rules of `lott-tui` hold for it. [Gallery](gallery.md) tells what it does.
- `lott-fake-agent` is test support. Another crate, except `lott-core`, can put it in `[dev-dependencies]`.
- Only `lott-acp` and `lott-fake-agent` can depend on the ACP SDK (`agent-client-protocol` and `agent-client-protocol-*`).
- Only `lott-tui` can depend on Ratatui (`ratatui` and `ratatui-*`) or Crossterm (`crossterm` and `crossterm-*`).
- These two rules also apply to a library that arrives through an outside crate.
- Each new workspace crate needs a rule in `scripts/check-layers.mjs` and on this page.

## Dependencies

[cargo-deny](https://embarkstudios.github.io/cargo-deny/) runs two parts of this check.

| Part | Recipe | Rule | Fix |
| --- | --- | --- | --- |
| Advisories | `just advisories` | No dependency has a security advisory. | Update the dependency with `cargo update`, or replace it. |
| Licences | `just licences` | Each dependency has a licence in the allow-list of `deny.toml`. | Replace the dependency. |

The advisories include known vulnerabilities and crates that have no maintainer.
The licence part also checks test and build dependencies.
Add a licence to the allow-list only if Apache-2.0 distribution permits it.
Use category A of the [ASF licence list](https://www.apache.org/legal/resolved.html).

## Links

The check reads each Markdown page that Git does not ignore.
It does not check links to outside sites.

## Commits

Write each message as `type(scope): subject`. The scope is optional.
The types are `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style` and `test`.

The check reads each commit that is not on `main` or `origin/main`.
It ignores merge commits. It fails a `fixup!` or `squash!` commit.

- To reword the last commit, run `git commit --amend`.
- To reword an older commit, run `git rebase -i main`.

## Continuous integration

The workflow `.github/workflows/check.yml` runs `just check` on Linux and macOS.
It runs on each pull request and on each push to `main`.
It installs the tools that `mise.toml` names, and the Rust toolchain that `rust-toolchain.toml` pins.
Checkout initializes Git with SHA-256 to match the remote repository.
Each outside action in the workflow is pinned to one commit.

Each pull request uses `.github/pull_request_template.md`.
It asks for the OpenSpec change, its scenarios and the result of `just check`.

## Guardrail tests

`scripts/guardrails.test.mjs` runs the recipes on small fixtures.
It has no test for the advisories, because they need the advisory database.
It also tests `scripts/install.sh` with a stub `cargo`, so that no test makes a release build.
When you change a check, change its tests.
