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

use common::{QUIT, Terminal, Version, VersionTest, in_both_versions, in_v1_only};
use libtest_mimic::Arguments;
use lott_fake_agent::{
    SCRIPT_VARIABLE, Script, Step, agent_message_chunk, initialize_result, initialize_result_with,
    permission_request, session_capabilities, session_info_update,
};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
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
            "a_login_error_opens_the_login_view_and_not_session_failed",
            a_login_error_opens_the_login_view_and_not_session_failed,
        ),
        (
            "a_new_try_after_a_failure_keeps_the_draft",
            a_new_try_after_a_failure_keeps_the_draft,
        ),
        (
            "live_session_limit_stops_at_eight_live_sessions",
            live_session_limit_stops_at_eight_live_sessions,
        ),
        (
            "switching_sessions_keeps_drafts_updates_and_jumps_to_waiting",
            switching_sessions_keeps_drafts_updates_and_jumps_to_waiting,
        ),
        (
            "session_list_requests_cwd_toggles_scope_and_filters",
            session_list_requests_cwd_toggles_scope_and_filters,
        ),
        (
            "session_list_error_stays_and_retries_on_enter",
            session_list_error_stays_and_retries_on_enter,
        ),
        (
            "the_resume_line_comes_after_the_terminal_restore",
            the_resume_line_comes_after_the_terminal_restore,
        ),
        (
            "continue_opens_the_newest_session_of_the_directory",
            continue_opens_the_newest_session_of_the_directory,
        ),
        (
            "an_added_directory_goes_to_the_session_and_the_index_file_has_it",
            an_added_directory_goes_to_the_session_and_the_index_file_has_it,
        ),
    ];
    let mut trials = in_both_versions(tests);
    // Only v1: the scenario names `session/load`, which v2 does not have
    // (acp-v2, Methods that version 2 does not have).
    trials.extend(in_v1_only(&[(
        "resume_with_an_id_opens_that_session_in_the_directory_of_the_run",
        resume_with_an_id_opens_that_session_in_the_directory_of_the_run,
    )]));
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
        self.lott_with(&[], &[])
    }

    /// Start `lott <options> -- <dir>/bin/fake-agent` with the environment
    /// entries `env`.
    fn lott_with(&self, options: &[&OsStr], env: &[(&str, &Path)]) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(options);
        command.args(args);
        for (name, value) in env {
            command.env(name, value);
        }
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let terminal = Terminal::start(command);
        // A fast agent can replace the start view before a first screen shows.
        terminal.wait_until("the full screen opens", |terminal| {
            terminal.screen().alternate_screen()
        });
        terminal
    }

    fn wait_for_line_count(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        let start = Instant::now();
        while lines(&path).len() < count {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timeout waiting for {count} lines in {name} (got {})",
                lines(&path).len()
            );
            thread::sleep(Duration::from_millis(10));
        }
        lines(&path)
    }

    fn wait_for_lines(&self, name: &str) -> Vec<String> {
        self.wait_for_line_count(name, 1)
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
fn the_session_request_has_the_directory_of_the_run(version: Version) {
    let fixture = Fixture::new(
        version,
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
fn an_unanswered_session_request_shows_the_starting_session(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().handshake(agent()).then(Step::Read {
            save: Some("new.jsonl".into()),
        }),
    );
    let mut terminal = fixture.lott();
    fixture.wait_for_lines("new.jsonl");

    wait_for_text(&terminal, "Starting session");

    // A frame can reach the terminal in several writes.
    wait_for_text(&terminal, "Connected");
    wait_for_text(&terminal, "Fake Agent");
    quit(&mut terminal);
}

// Scenario: sessions > First session > Session is ready
fn the_answer_makes_the_session_ready(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = fixture.lott();

    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("Fake Agent") && !screen.contains("Starting session")
    });

    quit(&mut terminal);
}

// Scenario: sessions > Session start failure > First session fails
fn a_failed_first_session_shows_the_error(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session_error(-32603, "boom"),
    );
    let mut terminal = fixture.lott();

    wait_for_text(&terminal, "Session failed");

    wait_for_text(&terminal, "Error -32603: boom");
    quit(&mut terminal);
}

