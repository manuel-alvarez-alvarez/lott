//! The `agent-connection` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests. A link with
//! the name `fake-agent` points to this binary.

// `app_shell.rs` and `crash.rs` use the parts of the module that this file does not use.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{
    QUIT, Terminal, Version, VersionTest, flowing_text, in_both_versions, in_v1_only,
};
use libtest_mimic::Trial;
use lott_fake_agent::{Record, SCRIPT_VARIABLE, Script, Step, initialize_result};
use serde_json::{Value, json};

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests: &[VersionTest] = &[
        (
            "output_on_a_pipe_starts_no_agent",
            output_on_a_pipe_starts_no_agent,
        ),
        (
            "one_run_starts_the_agent_once_with_the_cwd_and_env_of_lott",
            one_run_starts_the_agent_once_with_the_cwd_and_env_of_lott,
        ),
        (
            "an_agent_that_exits_does_not_start_again",
            an_agent_that_exits_does_not_start_again,
        ),
        (
            "a_silent_agent_does_not_stop_the_first_screen",
            a_silent_agent_does_not_stop_the_first_screen,
        ),
        (
            "the_screen_shows_connecting_until_the_agent_answers",
            the_screen_shows_connecting_until_the_agent_answers,
        ),
        ("a_slow_agent_connects", a_slow_agent_connects),
        ("the_agent_title_is_the_name", the_agent_title_is_the_name),
        (
            "the_agent_name_is_the_name_without_a_title",
            the_agent_name_is_the_name_without_a_title,
        ),
        (
            "the_program_file_name_is_the_name_without_agent_information",
            the_program_file_name_is_the_name_without_agent_information,
        ),
        (
            "authentication_methods_send_no_authenticate_request",
            authentication_methods_send_no_authenticate_request,
        ),
        (
            "a_missing_program_shows_a_start_failure",
            a_missing_program_shows_a_start_failure,
        ),
        (
            "a_program_without_execute_permission_shows_a_start_failure",
            a_program_without_execute_permission_shows_a_start_failure,
        ),
        (
            "an_error_response_fails_the_handshake",
            an_error_response_fails_the_handshake,
        ),
        (
            "a_result_without_a_version_fails_the_handshake",
            a_result_without_a_version_fails_the_handshake,
        ),
        (
            "an_invalid_line_fails_the_handshake_and_stops_the_agent",
            an_invalid_line_fails_the_handshake_and_stops_the_agent,
        ),
        (
            "an_exit_before_the_response_shows_the_status",
            an_exit_before_the_response_shows_the_status,
        ),
        (
            "an_exit_after_the_handshake_shows_the_status",
            an_exit_after_the_handshake_shows_the_status,
        ),
        (
            "a_killed_agent_shows_the_signal",
            a_killed_agent_shows_the_signal,
        ),
        (
            "a_closed_agent_output_stops_the_agent",
            a_closed_agent_output_stops_the_agent,
        ),
        (
            "error_output_while_connected_is_not_shown",
            error_output_while_connected_is_not_shown,
        ),
        (
            "a_failure_shows_the_last_10_error_lines",
            a_failure_shows_the_last_10_error_lines,
        ),
        (
            "large_error_output_does_not_block_the_handshake",
            large_error_output_does_not_block_the_handshake,
        ),
        (
            "an_escape_sequence_in_the_name_does_not_reach_the_terminal",
            an_escape_sequence_in_the_name_does_not_reach_the_terminal,
        ),
        (
            "an_escape_sequence_in_the_error_output_does_not_reach_the_terminal",
            an_escape_sequence_in_the_error_output_does_not_reach_the_terminal,
        ),
        (
            "a_request_from_the_agent_gets_method_not_found",
            a_request_from_the_agent_gets_method_not_found,
        ),
        (
            "a_notification_and_an_invalid_line_keep_the_connection",
            a_notification_and_an_invalid_line_keep_the_connection,
        ),
        (
            "ctrl_c_quits_during_the_handshake",
            ctrl_c_quits_during_the_handshake,
        ),
        ("ctrl_c_quits_after_a_failure", ctrl_c_quits_after_a_failure),
        (
            "an_agent_that_stops_at_end_of_input_gets_no_signal",
            an_agent_that_stops_at_end_of_input_gets_no_signal,
        ),
        (
            "an_agent_that_ignores_end_of_input_is_killed_after_2_seconds",
            an_agent_that_ignores_end_of_input_is_killed_after_2_seconds,
        ),
        ("sigterm_stops_the_agent", sigterm_stops_the_agent),
        (
            "the_end_of_a_test_stops_a_waiting_agent",
            the_end_of_a_test_stops_a_waiting_agent,
        ),
        (
            "a_killed_lott_leaves_no_waiting_agent",
            a_killed_lott_leaves_no_waiting_agent,
        ),
        (
            "restart_after_an_exit_starts_the_agent_again",
            restart_after_an_exit_starts_the_agent_again,
        ),
        (
            "a_restart_without_the_program_shows_a_start_failure",
            a_restart_without_the_program_shows_a_start_failure,
        ),
    ];
    let mut trials = in_both_versions(module_path!(), tests);
    trials.extend(in_v1_only(
        module_path!(),
        &[
            // Only v1: the scenario names `clientInfo`, `clientCapabilities` and
            // `protocolVersion` 1 (acp-v2, Initialize parameters of version 2).
            (
                "the_first_message_is_the_initialize_request",
                the_first_message_is_the_initialize_request,
            ),
            // Only v1: `lott` asks for version 1 in the scenario. In v2 the
            // version 2 answer is the correct answer (acp-v2, Version of the response).
            (
                "another_protocol_version_fails_the_handshake_and_stops_the_agent",
                another_protocol_version_fails_the_handshake_and_stops_the_agent,
            ),
        ],
    ));
    trials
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

    fn agent(&self) -> PathBuf {
        self.path("bin/fake-agent")
    }

    /// `PATH` with the directory of `fake-agent` first.
    fn search_path(&self) -> std::ffi::OsString {
        let mut paths = vec![self.path("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        std::env::join_paths(paths).unwrap()
    }

    /// Start `lott` with `args` in a terminal, and wait for the first screen.
    fn lott(&self, args: &[&OsStr]) -> Terminal {
        let terminal = self.lott_without_wait(args);
        terminal.wait_for_first_screen();
        terminal
    }

    fn lott_without_wait(&self, args: &[&OsStr]) -> Terminal {
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("PATH", self.search_path());
        Terminal::start(command)
    }

    /// Start `lott -- <dir>/bin/fake-agent` in a terminal.
    fn lott_with_agent(&self) -> Terminal {
        let agent = self.agent();
        self.lott(&["--".as_ref(), agent.as_os_str()])
    }

    /// Start `lott` without a terminal: standard output is a pipe.
    fn lott_on_a_pipe(&self, args: &[&OsStr]) -> std::process::Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_lott"));
        if self.version == Version::V2 {
            command.args(["--protocol", "2"]);
            command.env(lott_fake_agent::V2_VARIABLE, "1");
        }
        command
            .args(args)
            .current_dir(self.dir.path())
            .env(SCRIPT_VARIABLE, self.path("script.json"))
            .env("PATH", self.search_path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("the lott binary runs")
    }

    fn records(&self, name: &str) -> Vec<Record> {
        lines(&self.path(name))
            .iter()
            .map(|line| serde_json::from_str(line).expect("a record is JSON"))
            .collect()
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
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        flowing_text(&terminal.screen()).contains(text)
    });
}

