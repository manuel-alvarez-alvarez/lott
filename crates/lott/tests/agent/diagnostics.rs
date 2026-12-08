//! End-to-end PTY and fake-agent tests for the `diagnostics` capability.
//!
//! This test binary is also the fake agent when `LOTT_FAKE_AGENT_SCRIPT` is set.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{QUIT, Terminal, Version, VersionTest, flowing_text, in_both_versions};
use libtest_mimic::Trial;
use lott_acp::Acp;
use lott_core::model::{Item, LocalId};
use lott_core::{AgentCommand, AgentPort, Connection, Event, ModelCommand, State, WireTap};
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, initialize_result, notification};
use lott_host::{LogFile, SharedLogFile};
use serde_json::{Value, json};

const F12: &[u8] = b"\x1b[24~";

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests: &[VersionTest] = &[
        (
            "named_agent_env_secret_is_masked_in_status_view_and_log_file",
            named_agent_env_secret_is_masked_in_status_view_and_log_file,
        ),
        (
            "f12_opens_protocol_log_with_initialize_row",
            f12_opens_protocol_log_with_initialize_row,
        ),
        (
            "protocol_log_shows_no_messages_when_agent_failed_to_start",
            protocol_log_shows_no_messages_when_agent_failed_to_start,
        ),
        (
            "log_file_records_handshake_send_and_recv_lines",
            log_file_records_handshake_send_and_recv_lines,
        ),
        (
            "log_file_records_invalid_line_and_stderr_output",
            log_file_records_invalid_line_and_stderr_output,
        ),
        (
            "new_log_file_is_created_with_mode_0600",
            new_log_file_is_created_with_mode_0600,
        ),
        (
            "existing_log_file_keeps_prior_lines_and_mode_and_appends",
            existing_log_file_keeps_prior_lines_and_mode_and_appends,
        ),
        (
            "no_log_file_is_created_when_not_configured",
            no_log_file_is_created_when_not_configured,
        ),
        (
            "missing_log_directory_still_completes_handshake_and_shows_note",
            missing_log_directory_still_completes_handshake_and_shows_note,
        ),
        (
            "terminal_auth_env_secret_is_redacted_in_log_file_and_view",
            terminal_auth_env_secret_is_redacted_in_log_file_and_view,
        ),
        (
            "copy_message_writes_pretty_json_to_clipboard_and_shows_footer",
            copy_message_writes_pretty_json_to_clipboard_and_shows_footer,
        ),
        (
            "copy_error_output_line_writes_line_to_clipboard_and_shows_footer",
            copy_error_output_line_writes_line_to_clipboard_and_shows_footer,
        ),
        (
            "copy_message_over_ssh_writes_osc52_sequence_to_terminal",
            copy_message_over_ssh_writes_osc52_sequence_to_terminal,
        ),
        (
            "write_fault_adds_one_session_note_and_memory_log_keeps_ten_notifications",
            write_fault_adds_one_session_note_and_memory_log_keeps_ten_notifications,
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

    fn lott(&self, args: &[&OsStr]) -> Terminal {
        self.lott_with_env(args, &[])
    }

    fn lott_with_env(&self, args: &[&OsStr], extra_env: &[(&str, &OsStr)]) -> Terminal {
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        // Isolate from any user config file on the machine.
        command.env("XDG_CONFIG_HOME", self.path("empty-config"));
        for (key, value) in extra_env {
            if value.is_empty() {
                command.env_remove(key);
            } else {
                command.env(key, value);
            }
        }
        let terminal = Terminal::start(command);
        terminal.wait_for_first_screen();
        terminal
    }

    /// Install a fake `pbcopy` in `<dir>/bin/pbcopy` that records stdin to `clipboard.txt`.
    fn install_fake_pbcopy(&self) -> (PathBuf, std::ffi::OsString) {
        let out = self.path("clipboard.txt");
        let script_path = self.path("bin/pbcopy");
        let script = format!("#!/bin/sh\ncat > '{}'\n", out.display());
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut paths = vec![self.path("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        (out, std::env::join_paths(paths).unwrap())
    }
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        flowing_text(&terminal.screen()).contains(text)
    });
}

fn wait_for_lines(path: &Path, count: usize) -> Vec<String> {
    let start = Instant::now();
    loop {
        let lines: Vec<String> = std::fs::read_to_string(path)
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        if lines.len() >= count {
            return lines;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timeout waiting for {count} lines in {}; got {}",
            path.display(),
            lines.len()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn quit(terminal: &mut Terminal) -> u32 {
    terminal.press(QUIT);
    terminal.wait_for_exit().exit_code()
}

fn connected_agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

// Scenario: diagnostics > Protocol log view > Open with the key
fn f12_opens_protocol_log_with_initialize_row(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&["--".as_ref(), agent.as_os_str()]);
    wait_for_text(&terminal, "Connected");

    terminal.press(F12);

    wait_for_text(&terminal, "Protocol log");
    wait_for_text(&terminal, "request initialize #1");
    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Protocol log view > Agent that did not start
fn protocol_log_shows_no_messages_when_agent_failed_to_start(version: Version) {
    let fixture = Fixture::new(version, Script::new());
    let mut terminal = fixture.lott(&["--", "no-such-program-for-lott"].map(OsStr::new));
    wait_for_text(&terminal, "Agent failed to start");

    terminal.press(F12);

    wait_for_text(&terminal, "Protocol log");
    wait_for_text(&terminal, "No messages");
    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Log file > Lines of a handshake
fn log_file_records_handshake_send_and_recv_lines(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let log_path = fixture.path("acp.jsonl");
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&[
        OsStr::new("--log"),
        log_path.as_os_str(),
        OsStr::new("--"),
        agent.as_os_str(),
    ]);
    wait_for_text(&terminal, "Connected");

    let lines = wait_for_lines(&log_path, 2);
    let line1: Value = serde_json::from_str(&lines[0]).expect("line 1 is JSON");
    let line2: Value = serde_json::from_str(&lines[1]).expect("line 2 is JSON");

    assert_eq!(line1["dir"], "send");
    assert_eq!(line1["message"]["method"], "initialize");
    assert_eq!(line2["dir"], "recv");
    assert_eq!(line2["message"]["id"], 1);
    assert!(line2["message"].get("result").is_some(), "{line2}");

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Log file > Invalid line and error output
fn log_file_records_invalid_line_and_stderr_output(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(Step::Write {
                line: "hello".into(),
            })
            .then(Step::Stderr {
                line: "warn: slow".into(),
            }),
    );
    let log_path = fixture.path("acp.jsonl");
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&[
        OsStr::new("--log"),
        log_path.as_os_str(),
        OsStr::new("--"),
        agent.as_os_str(),
    ]);
    wait_for_text(&terminal, "Connected");

    // The stderr record can come after the fourth line.
    let start = Instant::now();
    let lines = loop {
        let lines = wait_for_lines(&log_path, 4);
        if lines.iter().any(|l| l.contains("warn: slow")) {
            break lines;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no stderr record"
        );
        thread::sleep(Duration::from_millis(10));
    };
    let parsed: Vec<Value> = lines
        .iter()
        .map(|l| serde_json::from_str(l).expect("valid json line"))
        .collect();

    assert!(
        parsed
            .iter()
            .any(|v| v["dir"] == "recv" && v["invalid"] == "hello"),
        "{parsed:?}"
    );
    assert!(
        parsed
            .iter()
            .any(|v| v["stderr"] == "warn: slow" && v.get("dir").is_none()),
        "{parsed:?}"
    );

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Path and mode of the log file > New file
fn new_log_file_is_created_with_mode_0600(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let log_path = fixture.path("new.jsonl");
    assert!(!log_path.exists());
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&[
        OsStr::new("--log"),
        log_path.as_os_str(),
        OsStr::new("--"),
        agent.as_os_str(),
    ]);
    wait_for_text(&terminal, "Connected");
    wait_for_lines(&log_path, 2);

    let mode = std::fs::metadata(&log_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Path and mode of the log file > File that exists
fn existing_log_file_keeps_prior_lines_and_mode_and_appends(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let log_path = fixture.path("existing.jsonl");
    std::fs::write(&log_path, "{\"prior\":1}\n{\"prior\":2}\n{\"prior\":3}\n").unwrap();
    std::fs::set_permissions(&log_path, std::fs::Permissions::from_mode(0o644)).unwrap();

    let agent = fixture.agent();
    let mut terminal = fixture.lott(&[
        OsStr::new("--log"),
        log_path.as_os_str(),
        OsStr::new("--"),
        agent.as_os_str(),
    ]);
    wait_for_text(&terminal, "Connected");

    let lines = wait_for_lines(&log_path, 5);
    assert_eq!(lines[0], r#"{"prior":1}"#);
    assert_eq!(lines[1], r#"{"prior":2}"#);
    assert_eq!(lines[2], r#"{"prior":3}"#);
    let line4: Value = serde_json::from_str(&lines[3]).unwrap();
    assert_eq!(line4["dir"], "send");
    assert_eq!(line4["message"]["method"], "initialize");

    let mode = std::fs::metadata(&log_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o644);

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Path and mode of the log file > No log file
fn no_log_file_is_created_when_not_configured(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&["--".as_ref(), agent.as_os_str()]);
    wait_for_text(&terminal, "Connected");
    assert_eq!(quit(&mut terminal), 0);

    let jsonl_files: Vec<PathBuf> = std::fs::read_dir(fixture.dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .collect();
    assert!(jsonl_files.is_empty(), "{jsonl_files:?}");
}

// Scenario: diagnostics > Fault of the log file > Directory that does not exist
fn missing_log_directory_still_completes_handshake_and_shows_note(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let bad_log = fixture.path("no/such/dir/acp.jsonl");
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&[
        OsStr::new("--log"),
        bad_log.as_os_str(),
        OsStr::new("--"),
        agent.as_os_str(),
    ]);

    wait_for_text(&terminal, "Fake Agent");
    // A long temporary path, as macOS gives, wraps inside a word: compare
    // the text without its white space.
    let compact = |text: &str| text.split_whitespace().collect::<String>();
    let expected_prefix = compact(&format!("Cannot write the log file {}:", bad_log.display()));
    terminal.wait_until("the screen shows the note", |t| {
        compact(&t.screen().contents()).contains(&expected_prefix)
    });
    let screen = compact(&terminal.screen().contents());
    assert_eq!(screen.matches(&expected_prefix).count(), 1, "{screen}");
    assert!(!fixture.path("no").exists());

    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Secrets in the diagnostics > Environment of a terminal auth method
fn terminal_auth_env_secret_is_redacted_in_log_file_and_view(version: Version) {
    let mut result = connected_agent();
    result["authMethods"] = json!([{
        "id": "term",
        "name": "Terminal login",
        "type": "terminal",
        "args": ["login"],
        "env": { "TOKEN": "s3cret" }
    }]);
    let fixture = Fixture::new(version, Script::new().handshake(result));
    let log_path = fixture.path("secret.jsonl");
    let agent = fixture.agent();
    let mut terminal = fixture.lott(&[
        OsStr::new("--log"),
        log_path.as_os_str(),
        OsStr::new("--"),
        agent.as_os_str(),
    ]);
    wait_for_text(&terminal, "Connected");
    let lines = wait_for_lines(&log_path, 2);
    let full_file = lines.join("\n");
    assert!(full_file.contains("***"), "{full_file}");
    assert!(!full_file.contains("s3cret"), "{full_file}");

    // Open protocol log and expand the initialize response, the second row.
    // The session start sends `session/new` after it, so the last row is not it.
    terminal.press(F12);
    wait_for_text(&terminal, "response initialize #1");
    terminal.press(b"g");
    terminal.press(b"j");
    terminal.press(b"\r");
    // A v2 auth method has its `env` as a list of `name` and `value` (acp-v2,
    // Auth of version 2).
    let secret = match version {
        Version::V1 => r#""TOKEN": "***""#,
        Version::V2 => r#""value": "***""#,
    };
    wait_for_text(&terminal, secret);
    assert!(!terminal.screen().contents().contains("s3cret"));

    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Secrets in the diagnostics > Environment of a named agent
fn named_agent_env_secret_is_masked_in_status_view_and_log_file(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let config = fixture.path("config.toml");
    std::fs::write(
        &config,
        format!(
            "[agents.claude]\ncommand = \"{}\"\nenv = {{ API_KEY = \"s3cret\" }}\n",
            fixture.agent().display()
        ),
    )
    .unwrap();
    let log_path = fixture.path("acp.jsonl");
    let mut terminal = fixture.lott(&[
        OsStr::new("--config"),
        config.as_os_str(),
        OsStr::new("--log"),
        log_path.as_os_str(),
        OsStr::new("claude"),
    ]);
    wait_for_text(&terminal, "Connected");

    terminal.press(b"/status\r");
    wait_for_text(&terminal, "API_KEY=\u{2022}\u{2022}\u{2022}");
    assert!(!terminal.screen().contents().contains("s3cret"));
    let file = std::fs::read_to_string(&log_path).expect("the log file exists");
    assert!(!file.is_empty(), "the log file has the handshake");
    assert!(!file.contains("s3cret"), "{file}");

    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: diagnostics > Copy from the log > Copy a message
fn copy_message_writes_pretty_json_to_clipboard_and_shows_footer(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let (clipboard_path, path_env) = fixture.install_fake_pbcopy();
    let agent = fixture.agent();
    let mut terminal = fixture.lott_with_env(
        &[OsStr::new("--"), agent.as_os_str()],
        &[
            ("PATH", path_env.as_os_str()),
            ("SSH_CONNECTION", OsStr::new("")),
            ("SSH_TTY", OsStr::new("")),
        ],
    );
    wait_for_text(&terminal, "Connected");

    terminal.press(F12);
    wait_for_text(&terminal, "request initialize #1");
    // Move cursor to the initialize request row (first row) and copy with `y`.
    terminal.press(b"g");
    terminal.press(b"y");

    wait_for_text(&terminal, "Copied 1 message (pbcopy)");
    let copied = std::fs::read_to_string(&clipboard_path).expect("clipboard file written");
    let parsed: Value = serde_json::from_str(&copied).expect("copied text is valid JSON");
    assert_eq!(parsed["method"], "initialize");
    let number = protocol_number(version);
    assert_eq!(parsed["params"]["protocolVersion"], number);
    assert!(
        copied.contains("\n  \"method\": \"initialize\""),
        "{copied}"
    );
    let line = format!("\n    \"protocolVersion\": {number}");
    assert!(copied.contains(&line), "{copied}");

    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

fn copy_error_output_line_writes_line_to_clipboard_and_shows_footer(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(connected_agent())
            .then(Step::Stderr {
                line: "warn: slow".into(),
            }),
    );
    let (clipboard_path, path_env) = fixture.install_fake_pbcopy();
    let agent = fixture.agent();
    let mut terminal = fixture.lott_with_env(
        &[OsStr::new("--"), agent.as_os_str()],
        &[
            ("PATH", path_env.as_os_str()),
            ("SSH_CONNECTION", OsStr::new("")),
            ("SSH_TTY", OsStr::new("")),
        ],
    );
    wait_for_text(&terminal, "Connected");

    terminal.press(F12);
    wait_for_text(&terminal, "Protocol log");
    terminal.press(b"\t");
    wait_for_text(&terminal, "warn: slow");
    terminal.press(b"y");

    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
    let copied = std::fs::read_to_string(&clipboard_path).expect("clipboard file written");
    assert_eq!(copied, "warn: slow");

    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

fn copy_message_over_ssh_writes_osc52_sequence_to_terminal(version: Version) {
    let fixture = Fixture::new(version, Script::new().handshake(connected_agent()));
    let agent = fixture.agent();
    let mut terminal = fixture.lott_with_env(
        &[OsStr::new("--"), agent.as_os_str()],
        &[
            ("SSH_TTY", OsStr::new("/dev/pts/3")),
            ("TMUX", OsStr::new("")),
        ],
    );
    wait_for_text(&terminal, "Connected");

    terminal.press(F12);
    wait_for_text(&terminal, "request initialize #1");
    terminal.press(b"g");
    terminal.press(b"y");

    wait_for_text(&terminal, "Copied 1 message (osc52)");
    let output = terminal.output();
    let marker = "\x1b]52;c;";
    let start = output.find(marker).expect("OSC 52 sequence emitted") + marker.len();
    let end = output[start..]
        .find("\x1b\\")
        .expect("OSC 52 terminated with ST")
        + start;
    let decoded = decode_base64(&output[start..end]);
    let text = String::from_utf8(decoded).expect("valid UTF-8 payload");
    assert!(text.contains("\n  \"method\": \"initialize\""), "{text}");
    let line = format!("\n    \"protocolVersion\": {}", protocol_number(version));
    assert!(text.contains(&line), "{text}");

    terminal.press(b"q");
    assert_eq!(quit(&mut terminal), 0);
}

/// The number of `protocolVersion` in the `initialize` request of `version`.
fn protocol_number(version: Version) -> u64 {
    match version {
        Version::V1 => 1,
        Version::V2 => 2,
    }
}

fn decode_base64(input: &str) -> Vec<u8> {
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a' + 26)),
            b'0'..=b'9' => Some(u32::from(b - b'0' + 52)),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    for chunk in input.as_bytes().chunks(4) {
        let a = val(chunk[0]).unwrap();
        let b = val(chunk[1]).unwrap();
        out.push(((a << 2) | (b >> 4)) as u8);
        if chunk.get(2) != Some(&b'=') {
            let c = val(chunk[2]).unwrap();
            out.push((((b & 0xF) << 4) | (c >> 2)) as u8);
            if chunk.get(3) != Some(&b'=') {
                let d = val(chunk[3]).unwrap();
                out.push((((c & 0x3) << 6) | d) as u8);
            }
        }
    }
    out
}

/// Writer that succeeds for `allow` writes and then returns an I/O error.
struct FailAfter {
    remaining: usize,
}

impl Write for FailAfter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.remaining > 0 {
            self.remaining -= 1;
            Ok(buf.len())
        } else {
            Err(io::Error::other("disk full"))
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// Scenario: diagnostics > Fault of the log file > Write fault during the run
fn write_fault_adds_one_session_note_and_memory_log_keeps_ten_notifications(version: Version) {
    let mut script = Script::new()
        .handshake(connected_agent())
        .then(Step::Read { save: None }) // session/new
        .then(Step::Respond {
            result: json!({ "sessionId": "s1" }),
        })
        // Trigger a write fault, then send 10 notifications.
        .then(Step::Write {
            line: notification("_vendor/trigger_fault", json!({})),
        });
    for i in 1..=10 {
        script = script.then(Step::Write {
            line: notification(&format!("_vendor/after_fault_{i}"), json!({})),
        });
    }
    let fixture = Fixture::new(version, script);

    // Allow the first 4 wire writes (initialize req/resp, session/new req/resp),
    // then fail on the next write during the run.
    let log_path = fixture.path("acp.jsonl");
    let log_file = LogFile::with_writer(
        fixture.dir.path(),
        None,
        log_path.clone(),
        Box::new(FailAfter { remaining: 4 }),
        false,
    );
    let shared = SharedLogFile::from_log_file(log_file);
    let acp = Acp::with_tap(Arc::new(shared) as Arc<dyn WireTap>);

    let state = Arc::new(Mutex::new(State::default()));
    let s = Arc::clone(&state);
    // The agent gets the script path through the environment entries of the
    // command. A script file that the test writes and runs at once can fail
    // with "Text file busy", when another test thread forks in between.
    let link = acp.connect(
        AgentCommand {
            program: fixture.agent().into_os_string(),
            args: Vec::new(),
            env: [(
                SCRIPT_VARIABLE.to_owned(),
                fixture.path("script.json").display().to_string(),
            )]
            .into(),
            protocol: Default::default(),
        },
        Box::new(move |event| s.lock().unwrap().update(Event::Agent(event))),
    );

    let wait_until = |claim: &str, holds: &dyn Fn(&State) -> bool| {
        let start = Instant::now();
        while !holds(&state.lock().unwrap()) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timeout: {claim}"
            );
            thread::sleep(Duration::from_millis(10));
        }
    };

    wait_until("agent connected", &|st| {
        matches!(st.connection(), Connection::Connected { .. })
    });
    link.send(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: fixture.dir.path().to_path_buf(),
        additional_directories: Vec::new(),
    });
    wait_until("all 10 post-fault notifications in memory log", &|st| {
        st.protocol_log()
            .entries()
            .iter()
            .any(|e| e.method.as_deref() == Some("_vendor/after_fault_10"))
    });
    link.stop();

    let locked = state.lock().unwrap();
    let session = locked.visible().expect("session s1 is visible");
    let notes: Vec<&str> = session
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note.text.as_str()),
            _ => None,
        })
        .collect();
    // The ignored notifications have one note of their own.
    let ignored: Vec<&str> = notes
        .iter()
        .copied()
        .filter(|note| note.starts_with("lott ignored"))
        .collect();
    assert_eq!(ignored.len(), 1, "one ignored note, got {notes:?}");
    let notes: Vec<&str> = notes
        .into_iter()
        .filter(|note| !note.starts_with("lott ignored"))
        .collect();
    assert_eq!(notes.len(), 1, "expected 1 fault note, got {notes:?}");
    assert!(
        notes[0].starts_with(&format!(
            "Cannot write the log file {}:",
            log_path.display()
        )),
        "unexpected note: {}",
        notes[0]
    );

    let entries = locked.protocol_log().entries();
    for i in 1..=10 {
        let expected = format!("_vendor/after_fault_{i}");
        assert!(
            entries
                .iter()
                .any(|e| e.method.as_deref() == Some(expected.as_str())),
            "missing {expected} in protocol log"
        );
    }
}
