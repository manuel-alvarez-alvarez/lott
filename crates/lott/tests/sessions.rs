//! The `sessions` capability, proved on the `lott` binary in a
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
            "the_session_request_has_the_directory_of_the_run",
            the_session_request_has_the_directory_of_the_run,
        ),
        (
            "an_unanswered_session_request_shows_the_starting_session",
            an_unanswered_session_request_shows_the_starting_session,
        ),
        (
            "the_answer_makes_the_session_ready",
            the_answer_makes_the_session_ready,
        ),
        (
            "a_failed_first_session_shows_the_error",
            a_failed_first_session_shows_the_error,
        ),
        (
            "a_login_error_shows_no_session_failed_text",
            a_login_error_shows_no_session_failed_text,
        ),
        (
            "a_new_try_after_a_failure_keeps_the_draft",
            a_new_try_after_a_failure_keeps_the_draft,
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

// Scenario: sessions > First session > Session in the directory of the run
fn the_session_request_has_the_directory_of_the_run() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session("s1", Some("new.jsonl".into())),
    );
    let mut terminal = fixture.lott();

    let request: Value = serde_json::from_str(&fixture.wait_for_lines("new.jsonl")[0]).unwrap();

    assert_eq!(request["method"], "session/new");
    let cwd = PathBuf::from(request["params"]["cwd"].as_str().expect("a cwd"));
    assert_eq!(
        cwd.canonicalize().unwrap(),
        fixture.dir.path().canonicalize().unwrap()
    );
    quit(&mut terminal);
}

// Scenario: sessions > Session setup states > Agent has not answered
fn an_unanswered_session_request_shows_the_starting_session() {
    let fixture = Fixture::new(Script::new().handshake(agent()).then(Step::Read {
        save: Some("new.jsonl".into()),
    }));
    let mut terminal = fixture.lott();
    fixture.wait_for_lines("new.jsonl");

    wait_for_text(&terminal, "Starting session");

    let screen = terminal.screen().contents();
    assert!(screen.contains("Connected"), "{screen}");
    assert!(screen.contains("Fake Agent"), "{screen}");
    quit(&mut terminal);
}

// Scenario: sessions > First session > Session is ready
fn the_answer_makes_the_session_ready() {
    let fixture = Fixture::new(Script::new().handshake(agent()).new_session("s1", None));
    let mut terminal = fixture.lott();

    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("Fake Agent") && !screen.contains("Starting session")
    });

    quit(&mut terminal);
}

// Scenario: sessions > Session start failure > First session fails
fn a_failed_first_session_shows_the_error() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session_error(-32603, "boom"),
    );
    let mut terminal = fixture.lott();

    wait_for_text(&terminal, "Session failed");

    let screen = terminal.screen().contents();
    assert!(screen.contains("Error -32603: boom"), "{screen}");
    quit(&mut terminal);
}

// The login view of the capability `authentication` is not part of this test.
fn a_login_error_shows_no_session_failed_text() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session_error(-32000, "Authentication required"),
    );
    let mut terminal = fixture.lott();
    // The agent answered when the starting text is gone.
    terminal.wait_until("the start ends", |terminal| {
        !terminal.screen().contents().contains("Starting session")
    });

    assert!(!terminal.screen().contents().contains("Session failed"));
    quit(&mut terminal);
}

// Scenario: sessions > Draft and queue after a setup failure > New try after a failure
fn a_new_try_after_a_failure_keeps_the_draft() {
    let fixture = Fixture::new(
        Script::new()
            .handshake(agent())
            .new_session_error(-32603, "boom")
            .new_session("s2", Some("second.jsonl".into())),
    );
    let mut terminal = fixture.lott();
    terminal.press(b"hello");
    wait_for_text(&terminal, "Session failed");
    wait_for_text(&terminal, "hello");

    terminal.press(b"\x0e");

    fixture.wait_for_lines("second.jsonl");
    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        !screen.contains("Session failed") && screen.contains("hello")
    });
    // The quit key does not quit while the draft holds text.
    terminal.press(b"\x03");
    wait_for_text_gone(&terminal, "hello");
    quit(&mut terminal);
}
