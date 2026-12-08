# 0015: A fast test loop

- Status: accepted
- Date: 2026-12-08

## Decision

On 2026-12-08 the user accepted these changes, which make each task spend less time on tests:

1. An agent runs only the tests of the crate and module that it changes while it develops.
   It runs `just check-once` once, before it commits.
2. A review or a merge also runs `just check-once`. A tree that passed `just check` before runs only the commit check.
3. `just test` runs the tests with [cargo-nextest](https://nexte.st), which runs each test in its own process, in parallel.
4. A test waits for an event, never for a fixed time.
5. Each crate builds its integration tests as one binary, or as two when some tests need their own `main`.
6. Each worktree shares one cache of compiled dependencies through [sccache](https://github.com/mozilla/sccache), which each machine sets in its Cargo configuration.

[Testing](../testing.md) tells how the tests are laid out and run. [Guardrails](../guardrails.md) tells what `just check-once` does.

## Evidence

- Each test file was its own binary, so a change linked each crate again for each file.
- A task ran the full suite in develop, in review and in merge, on the same tree.
- `cargo test` runs one binary at a time. nextest runs the tests of each binary in parallel.

## Rejected options

| Option | Reason |
| --- | --- |
| A shared `CARGO_TARGET_DIR` for each worktree | Cargo locks the directory, so parallel worktrees wait for each other, and two branches rebuild each other's crates. |
| sccache in `mise.toml` | Its version can differ from the sccache server of the machine, and a client of another version cannot use that server. |
| One binary for each crate, with the standard tests in `libtest-mimic` | The standard tests would lose `#[test]`. Two binaries keep it. |
