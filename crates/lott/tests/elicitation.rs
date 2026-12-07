//! The `elicitation` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent. The tests read the messages that
//! `lott` sent from the file that the fake agent saves them to.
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
use lott_fake_agent::{SCRIPT_VARIABLE, Script, initialize_result};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
        (
            "a_form_is_answered_with_the_values_of_the_user",
            a_form_is_answered_with_the_values_of_the_user,
        ),
        (
            "the_opener_gets_the_url_as_its_one_argument",
            the_opener_gets_the_url_as_its_one_argument,
        ),
        (
            "no_opener_leaves_the_question_open_with_a_continue_button",
            no_opener_leaves_the_question_open_with_a_continue_button,
        ),
        (
            "the_agent_alone_never_opens_a_link",
            the_agent_alone_never_opens_a_link,
        ),
        (
            "the_browser_step_notes_reach_the_transcript",
            the_browser_step_notes_reach_the_transcript,
        ),
        (
            "a_question_with_no_session_shows_before_any_session",
            a_question_with_no_session_shows_before_any_session,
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
    fn new(version: Version) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Start `lott -- <dir>/bin/fake-agent`. `path` is the `PATH` of `lott`.
    fn lott(&self, script: Script, path: Option<&str>) -> Terminal {
        script.write_to(&self.path("script.json"));
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        if let Some(path) = path {
            command.env("PATH", path);
        }
        Terminal::start(command)
    }

    /// The JSON lines that the fake agent saved.
    fn saved(&self, name: &str) -> Vec<Value> {
        std::fs::read_to_string(self.path(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a JSON line"))
            .collect()
    }

    /// A directory with an `xdg-open` (or `open`) that writes its arguments to
    /// `opened` and exits with `status`.
    fn opener(&self, status: i32) -> String {
        let bin = self.path("opener");
        std::fs::create_dir_all(&bin).unwrap();
        let name = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let program = bin.join(name);
        let opened = self.path("opened");
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$#\" \"$1\" >> '{}'\nexit {status}\n",
                opened.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        format!("{}:/usr/bin:/bin", bin.display())
    }
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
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

/// Wait for the end of the key guard.
fn guard() {
    std::thread::sleep(Duration::from_millis(600));
}

fn quit(terminal: &mut Terminal) {
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn script_with_session(fixture: &Fixture) -> Script {
    let _ = fixture;
    Script::new().handshake(agent()).new_session("s1", None)
}

// Scenario: elicitation > Accept answer of a form > Answer with each type
fn a_form_is_answered_with_the_values_of_the_user(version: Version) {
    let fixture = Fixture::new(version);
    let saved = fixture.path("saved");
    let script = script_with_session(&fixture)
        .request_form(
            7,
            "s1",
            "Which database?",
            json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "port": { "type": "integer" },
                    "tls": { "type": "boolean" },
                    "tags": {
                        "type": "array",
                        "items": { "type": "string", "enum": ["a", "b", "c"] },
                    },
                    "note": { "type": "string" },
                },
            }),
        )
        .read_line(Some(saved));
    let mut terminal = fixture.lott(script, None);
    wait_for_text(&terminal, "Which database?");
    guard();

    // name, port, tls (Yes), tags (a and c), note (empty), then Submit.
    for keys in [
        &b"db\r"[..],
        b"5432\r",
        b" \r",
        b" ",
        b"\x1b[B",
        b"\x1b[B",
        b" \r",
        b"\r",
        b"\r",
    ] {
        terminal.press(keys);
        std::thread::sleep(Duration::from_millis(100));
    }

    wait_for_lines(&fixture, "saved", 1);
    let response = &fixture.saved("saved")[0];
    assert_eq!(response["id"], 7);
    assert_eq!(
        response["result"],
        json!({
            "action": "accept",
            "content": { "name": "db", "port": 5432, "tls": true, "tags": ["a", "c"] }
        })
    );
    quit(&mut terminal);
}

// Scenario: elicitation > Open the URL > Opener works
fn the_opener_gets_the_url_as_its_one_argument(version: Version) {
    let fixture = Fixture::new(version);
    let saved = fixture.path("saved");
    let url = "https://auth.example.com/device?code=A&B";
    let script = script_with_session(&fixture)
        .request_url(7, Some("s1"), "Sign in to continue", "e1", url)
        .read_line(Some(saved));
    let path = fixture.opener(0);
    let mut terminal = fixture.lott(script, Some(&path));
    wait_for_text(&terminal, "Sign in to continue");
    guard();

    terminal.press(b"\r");

    wait_for_lines(&fixture, "saved", 1);
    assert_eq!(
        fixture.saved("saved")[0]["result"],
        json!({ "action": "accept" })
    );
    let opened = std::fs::read_to_string(fixture.path("opened")).unwrap();
    assert_eq!(opened.lines().collect::<Vec<_>>(), ["1", url]);
    quit(&mut terminal);
}

// Scenario: elicitation > Opener that fails > No opener
// Scenario: elicitation > Opener that fails > User confirms
fn no_opener_leaves_the_question_open_with_a_continue_button(version: Version) {
    let fixture = Fixture::new(version);
    let saved = fixture.path("saved");
    let script = script_with_session(&fixture)
        .request_url(
            7,
            Some("s1"),
            "Sign in to continue",
            "e1",
            "https://auth.example.com/x",
        )
        .read_line(Some(saved));
    let empty = fixture.path("empty");
    std::fs::create_dir(&empty).unwrap();
    let mut terminal = fixture.lott(script, Some(empty.to_str().unwrap()));
    wait_for_text(&terminal, "Sign in to continue");
    guard();

    terminal.press(b"\r");

    wait_for_text(&terminal, "Open it in your browser");
    wait_for_text(&terminal, "Continue");
    assert!(fixture.saved("saved").is_empty());
    terminal.press(b"\r");
    wait_for_lines(&fixture, "saved", 1);
    assert_eq!(
        fixture.saved("saved")[0]["result"],
        json!({ "action": "accept" })
    );
    quit(&mut terminal);
}

// Scenario: elicitation > Layout of a URL question > Device login
fn the_agent_alone_never_opens_a_link(version: Version) {
    let fixture = Fixture::new(version);
    let script = script_with_session(&fixture).request_url(
        7,
        Some("s1"),
        "Sign in to continue",
        "e1",
        "https://auth.example.com/device?code=ABCD",
    );
    let path = fixture.opener(0);
    let terminal = fixture.lott(script, Some(&path));
    wait_for_text(&terminal, "Host: auth.example.com");
    wait_for_text(&terminal, "https://auth.example.com/device?code=ABCD");
    guard();

    // No key: the question waits and no program started.
    assert!(!fixture.path("opened").exists());
    assert!(!terminal.output().contains("\x1b]8;"));
    drop(terminal);
}

// Scenario: elicitation > Browser step > Browser step ends
fn the_browser_step_notes_reach_the_transcript(version: Version) {
    let fixture = Fixture::new(version);
    let gate = fixture.path("gate");
    let script = script_with_session(&fixture)
        .request_url(
            7,
            Some("s1"),
            "Sign in to continue",
            "e1",
            "https://auth.example.com/x",
        )
        .read_line(Some(fixture.path("saved")))
        .wait_for(gate.to_str().unwrap())
        .complete_question("e1");
    let path = fixture.opener(0);
    let mut terminal = fixture.lott(script, Some(&path));
    wait_for_text(&terminal, "Sign in to continue");
    guard();

    terminal.press(b"\r");
    wait_for_text(&terminal, "Waiting for the browser step");
    std::fs::write(&gate, "").unwrap();

    wait_for_text(&terminal, "Browser step done");
    quit(&mut terminal);
}

fn a_question_with_no_session_shows_before_any_session(version: Version) {
    let fixture = Fixture::new(version);
    let script = Script::new().handshake(agent()).request_url(
        3,
        None,
        "Sign in to continue",
        "e1",
        "https://auth.example.com/device",
    );
    let terminal = fixture.lott(script, None);

    wait_for_text(&terminal, "Question from Fake Agent");
    wait_for_text(&terminal, "Sign in to continue");
    drop(terminal);
}