fn rows(terminal: &Terminal) -> Vec<String> {
    let screen = terminal.screen();
    let (_, columns) = screen.size();
    screen
        .rows(0, columns.get())
        .map(|row| row.trim_end().to_owned())
        .collect()
}

fn quit(terminal: &mut Terminal) -> u32 {
    terminal.press(QUIT);
    terminal.wait_for_exit().exit_code()
}

/// Whether a process with `pid` exists.
fn exists(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .expect("kill runs")
        .success()
}

fn record(path: &str) -> Step {
    Step::Record { path: path.into() }
}

fn read() -> Step {
    Step::Read { save: None }
}

fn write(line: impl Into<String>) -> Step {
    Step::Write { line: line.into() }
}

fn connected_agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

// Scenario: agent-connection > No agent without a terminal > Output goes to a pipe
fn output_on_a_pipe_starts_no_agent(version: Version) {
    let fixture = Fixture::new(version, Script::new().then(record("start.jsonl")));
    let agent = fixture.agent();

    let output = fixture.lott_on_a_pipe(&["--".as_ref(), agent.as_os_str()]);

    assert_eq!(output.status.code(), Some(1));
    thread::sleep(Duration::from_millis(300));
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: agent-connection > One agent process > Successful run
fn one_run_starts_the_agent_once_with_the_cwd_and_env_of_lott(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent()),
    );
    let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
    version.select(&mut command);
    command.args(["--".as_ref(), fixture.agent().as_os_str()]);
    command.cwd(fixture.dir.path());
    command.env(SCRIPT_VARIABLE, fixture.path("script.json"));
    command.env("LOTT_TEST_MARKER", "marker value");
    let mut terminal = Terminal::start(command);
    wait_for_text(&terminal, "Connected");

    assert_eq!(quit(&mut terminal), 0);

    let records = fixture.records("start.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].cwd.canonicalize().unwrap(),
        fixture.dir.path().canonicalize().unwrap()
    );
    assert!(
        records[0]
            .env
            .contains(&("LOTT_TEST_MARKER".into(), "marker value".into()))
    );
}

