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

use common::{QUIT, Terminal, Version, VersionTest, in_both_versions, in_v1_only};
use libtest_mimic::Arguments;
use lott_fake_agent::{
    SCRIPT_VARIABLE, Script, Step, initialize_result, initialize_result_with_steering,
};
use portable_pty::CommandBuilder;
use serde_json::Value;

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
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
        (
            "queue_while_starting_sends_when_session_becomes_ready",
            queue_while_starting_sends_when_session_becomes_ready,
        ),
        (
            "queued_prompt_sends_after_normal_turn_end",
            queued_prompt_sends_after_normal_turn_end,
        ),
        (
            "agent_exit_pauses_the_queue_and_alt_up_pulls_it_back",
            agent_exit_pauses_the_queue_and_alt_up_pulls_it_back,
        ),
    ];
    let mut trials = in_both_versions(tests);
    let v1_only: &[VersionTest] = &[
        // Only v1: v2 has no `_session/steering` (acp-v2, Methods that
        // version 2 does not have).
        (
            "send_now_with_steering_shows_sending_and_clears_when_injected",
            send_now_with_steering_shows_sending_and_clears_when_injected,
        ),
        (
            "send_now_with_refused_steering_returns_prompt_to_queue",
            send_now_with_refused_steering_returns_prompt_to_queue,
        ),
        // Only v1: in v2, send now sends `session/prompt` at once and no
        // `session/cancel` (acp-v2, Prompt request of version 2).
        (
            "send_now_without_steering_interrupts_and_sends_prompt",
            send_now_without_steering_interrupts_and_sends_prompt,
        ),
    ];
    trials.extend(in_v1_only(v1_only));
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}

