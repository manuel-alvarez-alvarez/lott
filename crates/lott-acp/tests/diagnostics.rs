//! Wire-level rules of the `diagnostics` capability in `lott-acp`.
//!
//! This test binary also runs as the fake agent when passed `--fake-agent <script>`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use libtest_mimic::{Arguments, Trial};
use lott_acp::Acp;
use lott_acp::v1::Machine;
use lott_core::diagnostics::{
    Direction, EntryKind, IgnoreReason, LogEntry, MAX_ERROR_LINE_CHARS, WireItem, WireTap,
};
use lott_core::model::{ContentBlock, LocalId, PromptId, SessionId};
use lott_core::{AgentCommand, AgentPort, Connection, Event, ModelCommand, State};
use lott_fake_agent::{Script, Step, initialize_result, notification, session_update};
use serde_json::json;

const FAKE_AGENT: &str = "--fake-agent";
const TIMEOUT: Duration = Duration::from_secs(10);

macro_rules! trials {
    ($($name:ident),* $(,)?) => {
        vec![$(Trial::test(stringify!($name), || {
            $name();
            Ok(())
        })),*]
    };
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(FAKE_AGENT) {
        let text = std::fs::read_to_string(&args[2]).expect("the script file is readable");
        let script: Script = serde_json::from_str(&text).expect("the script is valid");
        return lott_fake_agent::run(&script);
    }
    let tests = trials![
        log_persists_across_a_new_agent_process,
        entry_of_a_request_records_direction_kind_method_id_and_size,
        entry_of_an_invalid_line_records_direction_kind_and_size,
        all_eight_ignored_causes_produce_their_reason,
        applied_message_has_no_ignored_mark,
        one_mib_stderr_line_keeps_10000_chars_and_agent_messages_continue,
        unknown_notification_and_stderr_do_not_change_transcript_or_footer,
        terminal_auth_env_is_redacted_in_protocol_log_and_wire_tap,
    ];
    libtest_mimic::run(&Arguments::from_args(), tests).exit_code()
}

struct RecordingTap(Mutex<Vec<WireItem>>);

impl RecordingTap {
    fn new() -> Arc<Self> {
        Arc::new(RecordingTap(Mutex::new(Vec::new())))
    }

    fn items(&self) -> Vec<WireItem> {
        self.0.lock().unwrap().clone()
    }
}

impl WireTap for RecordingTap {
    fn record(&self, item: &WireItem) -> Option<String> {
        self.0.lock().unwrap().push(item.clone());
        None
    }
}

fn fake_agent_command(dir: &tempfile::TempDir, name: &str, script: &Script) -> AgentCommand {
    let path = dir.path().join(name);
    script.write_to(&path);
    AgentCommand {
        program: std::env::current_exe().unwrap().into_os_string(),
        args: vec![FAKE_AGENT.into(), path.into_os_string()],
        ..AgentCommand::default()
    }
}

fn wait_until(claim: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < TIMEOUT, "timeout: {claim}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn connected_machine_with_session() -> Machine {
    let mut machine = Machine::new("fake-agent");
    let _ = machine.start();
    let _ = machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": initialize_result(Some("fake"), Some("Fake Agent")),
        })
        .to_string(),
    );
    let _ = machine.command(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    });
    let _ = machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": { "sessionId": "s1" },
        })
        .to_string(),
    );
    let _ = machine.take_wire();
    machine
}

fn receive_entry(machine: &mut Machine, line: &str) -> LogEntry {
    let _ = machine.receive(line);
    let wire = machine.take_wire();
    wire.iter()
        .find_map(|item| match item {
            WireItem::Message {
                direction: Direction::Receive,
                ..
            } => LogEntry::from_wire_item(item),
            _ => None,
        })
        .expect("received wire entry")
}