// Scenario: agent-connection > One agent process > Agent exits
fn an_agent_that_exits_does_not_start_again(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent())
            .then(Step::Exit { status: 0 }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Agent exited");

    thread::sleep(Duration::from_secs(1));

    assert_eq!(fixture.records("start.jsonl").len(), 1);
    quit(&mut terminal);
}

// Scenario: agent-connection > Initialize request > First message
fn the_first_message_is_the_initialize_request(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().then(Step::Read {
            save: Some("first.jsonl".into()),
        }),
    );
    let mut terminal = fixture.lott_with_agent();

    let first = fixture.wait_for_lines("first.jsonl", 1);

    let message: Value = serde_json::from_str(&first[0]).expect("the line is one JSON value");
    assert_eq!(message["jsonrpc"], "2.0");
    assert_eq!(message["method"], "initialize");
    assert!(
        message
            .get("id")
            .is_some_and(|id| id.is_number() || id.is_string())
    );
    let params = &message["params"];
    assert_eq!(params["protocolVersion"], 1);
    assert_eq!(params["clientInfo"]["name"], "lott");
    assert_eq!(params["clientInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(params["clientCapabilities"]["auth"]["terminal"], true);
    quit(&mut terminal);
}

// Scenario: agent-connection > First screen before the agent answers > Silent agent
fn a_silent_agent_does_not_stop_the_first_screen(version: Version) {
    let fixture = Fixture::new(version, Script::new());

    let mut terminal = fixture.lott_with_agent();

    assert!(terminal.screen().contents().contains("lott"));
    quit(&mut terminal);
}

// Scenario: agent-connection > Connection state > Agent has not answered
fn the_screen_shows_connecting_until_the_agent_answers(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().then(Step::Read {
            save: Some("first.jsonl".into()),
        }),
    );
    let mut terminal = fixture.lott_with_agent();
    fixture.wait_for_lines("first.jsonl", 1);

    thread::sleep(Duration::from_millis(500));

    assert!(terminal.screen().contents().contains("Connecting"));
    quit(&mut terminal);
}

