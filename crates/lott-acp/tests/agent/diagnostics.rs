//! Wire-level rules of the `diagnostics` capability in `lott-acp`.
//!
//! This test binary also runs as the fake agent when passed `--fake-agent`.
//! The agent reads its script from the file that the environment names.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use libtest_mimic::Trial;
use lott_acp::Acp;
use lott_core::catalog::SelectedAgent;
use lott_core::diagnostics::{
    Direction, EntryKind, IgnoreReason, LogEntry, MAX_ERROR_LINE_CHARS, WireItem, WireTap,
};
use lott_core::model::{ContentBlock, Item, LocalId, PromptId, SessionId};
use lott_core::settings::Protocol;
use lott_core::settings::{AgentSettings, Provider};
use lott_core::{
    AgentCommand, AgentPort, Connection, Event, ModelCommand, Settings, State, action,
};
use lott_fake_agent::{
    SCRIPT_VARIABLE, Script, Step, V2_VARIABLE, initialize_result, items_plan, notification,
    plan_entry, session_update,
};
use serde_json::json;

// This file has its own `main`, so it does not use the test macro of `common`.
use crate::common;

use crate::common::{Machine, Version};

use crate::FAKE_AGENT;
const TIMEOUT: Duration = Duration::from_secs(10);

/// One trial for each test and version, with the names `v1::<name>` and
/// `v2::<name>`. Each test takes the [`Version`] of its run.
macro_rules! trials {
    ($($name:ident),* $(,)?) => {
        [Version::V1, Version::V2]
            .into_iter()
            .flat_map(|version| {
                let prefix = match version {
                    Version::V1 => "v1",
                    Version::V2 => "v2",
                };
                [$(test_trial!(format!("{prefix}::{}", stringify!($name)), move || {
                    $name(version);
                    Ok(())
                })),*]
            })
            .collect::<Vec<_>>()
    };
}

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let mut tests = trials![
        log_persists_across_a_new_agent_process,
        entry_of_a_request_records_direction_kind_method_id_and_size,
        entry_of_an_invalid_line_records_direction_kind_and_size,
        all_eight_ignored_causes_produce_their_reason,
        applied_message_has_no_ignored_mark,
        one_mib_stderr_line_keeps_10000_chars_and_agent_messages_continue,
        unknown_notification_and_stderr_do_not_change_transcript_or_footer,
        header_of_a_provider_in_the_log,
    ];
    // Only v1: see the test.
    tests.push(test_trial!(
        "terminal_auth_env_is_redacted_in_protocol_log_and_wire_tap",
        || {
            terminal_auth_env_is_redacted_in_protocol_log_and_wire_tap();
            Ok(())
        },
    ));
    // The same in both versions: the line of `lott` has one form.
    for (name, test) in [
        ("servers_in_the_log", servers_in_the_log as fn()),
        ("status_view", status_view as fn()),
    ] {
        tests.push(test_trial!(name, move || {
            test();
            Ok(())
        }));
    }
    tests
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

/// The command of a fake agent that runs `script`. With [`Version::V2`],
/// `lott` asks for v2 and the agent speaks v2 through its bridge.
fn fake_agent_command(
    version: Version,
    dir: &tempfile::TempDir,
    name: &str,
    script: &Script,
) -> AgentCommand {
    let path = dir.path().join(name);
    script.write_to(&path);
    let mut command = AgentCommand {
        program: std::env::current_exe().unwrap().into_os_string(),
        args: vec![FAKE_AGENT.into()],
        ..AgentCommand::default()
    };
    command.env.insert(
        SCRIPT_VARIABLE.to_owned(),
        path.to_string_lossy().into_owned(),
    );
    if version == Version::V2 {
        command.env.insert(V2_VARIABLE.to_owned(), "1".to_owned());
        command.protocol = Protocol::V2;
    }
    command
}

