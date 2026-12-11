# Testing

This page tells how the tests are laid out, how to run a part of them, and how a test waits.
[Guardrails](guardrails.md) tells what `just check` runs.

## Layout

Each crate builds its integration tests as one or two test binaries.
One binary links the crate once, so a change builds far less than one binary per file.

| Directory | Binary | Harness | Holds |
| --- | --- | --- | --- |
| `crates/<crate>/tests/it/` | `it` | The standard harness | The tests that use `#[test]`. |
| `crates/<crate>/tests/agent/` | `agent` | Its own `main`, with `libtest-mimic` | The tests that start the test binary again as the fake agent or as a helper process. |
| `crates/<crate>/tests/common/` | None | None | The module that the two binaries of the crate share. |

Only `lott` and `lott-acp` have an `agent` binary.

### Add a test file

1. Write `tests/it/<module>.rs`, or `tests/agent/<module>.rs` for a test that needs the own `main`.
2. Add `mod <module>;` to the `main.rs` of that directory.
3. In `tests/agent/`, give the module a `pub fn trials() -> Vec<Trial>`, and add `<module>::trials()` to `main`.
   Make each trial with `test_trial!`, or with `in_both_versions` and `in_v1_only` of `common`.
   They put the module name before the name of the trial.
4. A helper mode of the binary, such as the fake agent, goes at the start of `main` in `tests/agent/main.rs`.

### Start a process in a test terminal

In `lott`, make the command with `common::command`, not `CommandBuilder::new`.
It removes the variables that name the terminal that runs the tests, such as `TERM_PROGRAM=ghostty`, and sets `TERM=xterm-256color`.
It also removes the colour variables of that terminal, such as `NO_COLOR`.
Without it, a test sees the icons, the colours and the methods of that terminal, and fails in one terminal and passes in CI.
A test that names a terminal sets the variable after the call.

### Leave no process behind

A test must not leave a process that runs after it ends.

- The drop of a `Terminal` sends `SIGHUP`, so that `lott` stops its agent. After 5 seconds it kills `lott`. It then waits for the exit.
- The fake agent exits with status 125 when the process that started it ends. On Linux, it also gets `SIGKILL` when the thread that started it ends.
- A `WaitForFile` step of the fake agent ends after 60 seconds with status 124. `LOTT_FAKE_AGENT_WAIT_LIMIT_MS` sets a shorter limit.
- A thread that starts the fake agent on Linux must run until the agent can stop. `lott` starts each agent from one thread that runs until it exits.

The `test-fixtures` spec in `openspec/` states these rules, and its scenarios name the tests.

## Gallery tests

`crates/lott-tui/tests/it/gallery.rs` tests the gallery of [Gallery](gallery.md).
Most tests draw the scenes in memory with `lott_tui::gallery`. The tests of the command run the example program `gallery` with `--out` set to a temporary directory.
Cargo builds the example for the tests of `lott-tui`, and the tests find it beside the test binary.
A scene needs a test only for its text: `each_scene_draws_its_text` draws each scene of the code, so a new scene is in it with no new test.

## Run a part of the tests

The name of a test starts with its module: `keymap::a_changed_key_is_the_key_of_its_hint`.
In `tests/agent/`, the protocol version follows: `sessions::v1::a_failed_first_session_shows_the_error`.

| To run | Command |
| --- | --- |
| One module | `cargo nextest run -p <crate> <module>::` |
| One test | `cargo nextest run -p <crate> <module>::<test>` |
| The tests of one crate | `cargo nextest run -p <crate>` |
| Each check, once before a commit | `just check-once` |

## Shared build cache

Each worktree has its own `target/`. [sccache](https://github.com/mozilla/sccache) gives them one cache of compiled dependencies, so a new worktree does not build them again.
Set it once for each machine, in `~/.cargo/config.toml`:

```toml
[build]
rustc-wrapper = "sccache"
```

The setting is not in the repository, because one sccache server serves each project of the machine, and a client of another version cannot use it.
`sccache --show-stats` shows the hits.
The cache does not hold the workspace crates of an incremental build. Cargo builds them in each worktree.

## Waits

A test waits for an event, never for a fixed time.
The rule is in [AGENTS.md](../AGENTS.md#tests-wait-for-events).

- `Terminal::wait_until` checks its condition at each new output of the process.
- `Terminal::wait_at_most` waits as `wait_until` does, and returns `false` at its limit, for a test that acts when nothing came.
- A key guard, such as the 400 ms of a permission dialog, ignores input.
  Send the input again until its effect shows, as `click_after_the_key_guard` does in `terminal_features.rs`.
- To show that an input did nothing, send a second input whose effect shows, and check that the first left no trace before it.

These races made tests fail in CI. Each wait goes to the state that the test reads:

| Race | Wait for |
| --- | --- |
| A line shows, and the lines after it are still on their way. | The lines that the test reads, with their line breaks. `lines_after` in `screen_reader.rs` does it. |
| A heading of a frame shows, and the rest of the frame is still on its way. | The text that the test reads, or a second frame after an input. |
| The fake agent saved a request, and its answer is still on its way. | The effect of the answer on the screen, such as `Done in` or `Session ready`. |
| A file exists, and its line is still on its way. | The line break at the end of the file. |
| The screen of a test replays the old frames at a new size. | The output after the resize: `lott` clears the screen. |
| The two versions of a test run at the same time, so a process list shows the process of the other version. | A command line that is the own one of the run, as `unique_sleep` in `shell_commands.rs` makes. |