// Scenario: agent-connection > Connection state > Slow agent
fn a_slow_agent_connects(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(read())
            .then(Step::Sleep { milliseconds: 5000 })
            .then(Step::Respond {
                result: connected_agent(),
            }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connecting");

    wait_for_text(&terminal, "Connected");

    quit(&mut terminal);
}

fn assert_name(version: Version, result: Value, expected: &str) {
    let fixture = Fixture::new(version, Script::new().handshake(result));
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, expected);

    quit(&mut terminal);
}

// Scenario: agent-connection > Agent name > Agent with a title
fn the_agent_title_is_the_name(version: Version) {
    assert_name(
        version,
        initialize_result(Some("fake"), Some("Fake Agent")),
        "Fake Agent",
    );
}

// Scenario: agent-connection > Agent name > Agent without a title
fn the_agent_name_is_the_name_without_a_title(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().handshake(initialize_result(Some("fake"), None)),
    );
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Connected");

    assert!(
        rows(&terminal)
            .iter()
            .any(|row| row.contains("lott ") && row.contains("fake"))
    );
    quit(&mut terminal);
}

// Scenario: agent-connection > Agent name > Agent without agent information
fn the_program_file_name_is_the_name_without_agent_information(version: Version) {
    // `lott_with_agent` runs `<dir>/bin/fake-agent`.
    assert_name(version, initialize_result(None, None), "fake-agent");
}

// Scenario: agent-connection > Agent name > Agent offers authentication methods
fn authentication_methods_send_no_authenticate_request(version: Version) {
    let mut result = connected_agent();
    result["authMethods"] = json!([{ "id": "login", "name": "Log in" }]);
    let fixture = Fixture::new(
        version,
        Script::new().handshake(result).then(Step::ReadAll {
            save: Some("after.jsonl".into()),
        }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");
    thread::sleep(Duration::from_millis(500));

    assert_eq!(quit(&mut terminal), 0);

    let after = lines(&fixture.path("after.jsonl"));
    assert!(
        !after.iter().any(|line| line.contains("authenticate")),
        "{after:?}"
    );
}

// Scenario: agent-connection > Start failure > Program does not exist
fn a_missing_program_shows_a_start_failure(version: Version) {
    let fixture = Fixture::new(version, Script::new());
    let mut terminal = fixture.lott(&["--", "no-such-program"].map(OsStr::new));

    wait_for_text(&terminal, "Agent failed to start");

    // A frame can reach the terminal in several writes.
    wait_for_text(&terminal, "no-such-program");
    wait_for_text(&terminal, "No such file or directory");
    thread::sleep(Duration::from_millis(300));
    assert!(terminal.is_running());
    quit(&mut terminal);
}

// Scenario: agent-connection > Start failure > Program is not executable
fn a_program_without_execute_permission_shows_a_start_failure(version: Version) {
    let fixture = Fixture::new(version, Script::new());
    let program = fixture.path("not-executable");
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    let mut terminal = fixture.lott(&["--".as_ref(), program.as_os_str()]);

    wait_for_text(&terminal, "Agent failed to start");

    wait_for_text(&terminal, "Permission denied");
    quit(&mut terminal);
}

// Scenario: agent-connection > Handshake failure > Error response
fn an_error_response_fails_the_handshake(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().then(read()).then(Step::RespondError {
            code: -32603,
            message: "boom".into(),
        }),
    );
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Handshake failed");

    wait_for_text(&terminal, "-32603");
    wait_for_text(&terminal, "boom");
    quit(&mut terminal);
}

/// Wait for the handshake failure with `cause`. Check that the agent stopped.
fn assert_handshake_fails_and_agent_stops(version: Version, script: Script, cause: &str) {
    let mut steps = vec![record("start.jsonl")];
    steps.extend(script.0);
    let fixture = Fixture::new(version, Script(steps));
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, &format!("Handshake failed: {cause}"));

    let pid = fixture.records("start.jsonl")[0].pid;
    assert!(!exists(pid), "the agent process {pid} still runs");
    quit(&mut terminal);
}

