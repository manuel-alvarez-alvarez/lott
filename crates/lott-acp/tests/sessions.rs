//! Wire tests of the `sessions` capability on the ACP v1 machine:
//! `session/list` parameters (`cwd`, `cursor`), responses, errors and
//! `session_info_update` timestamps.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use lott_acp::v1::{Machine, Output};
use lott_core::model::{Field, SessionEvent, SessionUpdate};
use lott_core::{AgentEvent, ModelCommand};
use serde_json::{Value, json};

fn connected_machine(list: bool) -> Machine {
    let mut machine = Machine::new("fake");
    let _ = machine.start();
    let capabilities = if list {
        json!({ "sessionCapabilities": { "list": {} } })
    } else {
        json!({})
    };
    let response = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": 1,
            "agentCapabilities": capabilities,
            "authMethods": [],
            "agentInfo": { "name": "fake", "version": "0.0.0" }
        }
    });
    let _ = machine.receive(&response.to_string());
    machine
}

fn sent_json(outputs: Vec<Output>) -> Vec<Value> {
    outputs
        .into_iter()
        .filter_map(|out| match out {
            Output::Line(line) => Some(serde_json::from_str(&line).expect("valid json")),
            _ => None,
        })
        .collect()
}

fn events(outputs: Vec<Output>) -> Vec<AgentEvent> {
    outputs
        .into_iter()
        .filter_map(|out| match out {
            Output::Event(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn list_sessions_sends_cwd_and_cursor_when_given() {
    let mut machine = connected_machine(true);

    let first = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: Some(PathBuf::from("/work/app")),
        cursor: None,
    }));
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["method"], "session/list");
    assert_eq!(first[0]["params"], json!({ "cwd": "/work/app" }));

    let second = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: Some("c2".into()),
    }));
    assert_eq!(second.len(), 1);
    assert_eq!(second[0]["method"], "session/list");
    assert_eq!(second[0]["params"], json!({ "cursor": "c2" }));
}

#[test]
fn list_sessions_error_emits_session_list_failed() {
    let mut machine = connected_machine(true);
    let sent = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: Some(PathBuf::from("/work/app")),
        cursor: Some("c2".into()),
    }));
    let id = sent[0]["id"].clone();

    let response = json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32603, "message": "boom" }
    });
    let evts = events(machine.receive(&response.to_string()));

    assert_eq!(
        evts,
        [AgentEvent::SessionListFailed("Error -32603: boom".into())]
    );
}

#[test]
fn stale_list_sessions_response_is_ignored_after_a_newer_request() {
    let mut machine = connected_machine(true);
    let first = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: Some(PathBuf::from("/work/app")),
        cursor: None,
    }));
    let second = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
    }));

    // Reply to the first (stale) request after the second was sent.
    let stale = json!({
        "jsonrpc": "2.0",
        "id": first[0]["id"],
        "result": { "sessions": [{ "sessionId": "old", "cwd": "/work/app" }] }
    });
    assert!(events(machine.receive(&stale.to_string())).is_empty());

    // Reply to the second (current) request arrives and is delivered.
    let current = json!({
        "jsonrpc": "2.0",
        "id": second[0]["id"],
        "result": { "sessions": [{ "sessionId": "new", "cwd": "/work/other" }] }
    });
    let evts = events(machine.receive(&current.to_string()));
    assert_eq!(evts.len(), 1);
    match &evts[0] {
        AgentEvent::SessionList { sessions, .. } => {
            assert_eq!(sessions.len(), 1);
            assert_eq!(sessions[0].id.0, "new");
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

// Scenario: sessions > Time of the last activity > Time that is not valid
#[test]
fn invalid_updated_at_in_session_info_update_keeps_the_field() {
    let mut machine = connected_machine(false);
    let sent = sent_json(machine.command(ModelCommand::NewSession {
        local: lott_core::model::LocalId(1),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));
    let _ = machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": sent[0]["id"],
            "result": { "sessionId": "s1" }
        })
        .to_string(),
    );

    let update = json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "session_info_update",
                "updatedAt": "yesterday"
            }
        }
    });
    let evts = events(machine.receive(&update.to_string()));
    assert_eq!(evts.len(), 1);
    match &evts[0] {
        AgentEvent::Session(SessionEvent::Update {
            update: SessionUpdate::Info { updated_at, .. },
            ..
        }) => {
            assert_eq!(*updated_at, Field::Keep);
        }
        other => panic!("unexpected event: {other:?}"),
    }

    // Valid RFC 3339 timestamp parses cleanly.
    let valid = json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "session_info_update",
                "updatedAt": "2026-12-06T09:00:00Z"
            }
        }
    });
    let evts = events(machine.receive(&valid.to_string()));
    match &evts[0] {
        AgentEvent::Session(SessionEvent::Update {
            update: SessionUpdate::Info { updated_at, .. },
            ..
        }) => {
            // 2026-12-06T09:00:00Z = 1796547600 seconds since UNIX_EPOCH.
            assert_eq!(
                *updated_at,
                Field::Value(UNIX_EPOCH + Duration::from_secs(1_796_547_600))
            );
        }
        other => panic!("unexpected event: {other:?}"),
    }
}
