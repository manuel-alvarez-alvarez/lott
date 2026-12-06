//! The `prompt-turn` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use common::{QUIT, Terminal};
use libtest_mimic::{Arguments, Trial};
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, initialize_result};
use portable_pty::CommandBuilder;
use serde_json::Value;

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[(&str, fn())] = &[
        (
            "enter_sends_the_prompt_and_the_row_shows_working",
            enter_sends_the_prompt_and_the_row_shows_working,
        ),
        (
            "a_finished_turn_clears_the_status_row",
            a_finished_turn_clears_the_status_row,
        ),
        (
            "esc_sends_the_cancel_and_the_row_shows_interrupting",
            esc_sends_the_cancel_and_the_row_shows_interrupting,
        ),
        (
            "a_draft_after_the_agent_exited_shows_the_reason",
            a_draft_after_the_agent_exited_shows_the_reason,
        ),
    ];
    let trials = tests
        .iter()
        .map(|&(name, test)| {
            Trial::test(name, move || {
                test();
                Ok(())
            })
        })
        .collect();
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}

/// A directory for one test, with the link `bin/fake-agent` and the files of the agent.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new(script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Start `lott -- <dir>/bin/fake-agent` in the directory of the fixture.
    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let terminal = Terminal::start(command);
        // A fast agent can replace the start view before a first screen shows.
        terminal.wait_until("the full screen opens", |terminal| {
            terminal.screen().alternate_screen()
        });
        terminal
    }

    fn wait_for_lines(&self, name: &str) -> Vec<String> {
        let path = self.path(name);
        let start = Instant::now();
        while lines(&path).is_empty() {
            assert!(start.elapsed() < Duration::from_secs(10), "timeout: {name}");
            thread::sleep(Duration::from_millis(10));
        }
        lines(&path)
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        terminal.screen().contents().contains(text)
    });
}

fn wait_for_text_gone(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen hides {text:?}"), |terminal| {
        !terminal.screen().contents().contains(text)
    });
}

fn quit(terminal: &mut Terminal) {
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

/// The session ID and the text of the one text block of a `session/prompt`
/// request line.
fn prompt_of(line: &str) -> (String, String) {
    let request: Value = serde_json::from_str(line).unwrap();
    assert_eq!(request["method"], "session/prompt", "{line}");
    let blocks = request["params"]["prompt"].as_array().expect("blocks");
    assert_eq!(blocks.len(), 1, "one text block: {line}");
    (
        request["params"]["sessionId"].as_str().unwrap().to_owned(),
        blocks[0]["text"].as_str().unwrap().to_owned(),
    )
}

/// Start `lott` and wait until the session `s1` is ready.
fn ready(fixture: &Fixture) -> Terminal {
    let terminal = fixture.lott();
    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("Fake Agent") && !screen.contains("Starting session")
    });
    terminal
}

// Scenario: prompt-turn > Submit in an idle session > Send a prompt
fn enter_sends_the_prompt_and_the_row_shows_working() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(Some("prompt.jsonl".into()))
            .then(Step::WaitForFile {
                path: "gate".into(),
            })
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"fix the test\r");

    let line = &fixture.wait_for_lines("prompt.jsonl")[0];

    assert_eq!(
        prompt_of(line),
        ("s1".to_owned(), "fix the test".to_owned())
    );
    wait_for_text(&terminal, "Working");
    wait_for_text_gone(&terminal, "fix the test");
    std::fs::write(fixture.path("gate"), "").unwrap();
    wait_for_text_gone(&terminal, "Working");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Status row > Status table
fn a_finished_turn_clears_the_status_row() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .then(Step::WaitForFile {
                path: "gate".into(),
            })
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_text(&terminal, "Working");
    wait_for_text(&terminal, "Esc to interrupt");

    std::fs::write(fixture.path("gate"), "").unwrap();

    wait_for_text_gone(&terminal, "Working");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Interrupt of a turn > Interrupt a running turn
fn esc_sends_the_cancel_and_the_row_shows_interrupting() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .then(Step::Read {
                save: Some("cancel.jsonl".into()),
            })
            .then(Step::WaitForFile {
                path: "gate".into(),
            })
            .end_turn("cancelled"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_text(&terminal, "Working");

    terminal.press(b"\x1b");

    let cancel: Value = serde_json::from_str(&fixture.wait_for_lines("cancel.jsonl")[0]).unwrap();
    assert_eq!(cancel["method"], "session/cancel");
    assert_eq!(cancel["params"]["sessionId"], "s1");
    wait_for_text(&terminal, "Interrupting");
    assert!(!terminal.screen().contents().contains("Esc to interrupt"));
    std::fs::write(fixture.path("gate"), "").unwrap();
    wait_for_text_gone(&terminal, "Interrupting");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Sessions that take no prompt > Agent exited
fn a_draft_after_the_agent_exited_shows_the_reason() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::WaitForFile {
                path: "gate".into(),
            })
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = ready(&fixture);
    std::fs::write(fixture.path("gate"), "").unwrap();
    wait_for_text(&terminal, "The agent exited");

    terminal.press(b"hello\r");

    wait_for_text(&terminal, "The session is disconnected");
    assert!(terminal.screen().contents().contains("hello"));
    // The quit key does not quit while the draft holds text.
    terminal.press(b"\x03");
    wait_for_text_gone(&terminal, "hello");
    quit(&mut terminal);
}