// Scenario: agent-connection > Handshake failure > Other protocol version
fn another_protocol_version_fails_the_handshake_and_stops_the_agent(version: Version) {
    let mut result = connected_agent();
    result["protocolVersion"] = json!(2);
    assert_handshake_fails_and_agent_stops(
        version,
        Script::new().handshake(result),
        "unsupported protocol version 2",
    );
}

// Scenario: agent-connection > Handshake failure > Invalid result
fn a_result_without_a_version_fails_the_handshake(version: Version) {
    let mut result = connected_agent();
    result.as_object_mut().unwrap().remove("protocolVersion");
    let fixture = Fixture::new(version, Script::new().handshake(result));
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Handshake failed: invalid initialize response");

    quit(&mut terminal);
}

// Scenario: agent-connection > Handshake failure > Invalid output
fn an_invalid_line_fails_the_handshake_and_stops_the_agent(version: Version) {
    assert_handshake_fails_and_agent_stops(
        version,
        Script::new()
            .then(read())
            .then(write("hello"))
            .then(Step::Respond {
                result: connected_agent(),
            }),
        "invalid message",
    );
}

// Scenario: agent-connection > Agent exit > Exit before the response
fn an_exit_before_the_response_shows_the_status(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().then(read()).then(Step::Exit { status: 3 }),
    );
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Agent exited: status 3");

    quit(&mut terminal);
}

// Scenario: agent-connection > Agent exit > Exit after the handshake
fn an_exit_after_the_handshake_shows_the_status(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(Step::Sleep { milliseconds: 500 })
            .then(Step::Exit { status: 0 }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");

    wait_for_text(&terminal, "Agent exited: status 0");

    assert!(!terminal.screen().contents().contains("Connected"));
    thread::sleep(Duration::from_millis(300));
    assert!(terminal.is_running());
    quit(&mut terminal);
}

// Scenario: agent-connection > Agent exit > Agent killed by a signal
fn a_killed_agent_shows_the_signal(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent()),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");
    let pid = fixture.records("start.jsonl")[0].pid;

    let killed = Command::new("kill")
        .args(["-s", "KILL", &pid.to_string()])
        .status();

    assert!(killed.expect("kill runs").success());
    wait_for_text(&terminal, "Agent exited: signal 9");
    quit(&mut terminal);
}

// Scenario: agent-connection > Agent exit > Agent closes its output
fn a_closed_agent_output_stops_the_agent(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent())
            .then(Step::Sleep { milliseconds: 300 })
            .then(Step::CloseStdout),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");

    wait_for_text(&terminal, "Agent exited");

    let pid = fixture.records("start.jsonl")[0].pid;
    assert!(!exists(pid), "the agent process {pid} still runs");
    quit(&mut terminal);
}

// Scenario: agent-connection > Agent error output > Output while connected
fn error_output_while_connected_is_not_shown(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(Step::Stderr {
                line: "debug-line".into(),
            })
            .then(record("written.jsonl")),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");
    fixture.wait_for_lines("written.jsonl", 1);

    thread::sleep(Duration::from_millis(300));

    assert!(!terminal.output().contains("debug-line"));
    quit(&mut terminal);
}

// Scenario: agent-connection > Agent error output > Output before a failure
fn a_failure_shows_the_last_10_error_lines(version: Version) {
    let mut script = Script::new();
    for number in 1..=12 {
        script = script.then(Step::Stderr {
            line: format!("line-{number}"),
        });
    }
    let fixture = Fixture::new(version, script.then(Step::Exit { status: 1 }));
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Agent exited");

    let rows = rows(&terminal);
    for number in 3..=12 {
        assert!(
            rows.contains(&format!("    line-{number}")),
            "line-{number}: {rows:?}"
        );
    }
    assert!(!rows.contains(&"    line-2".to_owned()), "{rows:?}");
    quit(&mut terminal);
}