// The login view of the capability `authentication` is not part of this test.
fn a_login_error_shows_no_session_failed_text(version: Version) {
    let fixture = Fixture::new(
        version,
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

// Scenario: sessions > Session start failure > Agent needs a login
fn a_login_error_opens_the_login_view_and_not_session_failed(version: Version) {
    let mut init = agent();
    init["authMethods"] = json!([{ "id": "api-key", "name": "API key" }]);
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(init)
            .new_session_error(-32000, "Authentication required"),
    );
    let terminal = fixture.lott();

    wait_for_text(&terminal, "Log in to Fake Agent");

    let screen = terminal.screen().contents();
    assert!(!screen.contains("Session failed"), "{screen}");
}

// Scenario: sessions > Draft and queue after a setup failure > New try after a failure
fn a_new_try_after_a_failure_keeps_the_draft(version: Version) {
    let fixture = Fixture::new(
        version,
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

fn agent_with_list() -> Value {
    let mut result = initialize_result_with(json!({ "sessionCapabilities": { "list": {} } }));
    result["agentInfo"] = json!({ "name": "fake", "title": "Fake Agent", "version": "0.0.0" });
    result
}

// Scenario: sessions > Live session limit > New session at the limit
fn live_session_limit_stops_at_eight_live_sessions(version: Version) {
    let mut script = Script::new().handshake(agent());
    for i in 1..=8 {
        script = script.new_session(&format!("s{i}"), Some("new.jsonl".into()));
    }
    let fixture = Fixture::new(version, script);
    let mut terminal = fixture.lott();
    fixture.wait_for_line_count("new.jsonl", 1);
    wait_for_text_gone(&terminal, "Starting session");

    for expected in 2..=8 {
        terminal.press(b"\x0e");
        fixture.wait_for_line_count("new.jsonl", expected);
        wait_for_text_gone(&terminal, "Starting session");
    }

    // 9th Ctrl+N hits the limit of 8 live sessions.
    terminal.press(b"\x0e");
    wait_for_text(&terminal, "Close a session first (8 live sessions)");
    assert_eq!(lines(&fixture.path("new.jsonl")).len(), 8);
    quit(&mut terminal);
}

// Scenario: sessions > State of each live session > Update for a session that is not visible
// Scenario: sessions > Next session that waits > Jump to the session that waits
fn switching_sessions_keeps_drafts_updates_and_jumps_to_waiting(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .new_session("s2", Some("s2.jsonl".into()))
            .then(Step::Write {
                line: agent_message_chunk("s1", "done"),
            })
            .then(Step::Write {
                line: permission_request(
                    "p1",
                    "s1",
                    json!({ "toolCallId": "tc1", "title": "Run test" }),
                    json!([{ "optionId": "allow", "name": "Allow", "kind": "allow_once" }]),
                ),
            }),
    );
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Fake Agent");
    wait_for_text_gone(&terminal, "Starting session");

    // Type draft on s1, then create s2.
    terminal.press(b"later");
    wait_for_text(&terminal, "later");
    terminal.press(b"\x0e");
    fixture.wait_for_lines("s2.jsonl");
    wait_for_text_gone(&terminal, "Starting session");
    wait_for_text(&terminal, "2 sessions, 1 wait");

    // s2 does not show the message sent to s1.
    assert!(!terminal.screen().contents().contains("done"));

    // Alt+W jumps to s1 (which has the waiting permission request).
    terminal.press(b"\x1bw");
    wait_for_text(&terminal, "done");
    // The dialog of the request takes the place of the composer. The user
    // answers it after the key guard, and the draft shows again.
    wait_for_text(&terminal, "Permission · Run test");
    std::thread::sleep(std::time::Duration::from_millis(600));
    terminal.press(b"1");
    wait_for_text(&terminal, "later");

    // Clear the draft, then quit. No session works any more.
    terminal.press(b"\x03");
    wait_for_text_gone(&terminal, "later");
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: sessions > Stored sessions from the agent > List of this directory
// Scenario: sessions > Stored sessions from the agent > Change to all directories
// Scenario: sessions > Filter of the session list > Filter by title
fn session_list_requests_cwd_toggles_scope_and_filters(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent_with_list())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .list_sessions(
                json!([
                    { "sessionId": "s9", "cwd": "/work/app", "title": "Fix docs", "updatedAt": "2026-12-06T09:00:00Z" }
                ]),
                None,
                Some("list.jsonl".into()),
            )
            .list_sessions(
                json!([
                    { "sessionId": "s8", "cwd": "/work/other", "title": "Other dir", "updatedAt": "2026-12-06T10:00:00Z" }
                ]),
                None,
                Some("list.jsonl".into()),
            ),
    );
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Fake Agent");
    wait_for_text_gone(&terminal, "Starting session");

    // Press F2 to open the session list.
    terminal.press(b"\x1bOQ");
    let first_reqs = fixture.wait_for_line_count("list.jsonl", 1);
    let first: Value = serde_json::from_str(&first_reqs[0]).unwrap();
    assert_eq!(first["method"], "session/list");
    assert!(first["params"]["cwd"].is_string(), "{first}");
    assert!(first["params"].get("cursor").is_none(), "{first}");

    wait_for_text(&terminal, "this directory ──");
    wait_for_text(&terminal, "Port race");
    wait_for_text(&terminal, "Fix docs");

    // Filter by title.
    terminal.press(b"port");
    wait_for_text_gone(&terminal, "Fix docs");
    assert!(terminal.screen().contents().contains("Port race"));

    // Clear filter and press Tab to switch to all directories.
    terminal.press(b"\x7f\x7f\x7f\x7f");
    terminal.press(b"\t");
    let all_reqs = fixture.wait_for_line_count("list.jsonl", 2);
    let second: Value = serde_json::from_str(&all_reqs[1]).unwrap();
    assert_eq!(second["method"], "session/list");
    assert!(second["params"].get("cwd").is_none(), "{second}");
    assert!(second["params"].get("cursor").is_none(), "{second}");

    wait_for_text(&terminal, "all directories ──");
    wait_for_text(&terminal, "Other dir");
    wait_for_text(&terminal, "/work/other");

    // Esc closes the session list, then quit.
    terminal.press(b"\x1b");
    wait_for_text_gone(&terminal, "all directories ──");
    quit(&mut terminal);
}

// Scenario: sessions > Failure of the session list > Error on the second page
// Scenario: sessions > Failure of the session list > Try again
fn session_list_error_stays_and_retries_on_enter(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent_with_list())
            .new_session("s1", None)
            .list_sessions(
                json!([
                    { "sessionId": "s2", "cwd": "/work/app", "title": "First page" }
                ]),
                Some("c2"),
                Some("list.jsonl".into()),
            )
            .list_sessions_error(-32603, "boom", Some("list.jsonl".into()))
            .list_sessions(
                json!([
                    { "sessionId": "s3", "cwd": "/work/app", "title": "Second page" }
                ]),
                None,
                Some("list.jsonl".into()),
            ),
    );
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Fake Agent");
    wait_for_text_gone(&terminal, "Starting session");

    // F2 opens the list; short first page immediately fetches cursor c2, which errors.
    terminal.press(b"\x1bOQ");
    let reqs = fixture.wait_for_line_count("list.jsonl", 2);
    let page2: Value = serde_json::from_str(&reqs[1]).unwrap();
    assert_eq!(page2["params"]["cursor"], "c2");
    wait_for_text(&terminal, "First page");
    wait_for_text(&terminal, "Error -32603: boom");

    // End selects the error row, Enter retries with cursor c2.
    terminal.press(b"\x1b[F");
    terminal.press(b"\r");
    let reqs = fixture.wait_for_line_count("list.jsonl", 3);
    let retry: Value = serde_json::from_str(&reqs[2]).unwrap();
    assert_eq!(retry["params"]["cursor"], "c2");
    wait_for_text(&terminal, "Second page");

    terminal.press(b"\x1b");
    wait_for_text_gone(&terminal, "this directory ──");
    quit(&mut terminal);
}