fn wait_until(claim: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < TIMEOUT, "timeout: {claim}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn connected_machine_with_session(version: Version) -> Machine {
    let mut machine = Machine::new(version, "fake-agent");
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
fn log_persists_across_a_new_agent_process(version: Version) {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(Mutex::new(State::default()));

    // First agent process completes handshake and sends a notification.
    let first_script = Script::new()
        .handshake(initialize_result(Some("first"), Some("First Agent")))
        .then(Step::Write {
            line: notification("_vendor/first", json!({})),
        });
    let first_cmd = fake_agent_command(version, &dir, "first.json", &first_script);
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
    let second_cmd = fake_agent_command(version, &dir, "second.json", &second_script);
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
fn entry_of_a_request_records_direction_kind_method_id_and_size(version: Version) {
    let mut machine = Machine::new(version, "fake-agent");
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
    let mut probe = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "session/prompt",
        "params": { "sessionId": "s1", "prompt": [{ "type": "text", "text": "" }] }
    });
    if version == Version::V2 {
        // A v2 prompt also has an `idempotencyKey` of 36 characters.
        probe["params"]["idempotencyKey"] = json!("0".repeat(36));
    }
    let probe = probe.to_string();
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
fn entry_of_an_invalid_line_records_direction_kind_and_size(version: Version) {
    let mut machine = connected_machine_with_session(version);

    let entry = receive_entry(&mut machine, "hello");

    assert_eq!(entry.direction, Direction::Receive);
    assert_eq!(entry.kind, EntryKind::InvalidLine);
    assert_eq!(entry.size, 5);
    assert_eq!(entry.ignored, Some(IgnoreReason::InvalidLine));
}

// Scenario: diagnostics > Marks for ignored messages > Reason table
fn all_eight_ignored_causes_produce_their_reason(version: Version) {
    let mut machine = connected_machine_with_session(version);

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
            session_update("s1", json!({ "sessionUpdate": "_vendor_update" })),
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
            // A `plan_update` has the same form in v1 and in v2.
            items_plan(
                "s1",
                "p1",
                vec![
                    plan_entry("good", "high", "pending"),
                    json!({ "bad": true }),
                ],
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
fn applied_message_has_no_ignored_mark(version: Version) {
    let mut machine = connected_machine_with_session(version);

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
fn one_mib_stderr_line_keeps_10000_chars_and_agent_messages_continue(version: Version) {
    let dir = tempfile::tempdir().unwrap();
    let big_line = "e".repeat(1 << 20);
    let script = Script::new()
        .handshake(initialize_result(Some("fake"), Some("Fake Agent")))
        .then(Step::Stderr { line: big_line })
        .then(Step::Write {
            line: notification("_vendor/after_big_stderr", json!({})),
        });
    let cmd = fake_agent_command(version, &dir, "big_stderr.json", &script);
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
fn unknown_notification_and_stderr_do_not_change_transcript_or_footer(version: Version) {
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
    let cmd = fake_agent_command(version, &dir, "unknown_notif.json", &script);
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
    // The one new item is the note of the ignored notification.
    let items: Vec<String> = session
        .timeline
        .items()
        .iter()
        .map(|item| match item {
            Item::Note(note) => note.text.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(items, ["lott ignored 1 message · F12 log"]);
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

// Only v1: the test checks the v1 `env` object form `"TOKEN": "***"`. A v2 `env` is a list of
// objects with `name` and `value` (acp-v2 > Auth of version 2).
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
    let cmd = fake_agent_command(Version::V1, &dir, "secret.json", &script);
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

// Scenario: diagnostics > Secrets of servers and providers > Header of a provider in the log
fn header_of_a_provider_in_the_log(version: Version) {
    let mut machine = Machine::new(version, "fake-agent");
    let _ = machine.start();
    let _ = machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": lott_fake_agent::initialize_result_with(json!({ "providers": {} })),
        })
        .to_string(),
    );
    let _ = machine.take_wire();

    let _ = machine.command(ModelCommand::SetProvider {
        id: "main".into(),
        provider: Provider {
            api_type: "anthropic".into(),
            base_url: "https://llm.example".into(),
            headers: [("Authorization".to_owned(), "Bearer s3cret".to_owned())].into(),
        },
    });

    let wire = machine.take_wire();
    let sent = wire
        .iter()
        .find_map(|item| match item {
            WireItem::Message {
                direction: Direction::Send,
                method: Some(method),
                ..
            } if method == "providers/set" => LogEntry::from_wire_item(item),
            _ => None,
        })
        .expect("the sent providers/set entry");
    let detail = sent.detail_lines(false).join("\n");
    assert!(detail.contains(r#""Authorization": "***""#), "{detail}");
    assert!(!detail.contains("s3cret"), "{detail}");
    // The tap feeds the log file with the same text.
    for item in &wire {
        if let WireItem::Message { text, .. } = item {
            assert!(!text.contains("s3cret"), "{text}");
        }
    }
}

// Scenario: diagnostics > Secrets of servers and providers > Servers in the log
fn servers_in_the_log() {
    let line = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "session/new",
        "params": {
            "cwd": "/work",
            "mcpServers": [
                { "type": "http", "name": "docs", "url": "https://docs.example",
                  "headers": [{ "name": "X-Key", "value": "s3cret" }] },
                { "name": "fs", "command": "fs-server", "args": [],
                  "env": [{ "name": "TOKEN", "value": "s3cret" }] },
            ],
        },
    })
    .to_string();

    let shown: serde_json::Value =
        serde_json::from_str(&lott_acp::redact_sent_line(&line)).expect("a JSON line");

    let servers = &shown["params"]["mcpServers"];
    assert_eq!(
        servers[0]["headers"],
        json!([{ "name": "X-Key", "value": "***" }])
    );
    assert_eq!(
        servers[1]["env"],
        json!([{ "name": "TOKEN", "value": "***" }])
    );
    assert!(!shown.to_string().contains("s3cret"));
    assert_eq!(shown["params"]["cwd"], "/work");
}

// Scenario: diagnostics > Secrets of servers and providers > Status view
fn status_view() {
    let provider = Provider {
        api_type: "anthropic".into(),
        base_url: "https://llm.example".into(),
        headers: [("Authorization".to_owned(), "s3cret".to_owned())].into(),
    };
    let agent = AgentSettings {
        command: Some("fake-agent".into()),
        providers: [("main".to_owned(), provider)].into(),
        ..AgentSettings::default()
    };
    let settings = Settings {
        agents: [("fake".to_owned(), agent)].into(),
        ..Settings::default()
    };
    let mut state = State::new(settings, Vec::new());
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    let mut machine = Machine::new(Version::V1, "fake-agent");
    let _ = machine.start();
    for output in machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": lott_fake_agent::initialize_result_with(json!({ "providers": {} })),
        })
        .to_string(),
    ) {
        if let common::Output::Event(event) = output {
            state.update(Event::Agent(event));
        }
    }

    state.update(Event::Run(action::action("app.status").unwrap()));
    let view = state.status_lines().join("\n");
    state.update(Event::Run(action::action("view.copy_item").unwrap()));
    let copied = state.take_copy().expect("the status is copied").text;

    assert!(view.contains("providers: yes"), "{view}");
    assert!(!view.contains("s3cret"), "{view}");
    assert!(!copied.contains("s3cret"), "{copied}");
}