/// A directory for one test, with the link `bin/fake-agent` and the files of the agent.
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

    /// Start `lott -- <dir>/bin/fake-agent` in the directory of the fixture.
    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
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
        self.wait_for_n_lines(name, 1)
    }

    fn wait_for_n_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        let start = Instant::now();
        while lines(&path).len() < count {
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

fn steering_agent() -> Value {
    initialize_result_with_steering(Some("fake"), Some("Fake Agent"))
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
fn enter_sends_the_prompt_and_the_row_shows_working(version: Version) {
    let fixture = Fixture::new(
        version,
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
    wait_for_text(&terminal, "»  fix the test");
    wait_for_text(&terminal, "Message Fake Agent");
    std::fs::write(fixture.path("gate"), "").unwrap();
    wait_for_text_gone(&terminal, "Working");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Status row > Status table
fn a_finished_turn_clears_the_status_row(version: Version) {
    let fixture = Fixture::new(
        version,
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
    wait_for_text(&terminal, "Esc interrupt");

    std::fs::write(fixture.path("gate"), "").unwrap();

    wait_for_text_gone(&terminal, "Working");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Interrupt of a turn > Interrupt a running turn
fn esc_sends_the_cancel_and_the_row_shows_interrupting(version: Version) {
    let fixture = Fixture::new(
        version,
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
    std::fs::write(fixture.path("gate"), "").unwrap();
    wait_for_text_gone(&terminal, "Interrupting");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Sessions that take no prompt > Agent exited
fn a_draft_after_the_agent_exited_shows_the_reason(version: Version) {
    let fixture = Fixture::new(
        version,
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
    wait_for_text(&terminal, "hello");
    // The quit key does not quit while the draft holds text.
    terminal.press(b"\x03");
    wait_for_text_gone(&terminal, "hello");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Prompt for a session that is not ready > Prompt while the session starts
// Scenario: prompt-turn > Prompt for a session that is not ready > Session becomes ready
fn queue_while_starting_sends_when_session_becomes_ready(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .then(Step::Read { save: None })
            .then(Step::WaitForFile {
                path: "ready".into(),
            })
            .then(Step::Respond {
                result: serde_json::json!({ "sessionId": "s1" }),
            })
            .read_prompt(Some("prompts.jsonl".into()))
            .end_turn("end_turn"),
    );
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Starting session");

    terminal.press(b"hello\r");
    wait_for_text(&terminal, "queued · Alt+Up edit");
    assert!(lines(&fixture.path("prompts.jsonl")).is_empty());

    std::fs::write(fixture.path("ready"), "").unwrap();
    let sent = fixture.wait_for_lines("prompts.jsonl");
    assert_eq!(prompt_of(&sent[0]), ("s1".to_owned(), "hello".to_owned()));
    wait_for_text_gone(&terminal, "queued · Alt+Up edit");
    // The keys quit only when the turn has ended. Its note shows then.
    wait_for_text(&terminal, "Done in");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Queue a prompt > Enter in a busy session
fn queued_prompt_sends_after_normal_turn_end(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(Some("prompts.jsonl".into()))
            .then(Step::WaitForFile {
                path: "gate1".into(),
            })
            .end_turn("end_turn")
            .read_prompt(Some("prompts.jsonl".into()))
            .then(Step::WaitForFile {
                path: "gate2".into(),
            })
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"first\r");
    wait_for_text(&terminal, "Working");
    // In v2, send now sends the prompt into the running turn, so the hint
    // differs (acp-v2, Prompt request of version 2).
    let hint = match version {
        Version::V1 => "Ctrl+X interrupt and send",
        Version::V2 => "Ctrl+X send now",
    };
    wait_for_text(&terminal, hint);

    terminal.press(b"then run the tests\r");
    wait_for_text(&terminal, "queued · Alt+Up edit");
    wait_for_text(&terminal, "Message Fake Agent");
    assert_eq!(lines(&fixture.path("prompts.jsonl")).len(), 1);

    std::fs::write(fixture.path("gate1"), "").unwrap();
    let sent = fixture.wait_for_n_lines("prompts.jsonl", 2);
    assert_eq!(
        prompt_of(&sent[1]),
        ("s1".to_owned(), "then run the tests".to_owned())
    );
    wait_for_text_gone(&terminal, "queued · Alt+Up edit");

    std::fs::write(fixture.path("gate2"), "").unwrap();
    wait_for_text_gone(&terminal, "Working");
    quit(&mut terminal);
}

// Scenario: prompt-turn > Send now > Agent with steering
fn send_now_with_steering_shows_sending_and_clears_when_injected(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(steering_agent())
            .new_session("s1", None)
            .read_prompt(Some("messages.jsonl".into()))
            .read_steering(Some("messages.jsonl".into()))
            .then(Step::WaitForFile {
                path: "steer".into(),
            })
            .steer_outcome("injected")
            .then(Step::WaitForFile {
                path: "done".into(),
            })
            .end_prompt("end_turn")
            .then(Step::ReadAll {
                save: Some("messages.jsonl".into()),
            }),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"first\r");
    wait_for_text(&terminal, "Working");
    wait_for_text(&terminal, "Ctrl+X steer");

    terminal.press(b"use the other file\x18");
    let received = fixture.wait_for_n_lines("messages.jsonl", 2);
    let steering: Value = serde_json::from_str(&received[1]).unwrap();
    assert_eq!(steering["method"], "_session/steering");
    assert_eq!(steering["params"]["sessionId"], "s1");
    assert_eq!(
        steering["params"]["prompt"][0]["text"],
        "use the other file"
    );
    wait_for_text(&terminal, "sending");

    std::fs::write(fixture.path("steer"), "").unwrap();
    wait_for_text_gone(&terminal, "sending");

    std::fs::write(fixture.path("done"), "").unwrap();
    wait_for_text_gone(&terminal, "Working");
    quit(&mut terminal);

    let all: Vec<Value> = lines(&fixture.path("messages.jsonl"))
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        all.iter().all(|msg| msg["method"] != "session/cancel"),
        "expected no session/cancel: {all:#?}"
    );
}

// Scenario: prompt-turn > Prompt that waits for the agent > Agent refuses the prompt
fn send_now_with_refused_steering_returns_prompt_to_queue(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(steering_agent())
            .new_session("s1", None)
            .read_prompt(None)
            .read_steering(None)
            .fail_steering(-32603, "busy")
            .then(Step::WaitForFile {
                path: "done".into(),
            })
            .end_prompt("cancelled"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"first\r");
    wait_for_text(&terminal, "Working");

    terminal.press(b"use the other file\x18");
    wait_for_text(&terminal, "queued · Alt+Up edit");
    wait_for_text(&terminal, "The agent did not take the message");

    std::fs::write(fixture.path("done"), "").unwrap();
    wait_for_text(&terminal, "Queue paused");
    // Quit confirms because a queued prompt remains; confirm with `y`.
    terminal.press(QUIT);
    wait_for_text(&terminal, "Sessions that still work: 1");
    terminal.press(b"y");
    terminal.wait_for_exit();
}

// Scenario: prompt-turn > Send now with an interrupt > Interrupt and send
// Scenario: prompt-turn > Send now with an interrupt > Turn ends after the interrupt
fn send_now_without_steering_interrupts_and_sends_prompt(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(Some("prompts.jsonl".into()))
            .then(Step::Read {
                save: Some("cancel.jsonl".into()),
            })
            .then(Step::WaitForFile {
                path: "gate1".into(),
            })
            .end_prompt("cancelled")
            .read_prompt(Some("prompts.jsonl".into()))
            .then(Step::WaitForFile {
                path: "gate2".into(),
            })
            .end_prompt("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"first\r");
    wait_for_text(&terminal, "Working");
    terminal.press(b"later\r");
    wait_for_text(&terminal, "queued · Alt+Up edit");

    terminal.press(b"stop that\x18");
    let cancel: Value = serde_json::from_str(&fixture.wait_for_lines("cancel.jsonl")[0]).unwrap();
    assert_eq!(cancel["method"], "session/cancel");
    terminal.wait_until("the two queue rows show", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("stop that")
            && screen.contains("later")
            && screen.contains("queued · Alt+Up edit")
            // The draft leaves the composer for the queue, above `later`.
            && screen.find("stop that") < screen.rfind("later")
    });
    let screen = terminal.screen().contents();
    assert!(screen.find("stop that") < screen.rfind("later"), "{screen}");

    std::fs::write(fixture.path("gate1"), "").unwrap();
    let sent = fixture.wait_for_n_lines("prompts.jsonl", 2);
    assert_eq!(
        prompt_of(&sent[1]),
        ("s1".to_owned(), "stop that".to_owned())
    );
    wait_for_text(&terminal, "queued · Alt+Up edit");
    assert!(!terminal.screen().contents().contains("Queue paused"));

    std::fs::write(fixture.path("gate2"), "").unwrap();
    // `later` runs next on `end_turn`; quit confirms while `later` works.
    terminal.wait_until("later leaves the queue", |terminal| {
        !terminal
            .screen()
            .contents()
            .contains("queued · Alt+Up edit")
    });
    // `Ctrl+C` interrupts a busy session, so `/quit` asks to quit.
    terminal.press(b"/quit\r");
    wait_for_text(&terminal, "Sessions that still work: 1");
    terminal.press(b"y");
    terminal.wait_for_exit();
}

// Scenario: prompt-turn > Queue of each session > Agent exits with a queue
// Scenario: prompt-turn > Queue of each session > Pull a prompt back after the agent exited
fn agent_exit_pauses_the_queue_and_alt_up_pulls_it_back(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(Some("prompts.jsonl".into()))
            .then(Step::WaitForFile {
                path: "exit".into(),
            })
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"first\r");
    wait_for_text(&terminal, "Working");
    terminal.press(b"queued work\r");
    wait_for_text(&terminal, "queued · Alt+Up edit");

    std::fs::write(fixture.path("exit"), "").unwrap();
    wait_for_text(&terminal, "Ctrl+X send");
    wait_for_text(&terminal, "queued · Alt+Up edit");
    wait_for_text_gone(&terminal, "Working");
    let screen = terminal.screen().contents();
    assert!(
        screen.find("Queue paused") < screen.find("queued work"),
        "{screen}"
    );
    assert_eq!(lines(&fixture.path("prompts.jsonl")).len(), 1);

    terminal.press(b"\x1b[1;3A");
    wait_for_text_gone(&terminal, "queued · Alt+Up edit");
    wait_for_text(&terminal, "queued work");

    terminal.press(b"\x03");
    wait_for_text_gone(&terminal, "queued work");
    quit(&mut terminal);
}