// Scenario: sessions > Additional directories > Agent takes more directories
// Scenario: sessions > Local session index > New session is in the index
fn an_added_directory_goes_to_the_session_and_the_index_file_has_it(version: Version) {
    let capabilities = json!({ "sessionCapabilities": { "additionalDirectories": {} } });
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(initialize_result_with(capabilities))
            .new_session("s1", Some("new.jsonl".into())),
    );
    let lib = fixture.path("lib");
    std::fs::create_dir(&lib).unwrap();
    let state = fixture.path("state");
    let mut terminal = fixture.lott_with(
        &["--add-dir".as_ref(), lib.as_os_str()],
        &[("XDG_STATE_HOME", &state)],
    );

    let request: Value = serde_json::from_str(&fixture.wait_for_lines("new.jsonl")[0]).unwrap();
    let directories = request["params"]["additionalDirectories"]
        .as_array()
        .expect("a list of directories");
    assert_eq!(directories.len(), 1);
    let directory = PathBuf::from(directories[0].as_str().unwrap());
    assert_eq!(
        directory.canonicalize().unwrap(),
        lib.canonicalize().unwrap()
    );

    let index = state.join("lott/sessions.json");
    let start = Instant::now();
    let file: Value = loop {
        if let Ok(text) = std::fs::read_to_string(&index)
            && let Ok(file) = serde_json::from_str::<Value>(&text)
        {
            break file;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no index file");
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(file["version"], 1);
    let entry = &file["sessions"][0];
    assert_eq!(entry["sessionId"], "s1");
    let cwd = PathBuf::from(entry["cwd"].as_str().unwrap());
    assert_eq!(
        cwd.canonicalize().unwrap(),
        fixture.dir.path().canonicalize().unwrap()
    );
    quit(&mut terminal);
}

fn agent_that_loads() -> Value {
    initialize_result_with(session_capabilities(true, &["list"]))
}

// Scenario: sessions > Resume hint at the exit > One session with a prompt
fn the_resume_line_comes_after_the_terminal_restore(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent_that_loads())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .end_turn("end_turn"),
    );
    let mut terminal = fixture.lott();
    terminal.wait_until("the first session is ready", |t| {
        let screen = t.screen().contents();
        screen.contains("Write a request.")
            && screen.contains("Connected")
            && !screen.contains("Starting session")
    });

    terminal.press(b"hi\r");
    wait_for_text(&terminal, "»  hi");
    wait_for_text_gone(&terminal, "Working");
    // The keys quit only when the turn has ended. Its note shows then.
    wait_for_text(&terminal, "Done in");
    quit(&mut terminal);

    let output = terminal.output();
    let after = &output[output.rfind(common::LEAVE_ALTERNATE_SCREEN).unwrap()..];
    let line = format!(
        "lott --resume s1 -- {}  # Port race",
        fixture.path("bin/fake-agent").display()
    );
    assert!(after.contains(&line), "{after:?}");
}