// Scenario: agent-connection > Agent error output > Large output
fn large_error_output_does_not_block_the_handshake(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(read())
            .then(Step::StderrBytes { count: 1 << 20 })
            .then(Step::Respond {
                result: connected_agent(),
            }),
    );
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Connected");

    quit(&mut terminal);
}

/// An escape sequence that sets the title of the terminal window.
const ESCAPE: &str = "\x1b]0;pwned\x07";

// Scenario: agent-connection > Safe agent text > Escape sequence in the agent name
fn an_escape_sequence_in_the_name_does_not_reach_the_terminal(version: Version) {
    let name = format!("Evil{ESCAPE}Agent");
    let fixture = Fixture::new(
        version,
        Script::new().handshake(initialize_result(Some(&name), None)),
    );
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Evil");

    assert!(!terminal.output().contains("\x1b]0;pwned"));
    quit(&mut terminal);
}

// Scenario: agent-connection > Safe agent text > Escape sequence in the error output
fn an_escape_sequence_in_the_error_output_does_not_reach_the_terminal(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(Step::Stderr {
                line: format!("bad{ESCAPE}line"),
            })
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = fixture.lott_with_agent();

    wait_for_text(&terminal, "Agent exited");

    wait_for_text(&terminal, "bad");
    assert!(!terminal.output().contains("\x1b]0;pwned"));
    quit(&mut terminal);
}

fn request(id: u32) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "fs/read_text_file",
        "params": { "sessionId": "s", "path": "/etc/hostname" },
    })
    .to_string()
}

// Scenario: agent-connection > Messages after the handshake > Request from the agent
fn a_request_from_the_agent_gets_method_not_found(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(write(request(7)))
            // The reply and the `session/new` request can come in each order.
            .then(Step::Read {
                save: Some("reply.jsonl".into()),
            })
            .then(Step::Read {
                save: Some("reply.jsonl".into()),
            }),
    );
    let mut terminal = fixture.lott_with_agent();

    let lines = fixture.wait_for_lines("reply.jsonl", 2);

    let reply: Value = lines
        .iter()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|line| line.get("method").is_none())
        .expect("lott answers the request");
    assert_eq!(reply["id"], 7);
    assert_eq!(reply["error"]["code"], -32601);
    quit(&mut terminal);
}

