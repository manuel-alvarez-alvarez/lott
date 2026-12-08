//! End-to-end pseudo-terminal tests for the `authentication` capability.
//!
//! This test binary also acts as `fake-agent` when `LOTT_FAKE_AGENT_SCRIPT`
//! is set.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{
    LEAVE_ALTERNATE_SCREEN, QUIT, Terminal, Version, VersionTest, in_both_versions, in_v1_only,
};
use libtest_mimic::Trial;
use lott_fake_agent::{
    Record, SCRIPT_VARIABLE, Script, Step, initialize_result_with_auth, session_update,
};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

const CTRL_C: &[u8] = b"\x03";
const ENTER: &[u8] = b"\r";
const SPACE: &[u8] = b" ";
const ESC: &[u8] = b"\x1b";

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests: &[VersionTest] = &[
        ("user_turns_env_entry_off", user_turns_env_entry_off),
        (
            "risky_entry_stays_off_in_child",
            risky_entry_stays_off_in_child,
        ),
        ("user_turns_risky_entry_on", user_turns_risky_entry_on),
        ("run_of_a_standard_method", run_of_a_standard_method),
        (
            "argument_with_shell_characters",
            argument_with_shell_characters,
        ),
        (
            "entry_replaces_agent_variable",
            entry_replaces_agent_variable,
        ),
        (
            "child_reads_from_the_terminal",
            child_reads_from_the_terminal,
        ),
        (
            "ctrl_c_kills_child_and_lott_continues",
            ctrl_c_kills_child_and_lott_continues,
        ),
        (
            "update_during_the_login_command",
            update_during_the_login_command,
        ),
        (
            "command_fails_and_keeps_agent_and_sessions",
            command_fails_and_keeps_agent_and_sessions,
        ),
        (
            "login_command_succeeds_restarts_agent",
            login_command_succeeds_restarts_agent,
        ),
        (
            "new_process_fails_handshake_no_third_process",
            new_process_fails_handshake_no_third_process,
        ),
        (
            "failed_new_session_retried_after_terminal_login",
            failed_new_session_retried_after_terminal_login,
        ),
        (
            "failed_prompt_in_visible_session_reopens_and_retries",
            failed_prompt_in_visible_session_reopens_and_retries,
        ),
    ];
    let mut trials = in_both_versions(module_path!(), tests);
    // Only v1: a legacy terminal method is a `_meta` key, and the `_meta`
    // rule of legacy terminal auth does not apply in v2 (acp-v2, Meta of
    // version 2).
    trials.extend(in_v1_only(
        module_path!(),
        &[(
            "missing_legacy_program_shows_error",
            missing_legacy_program_shows_error,
        )],
    ));
    trials
}

struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("tempdir opens");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("test binary path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn search_path(&self) -> std::ffi::OsString {
        let mut paths = vec![self.path("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        std::env::join_paths(paths).unwrap()
    }

    fn command_builder(&self, extra_args: &[&OsStr], config: Option<&Path>) -> CommandBuilder {
        let mut cmd = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut cmd);
        cmd.env(SCRIPT_VARIABLE, self.path("script.json"));
        cmd.env("PATH", self.search_path());
        cmd.env_remove("LOTT_CONFIG");
        if let Some(cfg) = config {
            cmd.args(["--config", cfg.to_str().unwrap()]);
        } else {
            cmd.env("XDG_CONFIG_HOME", self.dir.path());
        }
        cmd.cwd(self.dir.path());
        cmd.args(extra_args);
        cmd
    }

    fn start(&self, extra_args: &[&OsStr]) -> Terminal {
        let terminal = Terminal::start(self.command_builder(extra_args, None));
        terminal.wait_for_first_screen();
        terminal
    }

    fn start_with_env(
        &self,
        extra_args: &[&OsStr],
        env: &[(&str, &str)],
        config: Option<&Path>,
    ) -> Terminal {
        let mut cmd = self.command_builder(extra_args, config);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let terminal = Terminal::start(cmd);
        terminal.wait_for_first_screen();
        terminal
    }

    fn records(&self, name: &str) -> Vec<Record> {
        lines(&self.path(name))
            .iter()
            .map(|line| serde_json::from_str(line).expect("record is JSON"))
            .collect()
    }

    fn wait_for_records(&self, name: &str, count: usize) -> Vec<Record> {
        let path = self.path(name);
        wait_for(&format!("{count} records in {name}"), || {
            lines(&path).len() >= count
        });
        self.records(name)
    }

    fn wait_for_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        wait_for(&format!("{count} lines in {name}"), || {
            lines(&path).len() >= count
        });
        lines(&path)
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn wait_for(claim: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timeout: {claim}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |t| {
        t.screen().contents().contains(text)
    });
}

