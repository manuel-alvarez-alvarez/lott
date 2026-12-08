//! End-to-end tests of the `shell-commands` capability on the `lott` binary in
//! a pseudo-terminal with the fake agent.

use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Trial;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step};

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests: &[VersionTest] = &[
        (
            "a_command_runs_and_shows_its_output_and_sends_no_prompt",
            a_command_runs_and_shows_its_output_and_sends_no_prompt,
        ),
        (
            "quit_with_a_command_leaves_no_process",
            quit_with_a_command_leaves_no_process,
        ),
        (
            "a_command_that_ignores_the_interrupt_gets_sigkill_after_two_seconds",
            a_command_that_ignores_the_interrupt_gets_sigkill_after_two_seconds,
        ),
        (
            "sigterm_with_a_command_leaves_no_process",
            sigterm_with_a_command_leaves_no_process,
        ),
        (
            "ctrl_c_interrupts_the_command_and_keeps_the_draft",
            ctrl_c_interrupts_the_command_and_keeps_the_draft,
        ),
        (
            "esc_stops_the_command_of_a_busy_session_and_sends_no_cancel",
            esc_stops_the_command_of_a_busy_session_and_sends_no_cancel,
        ),
    ];
    in_both_versions(module_path!(), tests)
}

struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir_all(dir.path().join("work")).unwrap();
        fs::create_dir_all(dir.path().join("bin")).unwrap();
        fs::create_dir_all(dir.path().join("state")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.path("work"));
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("XDG_STATE_HOME", self.path("state"));
        command.env("SHELL", "/bin/sh");
        let terminal = Terminal::start(command);
        terminal.wait_until("the session is ready", |terminal| {
            terminal.screen().contents().contains("Message fake")
        });
        terminal
    }
}

fn script(prompt_log: &std::path::Path) -> Script {
    Script::new()
        .handshake(lott_fake_agent::initialize_result(Some("fake"), None))
        .new_session("s1", None)
        .read_prompt(Some(prompt_log.to_path_buf()))
        .end_turn("end_turn")
}

/// A `sleep` command line of `base` seconds that no other test run has. The
/// two versions of a test run at the same time, and `process_runs` sees each
/// process of the machine.
fn unique_sleep(base: &str, version: Version) -> String {
    let digit = match version {
        Version::V1 => 1,
        Version::V2 => 2,
    };
    format!("sleep {base}{digit}{}", std::process::id())
}