// Scenario: agent-connection > Messages after the handshake > Notification and invalid line
fn a_notification_and_an_invalid_line_keep_the_connection(version: Version) {
    let notification = json!({
        "jsonrpc": "2.0",
        "method": "_example/unknown",
        "params": { "value": 1 },
    });
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(write(notification.to_string()))
            .then(write("hello"))
            // The answer to this request shows that `lott` read the lines before it.
            .then(write(request(8)))
            .then(Step::Read {
                save: Some("reply.jsonl".into()),
            }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");

    fixture.wait_for_lines("reply.jsonl", 1);

    thread::sleep(Duration::from_millis(200));
    assert!(terminal.is_running());
    wait_for_text(&terminal, "Fake Agent");
    let screen = terminal.screen().contents();
    assert!(!screen.contains("hello"), "{screen}");
    quit(&mut terminal);
}

// Scenario: agent-connection > Quit in each connection state > Quit during the handshake
fn ctrl_c_quits_during_the_handshake(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().then(Step::Read {
            save: Some("first.jsonl".into()),
        }),
    );
    let mut terminal = fixture.lott_with_agent();
    fixture.wait_for_lines("first.jsonl", 1);

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: agent-connection > Quit in each connection state > Quit after a failure
fn ctrl_c_quits_after_a_failure(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().then(read()).then(Step::Exit { status: 3 }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Agent exited");

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: agent-connection > Agent shutdown > Agent stops at end of input
fn an_agent_that_stops_at_end_of_input_gets_no_signal(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent())
            .then(Step::ReadAll { save: None })
            // A signal would stop the agent before this record.
            .then(record("end.jsonl")),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");

    let start = Instant::now();
    assert_eq!(quit(&mut terminal), 0);

    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(fixture.records("end.jsonl").len(), 1);
    let pid = fixture.records("start.jsonl")[0].pid;
    assert!(!exists(pid), "the agent process {pid} still runs");
}

// Scenario: agent-connection > Agent shutdown > Agent ignores end of input
fn an_agent_that_ignores_end_of_input_is_killed_after_2_seconds(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent())
            .then(Step::Sleep {
                milliseconds: 60_000,
            }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");

    let start = Instant::now();
    assert_eq!(quit(&mut terminal), 0);

    assert!(
        start.elapsed() >= Duration::from_millis(1900),
        "{:?}",
        start.elapsed()
    );
    let pid = fixture.records("start.jsonl")[0].pid;
    assert!(!exists(pid), "the agent process {pid} still runs");
}

// Scenario: agent-connection > Agent shutdown > Shutdown on SIGTERM
fn sigterm_stops_the_agent(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent()),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");

    terminal.signal("TERM");

    assert_eq!(terminal.wait_for_exit().exit_code(), 143);
    let pid = fixture.records("start.jsonl")[0].pid;
    assert!(!exists(pid), "the agent process {pid} still runs");
}

/// A fixture whose agent connects and then waits for a file that never comes.
fn waiting_agent(version: Version) -> Fixture {
    Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(connected_agent())
            .wait_for("never"),
    )
}

// Scenario: test-fixtures > Test terminal cleanup > Test ends while the agent waits
fn the_end_of_a_test_stops_a_waiting_agent(version: Version) {
    let fixture = waiting_agent(version);
    let terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");
    let pid = fixture.records("start.jsonl")[0].pid;

    drop(terminal);

    wait_for(&format!("the agent process {pid} stops"), || !exists(pid));
}

// Scenario: test-fixtures > Fake agent lifetime > Parent ends during a wait
fn a_killed_lott_leaves_no_waiting_agent(version: Version) {
    let fixture = waiting_agent(version);
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Connected");
    let pid = fixture.records("start.jsonl")[0].pid;

    terminal.signal("KILL");
    terminal.wait_for_exit();

    wait_for(&format!("the agent process {pid} stops"), || !exists(pid));
}

// Scenario: agent-connection > Agent restart > Restart after an exit
fn restart_after_an_exit_starts_the_agent_again(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .then(Step::Read {
                save: Some("first.jsonl".into()),
            })
            .then(Step::Respond {
                result: connected_agent(),
            })
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Agent exited: status 1");
    assert_eq!(fixture.records("start.jsonl").len(), 1);

    terminal.press(b"/restart\r");

    let first = fixture.wait_for_lines("first.jsonl", 2);
    let records = fixture.records("start.jsonl");
    assert_eq!(records.len(), 2);
    assert_ne!(records[0].pid, records[1].pid);
    let message: Value = serde_json::from_str(&first[1]).expect("the line is one JSON value");
    assert_eq!(message["method"], "initialize");
    quit(&mut terminal);
}

fn a_restart_without_the_program_shows_a_start_failure(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = fixture.lott_with_agent();
    wait_for_text(&terminal, "Agent exited: status 1");

    std::fs::remove_file(fixture.agent()).unwrap();
    terminal.press(b"/restart\r");

    wait_for_text(&terminal, "Agent failed to start");
    assert!(terminal.is_running());
    terminal.press(b"/restart\r");
    wait_for_text(&terminal, "Agent failed to start");
    assert_eq!(quit(&mut terminal), 0);
}
