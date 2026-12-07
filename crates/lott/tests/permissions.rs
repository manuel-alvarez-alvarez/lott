//! The `permissions` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent. The tests read the messages that
//! `lott` sent from the file that the fake agent saves them to. Each test runs
//! in ACP v1 and in ACP v2.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use common::{QUIT, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Arguments;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, initialize_result};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
        (
            "the_answer_of_the_user_is_the_response_to_the_request",
            the_answer_of_the_user_is_the_response_to_the_request,
        ),
        (
            "esc_interrupts_the_turn_and_cancels_the_request",
            esc_interrupts_the_turn_and_cancels_the_request,
        ),
        (
            "the_agent_can_withdraw_an_open_request",
            the_agent_can_withdraw_an_open_request,
        ),
    ];
    libtest_mimic::run(&Arguments::from_args(), in_both_versions(tests)).exit_code()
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
    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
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

    /// The JSON lines that the fake agent saved.
    fn saved(&self, name: &str) -> Vec<Value> {
        std::fs::read_to_string(self.path(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a JSON line"))
            .collect()
    }
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        terminal.screen().contents().contains(text)
    });
}

fn wait_for_lines(fixture: &Fixture, name: &str, count: usize) {
    for _ in 0..1000 {
        if fixture.saved(name).len() >= count {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the agent did not save {count} lines to {name}");
}

fn quit(terminal: &mut Terminal) {
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

/// A script with a turn and a request with the ID 7 for the tool call `t1`.
/// The agent saves each message of `lott` that follows to `saved`.
fn asking(fixture_dir: &std::path::Path, reads: usize) -> Script {
    let saved = fixture_dir.join("saved");
    let options = json!([
        { "optionId": "allow-once", "name": "Yes", "kind": "allow_once" },
        { "optionId": "reject", "name": "No", "kind": "reject_once" },
    ]);
    let mut script = Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(None)
        .request_permission(
            7,
            "s1",
            json!({ "toolCallId": "t1", "title": "Write a.txt", "kind": "edit" }),
            options,
        );
    for _ in 0..reads {
        script = script.read_line(Some(saved.clone()));
    }
    script
}

/// Wait for the dialog, and then for the key guard to end.
fn wait_for_dialog(terminal: &Terminal) {
    wait_for_text(terminal, "Permission · Write a.txt");
    std::thread::sleep(Duration::from_millis(600));
}

// Scenario: permissions > Answer > Answer on the wire
fn the_answer_of_the_user_is_the_response_to_the_request(version: Version) {
    let fixture = Fixture::new(version, Script::new());
    asking(fixture.dir.path(), 1)
        // The response of `lott` is the last message that the agent read, so
        // the end of the turn names the prompt.
        .then(Step::RespondFor {
            method: "session/prompt".to_owned(),
            result: json!({ "stopReason": "end_turn" }),
        })
        .write_to(&fixture.path("script.json"));
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_dialog(&terminal);

    terminal.press(b"1");

    wait_for_lines(&fixture, "saved", 1);
    let response = &fixture.saved("saved")[0];
    assert_eq!(response["id"], 7);
    assert_eq!(
        response["result"],
        json!({ "outcome": { "outcome": "selected", "optionId": "allow-once" } })
    );
    terminal.wait_until("the dialog closes", |terminal| {
        !terminal
            .screen()
            .contents()
            .contains("Permission · Write a.txt")
    });
    quit(&mut terminal);
}

// Scenario: permissions > Esc interrupts the turn > Esc in a dialog
fn esc_interrupts_the_turn_and_cancels_the_request(version: Version) {
    let fixture = Fixture::new(version, Script::new());
    asking(fixture.dir.path(), 2).write_to(&fixture.path("script.json"));
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_dialog(&terminal);

    terminal.press(b"\x1b");

    wait_for_lines(&fixture, "saved", 2);
    let lines = fixture.saved("saved");
    let cancel = lines
        .iter()
        .find(|line| line["method"] == "session/cancel")
        .expect("lott sent session/cancel");
    assert_eq!(cancel["params"]["sessionId"], "s1");
    let response = lines
        .iter()
        .find(|line| line["id"] == 7)
        .expect("lott answered the request");
    assert_eq!(
        response["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
    terminal.wait_until("the dialog closes", |terminal| {
        !terminal
            .screen()
            .contents()
            .contains("Permission · Write a.txt")
    });
    drop(terminal);
}

// Scenario: permissions > Withdrawn request > Agent cancels the request
fn the_agent_can_withdraw_an_open_request(version: Version) {
    let fixture = Fixture::new(version, Script::new());
    let options = json!([{ "optionId": "allow-once", "name": "Yes", "kind": "allow_once" }]);
    Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(None)
        .request_permission(
            7,
            "s1",
            json!({ "toolCallId": "t1", "title": "Write a.txt" }),
            options,
        )
        .wait_for(fixture.path("gate").to_str().unwrap())
        .cancel_request(7)
        .write_to(&fixture.path("script.json"));
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    wait_for_text(&terminal, "Permission · Write a.txt");

    std::fs::write(fixture.path("gate"), "").unwrap();

    wait_for_text(&terminal, "The agent withdrew the request");
    terminal.wait_until("the dialog closes", |terminal| {
        !terminal
            .screen()
            .contents()
            .contains("Permission · Write a.txt")
    });
    drop(terminal);
}