/// Whether a process with exactly this command line runs.
fn process_runs(text: &str) -> bool {
    let listing = Command::new("ps")
        .args(["-A", "-o", "pid=,args="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter_map(|line| line.trim_start().split_once(' '))
        .any(|(_, args)| args.trim() == text)
}

fn waits_for(claim: &str, holds: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !holds() {
        assert!(Instant::now() < deadline, "timeout: {claim}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn a_command_runs_and_shows_its_output_and_sends_no_prompt(version: Version) {
    let holder = tempfile::tempdir().unwrap();
    let prompt_log = holder.path().join("prompt.jsonl");
    let fixture = Fixture::new(version, script(&prompt_log));
    let mut terminal = fixture.lott();

    terminal.press(b"!echo hi\r");

    terminal.wait_until("the item shows the output", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("$ echo hi") && screen.contains("\u{2713}")
    });
    let screen = terminal.screen().contents();
    assert!(screen.lines().any(|line| line.trim() == "hi"), "{screen}");
    assert!(!prompt_log.exists(), "the agent got a prompt");
    terminal.press(b"/quit\r");
    terminal.wait_for_exit();
}

// Scenario: shell-commands > Commands at a quit and at a close > Quit with a command
fn quit_with_a_command_leaves_no_process(version: Version) {
    let sleep = unique_sleep("600.5", version);
    let holder = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(version, script(&holder.path().join("prompt.jsonl")));
    let mut terminal = fixture.lott();
    terminal.press(format!("!{sleep}\r").as_bytes());
    waits_for("the command runs", || process_runs(&sleep));

    terminal.press(b"/quit\r");
    terminal.wait_until("the quit asks", |terminal| {
        terminal
            .screen()
            .contents()
            .contains("Sessions that still work: 1")
    });
    terminal.press(b"y");
    terminal.wait_for_exit();

    waits_for("the process is gone", || !process_runs(&sleep));
}

fn sigterm_with_a_command_leaves_no_process(version: Version) {
    let sleep = unique_sleep("600.6", version);
    let holder = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(version, script(&holder.path().join("prompt.jsonl")));
    let mut terminal = fixture.lott();
    terminal.press(format!("!{sleep}\r").as_bytes());
    waits_for("the command runs", || process_runs(&sleep));

    terminal.signal("TERM");
    terminal.wait_for_exit();

    waits_for("the process is gone", || !process_runs(&sleep));
}

// Scenario: shell-commands > Kill of a command > Command that ignores the interrupt
fn a_command_that_ignores_the_interrupt_gets_sigkill_after_two_seconds(version: Version) {
    let sleep = unique_sleep("600.7", version);
    let holder = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(version, script(&holder.path().join("prompt.jsonl")));
    let mut terminal = fixture.lott();
    terminal.press(format!("!trap '' INT; {sleep}\r").as_bytes());
    waits_for("the command runs", || process_runs(&sleep));

    let pressed = Instant::now();
    terminal.press(b"\x1b");
    thread::sleep(Duration::from_millis(1200));
    assert!(process_runs(&sleep), "the interrupt must not stop it");
    assert!(!terminal.screen().contents().contains("signal SIGKILL"));
    terminal.wait_until("the item shows the kill", |terminal| {
        terminal.screen().contents().contains("signal SIGKILL")
    });

    assert!(pressed.elapsed() >= Duration::from_millis(1900));
    waits_for("the process is gone", || !process_runs(&sleep));
}

/// The lines that the agent read and saved to `path`.
fn saved_lines(path: &std::path::Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The methods of the lines that the agent saved to `path`.
fn saved_methods(path: &std::path::Path) -> Vec<String> {
    saved_lines(path)
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|line| line["method"].as_str().map(str::to_owned))
        .collect()
}

/// Send `/new`, and wait until the agent reads `session/new`. Each line that
/// `lott` sent before it is then in the log.
fn mark_the_log_with_session_new(terminal: &mut Terminal, log: &std::path::Path) {
    terminal.press(b"/new\r");
    waits_for("the agent reads session/new", || {
        saved_methods(log)
            .iter()
            .any(|method| method == "session/new")
    });
}

// Scenario: app-shell > Quit key > Ctrl+C interrupts a command before the draft
fn ctrl_c_interrupts_the_command_and_keeps_the_draft(version: Version) {
    let sleep = unique_sleep("600.81", version);
    let holder = tempfile::tempdir().unwrap();
    let log = holder.path().join("lines.jsonl");
    let interrupted = holder.path().join("interrupted");
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(lott_fake_agent::initialize_result(Some("fake"), None))
            .new_session("s1", None)
            .then(Step::ReadAll {
                save: Some(log.clone()),
            }),
    );
    let mut terminal = fixture.lott();
    terminal.press(format!("!trap 'touch {}' INT; {sleep}\r", interrupted.display()).as_bytes());
    waits_for("the command runs", || process_runs(&sleep));
    terminal.press(b"fix the test");
    terminal.wait_until("the draft shows", |terminal| {
        terminal.screen().contents().contains("fix the test")
    });

    terminal.press(b"\x03");

    // The command gets `SIGINT`: its trap runs.
    waits_for("the command gets the interrupt", || interrupted.exists());
    waits_for("the process is gone", || !process_runs(&sleep));
    let screen = terminal.screen().contents();
    assert!(screen.contains("fix the test"), "{screen}");
    assert!(terminal.is_running());
    // The next `Ctrl+C` clears the draft, so that `/new` can mark the log.
    terminal.press(b"\x03");
    terminal.wait_until("the draft is empty", |terminal| {
        !terminal.screen().contents().contains("fix the test")
    });
    mark_the_log_with_session_new(&mut terminal, &log);
    assert!(
        !saved_methods(&log)
            .iter()
            .any(|method| method == "session/cancel"),
        "{:?}",
        saved_lines(&log)
    );
}

// Scenario: prompt-turn > Interrupt layers > Shell command in a busy session
fn esc_stops_the_command_of_a_busy_session_and_sends_no_cancel(version: Version) {
    let sleep = unique_sleep("600.91", version);
    let holder = tempfile::tempdir().unwrap();
    let prompt_log = holder.path().join("prompt.jsonl");
    let log = holder.path().join("lines.jsonl");
    let interrupted = holder.path().join("interrupted");
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(lott_fake_agent::initialize_result(Some("fake"), None))
            .new_session("s1", None)
            .read_prompt(Some(prompt_log.clone()))
            .then(Step::ReadAll {
                save: Some(log.clone()),
            }),
    );
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    waits_for("the agent reads the prompt", || prompt_log.exists());
    terminal.press(format!("!trap 'touch {}' INT; {sleep}\r", interrupted.display()).as_bytes());
    waits_for("the command runs", || process_runs(&sleep));

    terminal.press(b"\x1b");

    waits_for("the command gets the interrupt", || interrupted.exists());
    waits_for("the command stops", || !process_runs(&sleep));
    mark_the_log_with_session_new(&mut terminal, &log);
    assert!(
        !saved_methods(&log)
            .iter()
            .any(|method| method == "session/cancel"),
        "{:?}",
        saved_lines(&log)
    );
}