// Scenario: diagnostics > Protocol log in memory > Log after a new agent process
fn log_persists_across_a_new_agent_process() {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(Mutex::new(State::default()));

    // First agent process completes handshake and sends a notification.
    let first_script = Script::new()
        .handshake(initialize_result(Some("first"), Some("First Agent")))
        .then(Step::Write {
            line: notification("_vendor/first", json!({})),
        });
    let first_cmd = fake_agent_command(&dir, "first.json", &first_script);
    let s1 = Arc::clone(&state);
    let link1 = Acp::new().connect(
        first_cmd,
        Box::new(move |event| s1.lock().unwrap().update(Event::Agent(event))),
    );
    wait_until("first agent notification logged", || {
        state
            .lock()
            .unwrap()
            .protocol_log()
            .entries()
            .iter()
            .any(|e| e.method.as_deref() == Some("_vendor/first"))
    });
    link1.stop();
    let count_after_first = state.lock().unwrap().protocol_log().entries().len();
    assert!(count_after_first >= 3);

    // Second agent process starts (e.g. after terminal login) feeding the same State.
    let second_script =
        Script::new().handshake(initialize_result(Some("second"), Some("Second Agent")));
    let second_cmd = fake_agent_command(&dir, "second.json", &second_script);
    let s2 = Arc::clone(&state);
    let link2 = Acp::new().connect(
        second_cmd,
        Box::new(move |event| s2.lock().unwrap().update(Event::Agent(event))),
    );
    wait_until("second initialize request logged", || {
        state.lock().unwrap().protocol_log().entries().len() >= count_after_first + 2
    });
    link2.stop();

    let locked = state.lock().unwrap();
    let entries = locked.protocol_log().entries();
    assert_eq!(entries[0].method.as_deref(), Some("initialize"));
    assert_eq!(entries[0].direction, Direction::Send);
    assert!(
        entries
            .iter()
            .take(count_after_first)
            .any(|e| e.method.as_deref() == Some("_vendor/first"))
    );
    assert_eq!(
        entries[count_after_first].method.as_deref(),
        Some("initialize")
    );
    assert_eq!(entries[count_after_first].direction, Direction::Send);
    assert_eq!(entries[count_after_first].request_id.as_deref(), Some("1"));
}

// Scenario: diagnostics > Data of a log entry > Entry of a request
fn entry_of_a_request_records_direction_kind_method_id_and_size() {
    let mut machine = Machine::new("fake-agent");
    // Advance request IDs 1..=6 so the next request has id 7.
    let _ = machine.start(); // id 1: initialize
    let _ = machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": initialize_result(Some("fake"), None),
        })
        .to_string(),
    );
    let _ = machine.command(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }); // id 2
    let _ = machine.receive(
        &json!({ "jsonrpc": "2.0", "id": 2, "result": { "sessionId": "s1" } }).to_string(),
    );
    for n in 3..=6 {
        let _ = machine.command(ModelCommand::NewSession {
            local: LocalId(1),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        });
        let _ = machine.receive(
            &json!({ "jsonrpc": "2.0", "id": n, "result": { "sessionId": format!("s{n}") } })
                .to_string(),
        );
    }
    let _ = machine.take_wire();

    // Build a prompt whose serialized `session/prompt` JSON-RPC line is exactly 1024 bytes.
    let probe = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "session/prompt",
        "params": { "sessionId": "s1", "prompt": [{ "type": "text", "text": "" }] }
    })
    .to_string();
    let pad = "a".repeat(1024 - probe.len());
    let _ = machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(1),
        content: vec![ContentBlock::Text(pad)],
    });

    let wire = machine.take_wire();
    let entry = wire
        .iter()
        .find_map(LogEntry::from_wire_item)
        .expect("prompt request entry");

    assert_eq!(entry.direction, Direction::Send);
    assert_eq!(entry.kind, EntryKind::Request);
    assert_eq!(entry.method.as_deref(), Some("session/prompt"));
    assert_eq!(entry.request_id.as_deref(), Some("7"));
    assert_eq!(entry.size, 1024);
}

// Scenario: diagnostics > Data of a log entry > Entry of an invalid line
fn entry_of_an_invalid_line_records_direction_kind_and_size() {
    let mut machine = connected_machine_with_session();

    let entry = receive_entry(&mut machine, "hello");

    assert_eq!(entry.direction, Direction::Receive);
    assert_eq!(entry.kind, EntryKind::InvalidLine);
    assert_eq!(entry.size, 5);
    assert_eq!(entry.ignored, Some(IgnoreReason::InvalidLine));
}