// Scenario: sessions > Resume option > Resume by ID
fn resume_with_an_id_opens_that_session_in_the_directory_of_the_run(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent_that_loads())
            .open_session(Some("open.jsonl".into())),
    );
    let mut terminal = fixture.lott_with(&["--resume".as_ref(), "s9".as_ref()], &[]);

    let request: Value = serde_json::from_str(&fixture.wait_for_lines("open.jsonl")[0]).unwrap();

    assert_eq!(request["method"], "session/load");
    assert_eq!(request["params"]["sessionId"], "s9");
    let cwd = PathBuf::from(request["params"]["cwd"].as_str().expect("a cwd"));
    assert_eq!(
        cwd.canonicalize().unwrap(),
        fixture.dir.path().canonicalize().unwrap()
    );
    quit(&mut terminal);
}

// Scenario: sessions > Continue the last session > Newest session on the second page
fn continue_opens_the_newest_session_of_the_directory(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent_that_loads())
            .list_sessions(
                json!([{ "sessionId": "s1", "cwd": "/work/app", "updatedAt": "2026-12-01T00:00:00Z" }]),
                Some("c2"),
                None,
            )
            .list_sessions(
                json!([{ "sessionId": "s2", "cwd": "/work/app", "updatedAt": "2026-12-05T00:00:00Z" }]),
                None,
                None,
            )
            .open_session(Some("open.jsonl".into())),
    );
    let mut terminal = fixture.lott_with(&["--continue".as_ref()], &[]);

    let request: Value = serde_json::from_str(&fixture.wait_for_lines("open.jsonl")[0]).unwrap();

    // v2 opens a stored session with `session/resume` (acp-v2, Open a stored
    // session with a replay).
    let method = match version {
        Version::V1 => "session/load",
        Version::V2 => "session/resume",
    };
    assert_eq!(request["method"], method);
    assert_eq!(request["params"]["sessionId"], "s2");
    quit(&mut terminal);
}
