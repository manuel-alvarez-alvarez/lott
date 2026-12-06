//! End-to-end tests of the `shell-commands` capability on the `lott` binary in
//! a pseudo-terminal with the fake agent.

#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

use common::Terminal;
use libtest_mimic::{Arguments, Trial};
use lott_fake_agent::{SCRIPT_VARIABLE, Script};
use portable_pty::CommandBuilder;

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[(&str, fn())] = &[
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

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new(script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir_all(dir.path().join("work")).unwrap();
        fs::create_dir_all(dir.path().join("bin")).unwrap();
        fs::create_dir_all(dir.path().join("state")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        command.args(args);
        command.cwd(self.path("work"));
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("XDG_STATE_HOME", self.path("state"));
        command.env("SHELL", "/bin/sh");
        let terminal = Terminal::start(command);
        terminal.wait_until("the session is ready", |terminal| {
            terminal.screen().contents().contains("Ask fake")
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

fn a_command_runs_and_shows_its_output_and_sends_no_prompt() {
    let holder = tempfile::tempdir().unwrap();
    let prompt_log = holder.path().join("prompt.jsonl");
    let fixture = Fixture::new(script(&prompt_log));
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
fn quit_with_a_command_leaves_no_process() {
    let holder = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(script(&holder.path().join("prompt.jsonl")));
    let mut terminal = fixture.lott();
    terminal.press(b"!sleep 600.5\r");
    waits_for("the command runs", || process_runs("sleep 600.5"));

    terminal.press(b"/quit\r");
    terminal.wait_until("the quit asks", |terminal| {
        terminal
            .screen()
            .contents()
            .contains("Quit? Sessions that still work: 1")
    });
    terminal.press(b"y");
    terminal.wait_for_exit();

    waits_for("the process is gone", || !process_runs("sleep 600.5"));
}

fn sigterm_with_a_command_leaves_no_process() {
    let holder = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(script(&holder.path().join("prompt.jsonl")));
    let mut terminal = fixture.lott();
    terminal.press(b"!sleep 600.6\r");
    waits_for("the command runs", || process_runs("sleep 600.6"));

    terminal.signal("TERM");
    terminal.wait_for_exit();

    waits_for("the process is gone", || !process_runs("sleep 600.6"));
}

// Scenario: shell-commands > Kill of a command > Command that ignores the interrupt
fn a_command_that_ignores_the_interrupt_gets_sigkill_after_two_seconds() {
    let holder = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(script(&holder.path().join("prompt.jsonl")));
    let mut terminal = fixture.lott();
    terminal.press(b"!trap '' INT; sleep 600.7\r");
    waits_for("the command runs", || process_runs("sleep 600.7"));

    let pressed = Instant::now();
    terminal.press(b"\x1b");
    thread::sleep(Duration::from_millis(1200));
    assert!(
        process_runs("sleep 600.7"),
        "the interrupt must not stop it"
    );
    assert!(!terminal.screen().contents().contains("signal SIGKILL"));
    terminal.wait_until("the item shows the kill", |terminal| {
        terminal.screen().contents().contains("signal SIGKILL")
    });

    assert!(pressed.elapsed() >= Duration::from_millis(1900));
    waits_for("the process is gone", || !process_runs("sleep 600.7"));
}