// Scenario: diagnostics > Marks for ignored messages > Reason table
fn all_eight_ignored_causes_produce_their_reason() {
    let mut machine = connected_machine_with_session();

    let cases: Vec<(&str, String, IgnoreReason, &str)> = vec![
        (
            "invalid line",
            "not json".to_owned(),
            IgnoreReason::InvalidLine,
            "invalid line",
        ),
        (
            "unknown notification",
            notification("_vendor/ping", json!({})),
            IgnoreReason::UnknownNotification,
            "unknown notification",
        ),
        (
            "unknown update",
            session_update("s1", json!({ "sessionUpdate": "cursor_update" })),
            IgnoreReason::UnknownUpdate,
            "unknown update",
        ),
        (
            "unknown session",
            session_update(
                "no-such-session",
                json!({
                    "sessionUpdate": "agent_message_chunk",
                    "content": { "type": "text", "text": "hi" }
                }),
            ),
            IgnoreReason::UnknownSession,
            "unknown session",
        ),
        (
            "malformed",
            session_update("s1", json!({ "sessionUpdate": "agent_message_chunk" })),
            IgnoreReason::Malformed,
            "malformed",
        ),
        (
            "item dropped",
            session_update(
                "s1",
                json!({
                    "sessionUpdate": "plan",
                    "entries": [
                        { "content": "good", "priority": "high", "status": "pending" },
                        { "bad": true }
                    ]
                }),
            ),
            IgnoreReason::ItemDropped,
            "item dropped",
        ),
        (
            "unknown response",
            json!({ "jsonrpc": "2.0", "id": 999, "result": {} }).to_string(),
            IgnoreReason::UnknownResponse,
            "unknown response",
        ),
        (
            "unknown request",
            notification("$/cancel_request", json!({ "requestId": 777 })),
            IgnoreReason::UnknownRequest,
            "unknown request",
        ),
    ];

    for (label, line, expected_reason, expected_text) in cases {
        let entry = receive_entry(&mut machine, &line);
        assert_eq!(entry.ignored, Some(expected_reason), "case {label}");
        let row = entry.format_row(160, false);
        assert!(row.starts_with('⚠'), "case {label}: {row}");
        assert!(
            row.ends_with(&format!("ignored: {expected_text}")),
            "case {label}: {row}"
        );
    }
}

// Scenario: diagnostics > Marks for ignored messages > Message that lott applies
fn applied_message_has_no_ignored_mark() {
    let mut machine = connected_machine_with_session();

    let entry = receive_entry(
        &mut machine,
        &session_update(
            "s1",
            json!({
                "sessionUpdate": "agent_message_chunk",
                "content": { "type": "text", "text": "hello" }
            }),
        ),
    );

    assert_eq!(entry.ignored, None);
    let row = entry.format_row(120, false);
    assert!(!row.starts_with('⚠'), "{row}");
    assert!(!row.contains("ignored:"), "{row}");
}

// Scenario: diagnostics > Long line of the agent error output > Line of 1 MiB
fn one_mib_stderr_line_keeps_10000_chars_and_agent_messages_continue() {
    let dir = tempfile::tempdir().unwrap();
    let big_line = "e".repeat(1 << 20);
    let script = Script::new()
        .handshake(initialize_result(Some("fake"), Some("Fake Agent")))
        .then(Step::Stderr { line: big_line })
        .then(Step::Write {
            line: notification("_vendor/after_big_stderr", json!({})),
        });
    let cmd = fake_agent_command(&dir, "big_stderr.json", &script);
    let state = Arc::new(Mutex::new(State::default()));
    let s = Arc::clone(&state);

    let link = Acp::new().connect(
        cmd,
        Box::new(move |event| s.lock().unwrap().update(Event::Agent(event))),
    );

    wait_until("stderr line and following notification arrive", || {
        let locked = state.lock().unwrap();
        let has_err = !locked.protocol_log().errors().is_empty();
        let has_msg = locked
            .protocol_log()
            .entries()
            .iter()
            .any(|e| e.method.as_deref() == Some("_vendor/after_big_stderr"));
        has_err && has_msg
    });
    link.stop();

    let locked = state.lock().unwrap();
    assert!(matches!(locked.connection(), Connection::Connected { .. }));
    let err = &locked.protocol_log().errors()[0];
    assert_eq!(err.chars().count(), MAX_ERROR_LINE_CHARS);
}