fn wait_for_output(terminal: &Terminal, mark: usize, text: &str) {
    terminal.wait_until(&format!("terminal output contains {text:?}"), |t| {
        t.output_since(mark).contains(text)
    });
}

fn wait_for_session_ready(terminal: &Terminal) {
    terminal.wait_until("the session is ready", |t| {
        let screen = t.screen();
        let contents = screen.contents();
        screen.alternate_screen()
            && contents.contains("Message Fake Agent")
            && !contents.contains("Starting session")
    });
}

fn quit(terminal: &mut Terminal) {
    terminal.wait_until("back on the alternate screen before quit", |t| {
        t.screen().alternate_screen()
    });
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn exists(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .expect("kill runs")
        .success()
}

/// Wait past the 400 ms key guard of the login command confirmation dialog.
fn wait_past_key_guard() {
    thread::sleep(Duration::from_millis(450));
}

fn init_with_terminal_method(args: Value, env: Value, caps: Value) -> Value {
    initialize_result_with_auth(
        Some("fake"),
        Some("Fake Agent"),
        caps,
        json!([{
            "id": "login",
            "name": "Log in",
            "type": "terminal",
            "args": args,
            "env": env,
        }]),
    )
}

// Scenario: authentication > Environment entries of a login command > User turns an entry off
fn user_turns_env_entry_off(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Record {
                    path: "login.jsonl".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({ "NO_BROWSER": "1" }),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut cmd = fixture.command_builder(&["--", "fake-agent"].map(OsStr::new), None);
    cmd.env_remove("NO_BROWSER");
    let mut terminal = Terminal::start(cmd);
    terminal.wait_for_first_screen();
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "[x] NO_BROWSER=•••");
    wait_past_key_guard();
    terminal.press(SPACE);
    wait_for_text(&terminal, "[ ] NO_BROWSER=•••");
    terminal.press(ENTER);

    let records = fixture.wait_for_records("login.jsonl", 1);
    assert!(
        !records[0].env.iter().any(|(k, _)| k == "NO_BROWSER"),
        "expected NO_BROWSER absent, got {:?}",
        records[0].env
    );
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Risky environment entries > Risky entry stays off
fn risky_entry_stays_off_in_child(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Record {
                    path: "login.jsonl".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({ "NO_BROWSER": "1", "LD_PRELOAD": "/tmp/should-not-pass.so" }),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut cmd = fixture.command_builder(&["--", "fake-agent"].map(OsStr::new), None);
    cmd.env_remove("NO_BROWSER");
    cmd.env_remove("LD_PRELOAD");
    let mut terminal = Terminal::start(cmd);
    terminal.wait_for_first_screen();
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "[ ] LD_PRELOAD=••• ⚠ risky");
    wait_past_key_guard();
    terminal.press(ENTER);

    let records = fixture.wait_for_records("login.jsonl", 1);
    assert!(records[0].env.contains(&("NO_BROWSER".into(), "1".into())));
    assert!(
        !records[0].env.iter().any(|(k, _)| k == "LD_PRELOAD"),
        "expected LD_PRELOAD absent, got {:?}",
        records[0].env
    );
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Risky environment entries > User turns a risky entry on
fn user_turns_risky_entry_on(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Record {
                    path: "login.jsonl".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({ "HTTPS_PROXY": "http://proxy.example:8080" }),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut cmd = fixture.command_builder(&["--", "fake-agent"].map(OsStr::new), None);
    cmd.env_remove("HTTPS_PROXY");
    let mut terminal = Terminal::start(cmd);
    terminal.wait_for_first_screen();
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "[ ] HTTPS_PROXY=••• ⚠ risky");
    wait_past_key_guard();
    terminal.press(SPACE);
    wait_for_text(&terminal, "[x] HTTPS_PROXY=••• ⚠ risky");
    terminal.press(ENTER);

    let records = fixture.wait_for_records("login.jsonl", 1);
    assert!(
        records[0]
            .env
            .contains(&("HTTPS_PROXY".into(), "http://proxy.example:8080".into()))
    );
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Start of a login command > Run of a standard method
fn run_of_a_standard_method(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Record {
                    path: "login.jsonl".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent", "--acp"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    let mark = terminal.mark();
    wait_past_key_guard();
    terminal.press(ENTER);

    let records = fixture.wait_for_records("login.jsonl", 1);
    assert_eq!(records[0].args, vec!["--acp", "--login"]);
    wait_for_output(&terminal, mark, "Running: fake-agent --acp --login");
    let out = terminal.output_since(mark);
    let left_alt = out
        .find(LEAVE_ALTERNATE_SCREEN)
        .expect("primary screen restored");
    let running = out
        .find("Running: fake-agent --acp --login")
        .expect("Running line printed");
    assert!(left_alt < running, "{out:?}");
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Start of a login command > Argument with shell characters
fn argument_with_shell_characters(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "$(id)".into(),
            then: vec![
                Step::Record {
                    path: "login.jsonl".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["$(id)"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    wait_past_key_guard();
    terminal.press(ENTER);

    let records = fixture.wait_for_records("login.jsonl", 1);
    assert_eq!(records[0].args, vec!["$(id)"]);
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Environment and streams of a login command > Entry replaces a variable
fn entry_replaces_agent_variable(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Record {
                    path: "login.jsonl".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({ "NO_BROWSER": "1" }),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start_with_env(
        &["--", "fake-agent"].map(OsStr::new),
        &[("NO_BROWSER", "0")],
        None,
    );
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "[x] NO_BROWSER=•••");
    wait_past_key_guard();
    terminal.press(ENTER);

    let records = fixture.wait_for_records("login.jsonl", 1);
    assert!(records[0].env.contains(&("NO_BROWSER".into(), "1".into())));
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Environment and streams of a login command > Child reads from the terminal
fn child_reads_from_the_terminal(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Write {
                    line: "Enter code:".into(),
                },
                Step::ReadStdinLine {
                    save: "code.txt".into(),
                },
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read { save: None },
                Step::Respond {
                    result: json!({ "sessionId": "s2" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    let mark = terminal.mark();
    wait_past_key_guard();
    terminal.press(ENTER);

    wait_for_output(&terminal, mark, "Enter code:");
    terminal.press(b"1234\r");

    let read = fixture.wait_for_lines("code.txt", 1);
    assert_eq!(read, vec!["1234"]);
    wait_for_session_ready(&terminal);
    quit(&mut terminal);
}

// Scenario: authentication > Signals and keys during a login command > User presses Ctrl+C
// Scenario: authentication > Cause of a failed login command > Command killed by a signal
fn ctrl_c_kills_child_and_lott_continues(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Touch {
                    path: "child_ready".into(),
                },
                Step::Sleep {
                    milliseconds: 30_000,
                },
                Step::Exit { status: 0 },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    let mark = terminal.mark();
    wait_past_key_guard();
    terminal.press(ENTER);

    fixture.wait_for_lines("child_ready", 1);
    terminal.press(CTRL_C);

    wait_for_output(&terminal, mark, "Login failed: signal 2");
    wait_for_output(&terminal, mark, "Press Enter to return to lott");
    assert!(terminal.is_running());

    terminal.press(ENTER);
    terminal.wait_until("login view shows Login failed: signal 2", |t| {
        let s = t.screen();
        s.alternate_screen()
            && s.contents().contains("Log in to Fake Agent")
            && s.contents().contains("Login failed: signal 2")
    });
    assert!(terminal.is_running());
    assert!(
        !terminal.screen().contents().contains("Agent exited"),
        "agent must keep running after Ctrl+C kills login child"
    );

    terminal.press(ESC);
    terminal.wait_until("login view closes", |t| {
        !t.screen().contents().contains("Log in to Fake Agent")
    });
    quit(&mut terminal);
}

// Scenario: authentication > Agent during a login command > Update during the login command
fn update_during_the_login_command(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Touch {
                    path: "child_running".into(),
                },
                Step::WaitForFile {
                    path: "update_sent".into(),
                },
                Step::Sleep { milliseconds: 150 },
                Step::Exit { status: 1 },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session("s1", None)
        .then(Step::WaitForFile {
            path: "child_running".into(),
        })
        .then(Step::Write {
            line: session_update(
                "s1",
                json!({ "sessionUpdate": "session_info_update", "title": "New title" }),
            ),
        })
        .then(Step::Sleep { milliseconds: 100 })
        .then(Step::Touch {
            path: "update_sent".into(),
        });

    let fixture = Fixture::new(version, script);
    let cfg = fixture.path("config.toml");
    std::fs::write(&cfg, "[footer]\nitems = [\"session\"]\n").unwrap();
    let mut terminal =
        fixture.start_with_env(&["--", "fake-agent"].map(OsStr::new), &[], Some(&cfg));
    wait_for_session_ready(&terminal);

    // Open login view via /login and select the terminal method.
    terminal.press(b"/login\r");
    wait_for_text(&terminal, "Log in to Fake Agent");
    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    let before_run = terminal.mark();
    wait_past_key_guard();
    terminal.press(ENTER);

    // Wait until the child started and printed Running, then mark output during child execution.
    wait_for_output(&terminal, before_run, "Running: fake-agent --login");
    fixture.wait_for_lines("child_running", 1);
    let during_start = terminal.mark();
    fixture.wait_for_lines("update_sent", 1);

    // Wait until child exits and prints Login failed.
    wait_for_output(&terminal, during_start, "Login failed: status 1");
    let during_out = terminal.output_since(during_start);
    let before_failed = &during_out[..during_out.find("Login failed: status 1").unwrap()];
    assert!(
        !before_failed.contains("New title") && !before_failed.contains("\x1b[?1049h"),
        "unexpected lott terminal output while child ran: {before_failed:?}"
    );

    // Return to lott and verify the session title was updated while the child ran!
    terminal.press(ENTER);
    terminal.wait_until("login view shows Login failed: status 1", |t| {
        let s = t.screen();
        s.alternate_screen()
            && s.contents().contains("Log in to Fake Agent")
            && s.contents().contains("Login failed: status 1")
    });
    terminal.press(ESC);
    terminal.wait_until("login view closes and footer shows New title", |t| {
        let contents = t.screen().contents();
        !contents.contains("Log in to Fake Agent") && contents.contains("New title")
    });
    quit(&mut terminal);
}

// Scenario: authentication > End of a login command > Command fails
fn command_fails_and_keeps_agent_and_sessions(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![Step::Exit { status: 1 }],
        })
        .then(Step::Record {
            path: "agents.jsonl".into(),
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session("s1", None);

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_session_ready(&terminal);
    let agent_pid = fixture.wait_for_records("agents.jsonl", 1)[0].pid;

    terminal.press(b"/login\r");
    wait_for_text(&terminal, "Log in to Fake Agent");
    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    let mark = terminal.mark();
    wait_past_key_guard();
    terminal.press(ENTER);

    wait_for_output(&terminal, mark, "Login failed: status 1");
    wait_for_output(&terminal, mark, "Press Enter to return to lott");

    terminal.press(ENTER);
    terminal.wait_until("login view shows Login failed: status 1", |t| {
        let s = t.screen();
        s.alternate_screen()
            && s.contents().contains("Log in to Fake Agent")
            && s.contents().contains("Login failed: status 1")
    });
    assert_eq!(fixture.records("agents.jsonl").len(), 1);
    assert!(exists(agent_pid), "first agent must stay alive");

    terminal.press(ESC);
    terminal.wait_until("login view closes", |t| {
        !t.screen().contents().contains("Log in to Fake Agent")
    });
    quit(&mut terminal);
}

// Scenario: authentication > Cause of a failed login command > Program that does not exist
fn missing_legacy_program_shows_error(version: Version) {
    let init = initialize_result_with_auth(
        Some("fake"),
        Some("Fake Agent"),
        json!({}),
        json!([{
            "id": "legacy",
            "name": "Legacy login",
            "_meta": {
                "terminal-auth": {
                    "command": "no-such-program",
                    "args": ["login"]
                }
            }
        }]),
    );
    let script = Script::new()
        .then(Step::Record {
            path: "agents.jsonl".into(),
        })
        .handshake(init)
        .new_session("s1", None);

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_session_ready(&terminal);
    let agent_pid = fixture.wait_for_records("agents.jsonl", 1)[0].pid;

    terminal.press(b"/login\r");
    wait_for_text(&terminal, "Log in to Fake Agent");
    terminal.press(ENTER);
    wait_for_text(&terminal, "no-such-program login");
    let mark = terminal.mark();
    wait_past_key_guard();
    terminal.press(ENTER);

    wait_for_output(&terminal, mark, "Login failed:");
    wait_for_output(&terminal, mark, "No such file or directory");
    assert!(exists(agent_pid), "agent process continues to run");

    terminal.press(ENTER);
    terminal.wait_until("login view shows Login failed", |t| {
        let s = t.screen();
        s.alternate_screen()
            && s.contents().contains("Log in to Fake Agent")
            && s.contents().contains("Login failed:")
    });
    terminal.press(ESC);
    terminal.wait_until("login view closes", |t| {
        !t.screen().contents().contains("Log in to Fake Agent")
    });
    quit(&mut terminal);
}

// Scenario: authentication > New agent process after a login command > Login command succeeds
fn login_command_succeeds_restarts_agent(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Record {
                    path: "agent2.jsonl".into(),
                },
                Step::Read {
                    save: Some("agent2_init.jsonl".into()),
                },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::ReadAll {
                    save: Some("agent2_after.jsonl".into()),
                },
            ],
        })
        .then(Step::Record {
            path: "agent1.jsonl".into(),
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent", "--acp"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");
    let pid1 = fixture.wait_for_records("agent1.jsonl", 1)[0].pid;

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    wait_past_key_guard();
    terminal.press(ENTER);

    let agent2 = fixture.wait_for_records("agent2.jsonl", 1);
    assert_eq!(agent2[0].args, vec!["--acp"]);
    wait_for("first agent process stopped", || !exists(pid1));

    let init_lines = fixture.wait_for_lines("agent2_init.jsonl", 1);
    let init_msg: Value = serde_json::from_str(&init_lines[0]).unwrap();
    assert_eq!(init_msg["method"], "initialize");
    assert_eq!(init_msg["id"], 1);

    let after = fixture.wait_for_lines("agent2_after.jsonl", 1);
    assert!(
        !after.iter().any(|l| l.contains("\"authenticate\"")),
        "expected no authenticate request: {after:?}"
    );
    quit(&mut terminal);
}

// Scenario: authentication > New agent process after a login command > New process fails the handshake
fn new_process_fails_handshake_no_third_process(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Record {
                    path: "agents.jsonl".into(),
                },
                Step::Read { save: None },
                Step::RespondError {
                    code: -32603,
                    message: "boom".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::Record {
            path: "agents.jsonl".into(),
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    wait_past_key_guard();
    terminal.press(ENTER);

    wait_for_text(&terminal, "Handshake failed");
    thread::sleep(Duration::from_millis(400));
    assert_eq!(fixture.records("agents.jsonl").len(), 2);
    quit(&mut terminal);
}

// Scenario: authentication > Sessions after a login command > Failed new session
fn failed_new_session_retried_after_terminal_login(version: Version) {
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        json!({}),
                        json!([]),
                    ),
                },
                Step::Read {
                    save: Some("agent2_new.jsonl".into()),
                },
                Step::Respond {
                    result: json!({ "sessionId": "s-after" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            json!({}),
        ))
        .new_session_error(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    wait_past_key_guard();
    terminal.press(ENTER);

    let new_lines = fixture.wait_for_lines("agent2_new.jsonl", 1);
    let msg: Value = serde_json::from_str(&new_lines[0]).unwrap();
    assert_eq!(msg["method"], "session/new");
    quit(&mut terminal);
}

// Scenario: authentication > Sessions after a login command > Failed prompt in the visible session
fn failed_prompt_in_visible_session_reopens_and_retries(version: Version) {
    let caps = json!({ "sessionCapabilities": { "resume": {} } });
    let script = Script::new()
        .then(Step::IfArg {
            arg: "--login".into(),
            then: vec![
                Step::Touch {
                    path: "logged_in".into(),
                },
                Step::Exit { status: 0 },
            ],
        })
        .then(Step::IfFileExists {
            path: "logged_in".into(),
            then: vec![
                Step::Read { save: None },
                Step::Respond {
                    result: initialize_result_with_auth(
                        Some("fake"),
                        Some("Fake Agent"),
                        caps.clone(),
                        json!([]),
                    ),
                },
                Step::Read {
                    save: Some("agent2_requests.jsonl".into()),
                },
                Step::Respond { result: json!({}) },
                Step::Read {
                    save: Some("agent2_requests.jsonl".into()),
                },
                Step::Respond {
                    result: json!({ "stopReason": "end_turn" }),
                },
            ],
        })
        .handshake(init_with_terminal_method(
            json!(["--login"]),
            json!({}),
            caps,
        ))
        .new_session("s1", None)
        .read_prompt(None)
        .fail_turn(-32000, "login required");

    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.start(&["--", "fake-agent"].map(OsStr::new));
    wait_for_session_ready(&terminal);

    terminal.press(b"fix the test\r");
    wait_for_text(&terminal, "Log in to Fake Agent");

    terminal.press(ENTER);
    wait_for_text(&terminal, "Run this command to log in?");
    wait_past_key_guard();
    terminal.press(ENTER);

    let reqs = fixture.wait_for_lines("agent2_requests.jsonl", 2);
    let first: Value = serde_json::from_str(&reqs[0]).unwrap();
    let second: Value = serde_json::from_str(&reqs[1]).unwrap();
    assert_eq!(first["method"], "session/resume");
    assert_eq!(first["params"]["sessionId"], "s1");
    assert_eq!(second["method"], "session/prompt");
    assert_eq!(second["params"]["sessionId"], "s1");
    assert_eq!(
        second["params"]["prompt"],
        json!([{ "type": "text", "text": "fix the test" }])
    );
    // The agent saves the prompt before it answers: wait for the end of the
    // turn, so that the quit keys quit and do not interrupt.
    terminal.wait_until("the turn ends", |t| {
        t.screen().contents().contains("Done in")
    });
    quit(&mut terminal);
}
