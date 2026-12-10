//! The `tool-calls` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.

use std::ffi::OsStr;
use std::path::PathBuf;

use crate::common::{QUIT, Terminal, Version, VersionTest, in_both_versions, in_v1_only};
use libtest_mimic::Trial;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, initialize_result, tool_call_update_message};
use serde_json::{Value, json};

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    // Only v1: these scenarios name the stop reason of the `session/prompt`
    // response, which v2 does not have (acp-v2, Turn of version 2).
    let v1_only: &[VersionTest] = &[
        (
            "a_tool_call_in_progress_at_the_turn_end_is_stopped",
            a_tool_call_in_progress_at_the_turn_end_is_stopped,
        ),
        (
            "an_interrupted_turn_cancels_the_open_tool_call",
            an_interrupted_turn_cancels_the_open_tool_call,
        ),
        (
            "an_update_after_the_end_of_the_turn_changes_the_tool_call_again",
            an_update_after_the_end_of_the_turn_changes_the_tool_call_again,
        ),
    ];
    let tests: &[VersionTest] = &[(
        "the_agent_exit_stops_the_tool_call_and_ends_the_terminal",
        the_agent_exit_stops_the_tool_call_and_ends_the_terminal,
    )];
    let mut trials = in_both_versions(module_path!(), tests);
    trials.extend(in_v1_only(module_path!(), v1_only));
    trials
}

/// A directory for one test, with the link `bin/fake-agent` and the script.
struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Start `lott -- <dir>/bin/fake-agent` in the directory of the fixture,
    /// and wait until the session is ready.
    /// The configuration file has compact detail: the scenarios name no detail.
    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let config = self.path("config.toml");
        std::fs::write(&config, "[transcript]\ndetail = \"compact\"\n").unwrap();
        let args: [&OsStr; 4] = [
            "--config".as_ref(),
            config.as_os_str(),
            "--".as_ref(),
            agent.as_os_str(),
        ];
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let terminal = Terminal::start(command);
        terminal.wait_until("the session is ready", |terminal| {
            let screen = terminal.screen().contents();
            screen.contains("Fake Agent") && !screen.contains("Starting session")
        });
        terminal
    }
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        terminal.screen().contents().contains(text)
    });
}

/// Wait until the row of `title` has shown two frames of the spinner.
fn wait_for_spinner(terminal: &Terminal, title: &str) {
    const FRAMES: &str = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏";
    let seen = std::cell::RefCell::new(std::collections::HashSet::new());
    terminal.wait_until(
        &format!("the row {title:?} has a moving spinner"),
        |terminal| {
            // The spinner is the status icon at the right edge of the row.
            let screen = terminal.screen().contents();
            for frame in FRAMES.chars() {
                if has_status(&screen, title, frame) {
                    seen.borrow_mut().insert(frame);
                }
            }
            seen.borrow().len() >= 2
        },
    );
}

/// Whether a row of `screen` has `title` and ends with the status icon `icon`.
fn has_status(screen: &str, title: &str, icon: char) -> bool {
    screen
        .lines()
        .any(|row| row.contains(title) && row.trim_end().ends_with(icon))
}

/// Wait until the row of `title` ends with the status icon `icon`.
fn wait_for_status(terminal: &Terminal, title: &str, icon: char) {
    terminal.wait_until(
        &format!("the row {title:?} ends with {icon:?}"),
        |terminal| has_status(&terminal.screen().contents(), title, icon),
    );
}

fn quit(terminal: &mut Terminal) {
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

/// A script with a turn that has one tool call in progress.
fn working() -> Script {
    Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(None)
        .tool_call("s1", "t1", "Work", "in_progress")
}

// Scenario: tool-calls > Stale tool calls at the end of a v1 turn > Turn ends with a tool call in progress
fn a_tool_call_in_progress_at_the_turn_end_is_stopped(version: Version) {
    let fixture = Fixture::new(version, working().wait_for("gate").end_turn("end_turn"));
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_spinner(&terminal, "Work");

    std::fs::write(fixture.path("gate"), "").unwrap();

    wait_for_status(&terminal, "Work", '◌');
    quit(&mut terminal);
}

// Scenario: tool-calls > Stale tool calls at the end of a v1 turn > Interrupted turn
fn an_interrupted_turn_cancels_the_open_tool_call(version: Version) {
    let fixture = Fixture::new(
        version,
        working()
            .then(Step::Read { save: None })
            .end_turn("cancelled"),
    );
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_spinner(&terminal, "Work");

    terminal.press(b"\x1b");

    wait_for_status(&terminal, "Work", '⊘');
    // The turn ends after the interrupt; quit then, when no session still works.
    wait_for_text(&terminal, "Interrupted · ");
    quit(&mut terminal);
}

// Scenario: tool-calls > Stale tool calls at the end of a v1 turn > Update after the end of the turn
fn an_update_after_the_end_of_the_turn_changes_the_tool_call_again(version: Version) {
    let fixture = Fixture::new(
        version,
        working()
            .end_turn("end_turn")
            .wait_for("gate")
            .tool_call_update("s1", "t1", json!({ "status": "completed" })),
    );
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_status(&terminal, "Work", '◌');

    std::fs::write(fixture.path("gate"), "").unwrap();

    wait_for_status(&terminal, "Work", '✓');
    quit(&mut terminal);
}

// Scenario: tool-calls > Tool calls when the agent exits > Agent exits during a command
fn the_agent_exit_stops_the_tool_call_and_ends_the_terminal(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .then(Step::Write {
                line: tool_call_update_message(
                    "s1",
                    "t1",
                    json!({
                        "title": "Run",
                        "status": "in_progress",
                        "content": [{ "type": "terminal", "terminalId": "term1" }],
                        "_meta": { "terminal_info": { "terminal_id": "term1" } },
                    }),
                ),
            })
            .wait_for("gate")
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_spinner(&terminal, "Run");

    std::fs::write(fixture.path("gate"), "").unwrap();

    wait_for_status(&terminal, "Run", '◌');
    // Ctrl+O shows the full detail, where the terminal shows its end.
    terminal.press(b"\x0f");
    wait_for_text(&terminal, "ended");
    quit(&mut terminal);
}