// Scenario: diagnostics > Log is not in the transcript > Unknown notification
fn unknown_notification_and_stderr_do_not_change_transcript_or_footer() {
    let dir = tempfile::tempdir().unwrap();
    let script = Script::new()
        .handshake(initialize_result(Some("fake"), Some("Fake Agent")))
        .then(Step::Read { save: None }) // session/new
        .then(Step::Respond {
            result: json!({ "sessionId": "s1" }),
        })
        .then(Step::Write {
            line: notification("_vendor/ping", json!({})),
        })
        .then(Step::Stderr {
            line: "debug".into(),
        });
    let cmd = fake_agent_command(&dir, "unknown_notif.json", &script);
    let state = Arc::new(Mutex::new(State::default()));
    let s = Arc::clone(&state);

    let link = Acp::new().connect(
        cmd,
        Box::new(move |event| s.lock().unwrap().update(Event::Agent(event))),
    );
    wait_until("connected", || {
        matches!(
            state.lock().unwrap().connection(),
            Connection::Connected { .. }
        )
    });
    link.send(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    });
    wait_until("ping and stderr recorded", || {
        let locked = state.lock().unwrap();
        let has_ping = locked
            .protocol_log()
            .entries()
            .iter()
            .any(|e| e.method.as_deref() == Some("_vendor/ping"));
        let has_stderr = locked.protocol_log().errors().iter().any(|l| l == "debug");
        has_ping && has_stderr
    });
    link.stop();

    let locked = state.lock().unwrap();
    let session = locked.visible().expect("session is visible");
    assert!(session.timeline.items().is_empty());
    assert!(locked.notes().is_empty());
    assert_eq!(locked.footer_message(), None);
    assert_eq!(locked.message(), None);
    assert_eq!(locked.error(), None);
    assert!(
        locked
            .protocol_log()
            .entries()
            .iter()
            .any(|e| e.method.as_deref() == Some("_vendor/ping"))
    );
}

fn terminal_auth_env_is_redacted_in_protocol_log_and_wire_tap() {
    let dir = tempfile::tempdir().unwrap();
    let mut result = initialize_result(Some("fake"), Some("Fake Agent"));
    result["authMethods"] = json!([{
        "id": "term",
        "name": "Terminal login",
        "type": "terminal",
        "args": ["login"],
        "env": { "TOKEN": "s3cret" }
    }]);
    let script = Script::new().handshake(result);
    let cmd = fake_agent_command(&dir, "secret.json", &script);
    let tap = RecordingTap::new();
    let state = Arc::new(Mutex::new(State::default()));
    let s = Arc::clone(&state);

    let link = Acp::with_tap(Arc::clone(&tap) as Arc<dyn WireTap>).connect(
        cmd,
        Box::new(move |event| s.lock().unwrap().update(Event::Agent(event))),
    );
    wait_until("connected", || {
        matches!(
            state.lock().unwrap().connection(),
            Connection::Connected { .. }
        )
    });
    link.stop();

    // Protocol log detail shows `"TOKEN": "***"` and never holds `s3cret`.
    let locked = state.lock().unwrap();
    let resp = locked
        .protocol_log()
        .entries()
        .iter()
        .find(|e| e.direction == Direction::Receive && e.method.as_deref() == Some("initialize"))
        .expect("initialize response entry");
    let detail = resp.detail_lines(false).join("\n");
    assert!(detail.contains(r#""TOKEN": "***""#), "{detail}");
    assert!(!detail.contains("s3cret"), "{detail}");

    // Wire tap (which feeds the log file) also never receives `s3cret`.
    for item in tap.items() {
        if let WireItem::Message { text, .. } = item {
            assert!(!text.contains("s3cret"), "{text}");
        }
    }
}
