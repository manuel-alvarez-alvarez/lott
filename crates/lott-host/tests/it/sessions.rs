//! The file `sessions.json` of the `sessions` capability: the format of the
//! local session index.

use std::path::PathBuf;

use lott_core::model::{
    ContentBlock, LocalId, MessageKind, ReportedState, SessionEvent, SessionUpdate, StateReport,
    StopReason,
};
use lott_core::{AgentEvent, Event, Key, KeyCode, SelectedAgent, SessionIndex, State};
use lott_host::{Dirs, LottFile, read_session_index, write_session_index};
use serde_json::{Value, json};
use tempfile::TempDir;

fn dirs(root: &TempDir) -> Dirs {
    Dirs {
        state: root.path().join("state"),
        cache: root.path().join("cache"),
    }
}

fn session(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

// Scenario: sessions > Format of the local index > Entry of a session
#[test]
fn the_entry_of_a_session_has_the_keys_of_the_format() {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.set_selected_agent(SelectedAgent::Program {
        identity: "fake".into(),
    });
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update: SessionUpdate::Info {
            title: lott_core::model::Field::Value("Port race".into()),
            updated_at: lott_core::model::Field::Keep,
        },
    }));
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(&root);

    write_session_index(&dirs, state.session_index().entries()).unwrap();

    let text = std::fs::read_to_string(dirs.path(LottFile::Sessions)).unwrap();
    let file: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["version"], 1);
    let entries = file["sessions"].as_array().expect("a list");
    assert_eq!(entries.len(), 1);
    let entry = entries[0].as_object().unwrap();
    let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["agent", "cwd", "sessionId", "title", "updatedAt"]);
    assert_eq!(entry["agent"], "fake");
    assert_eq!(entry["sessionId"], "s1");
    assert_eq!(entry["cwd"], "/work/app");
    assert_eq!(entry["title"], "Port race");
    let time = entry["updatedAt"].as_str().unwrap();
    assert_eq!(time.len(), "2026-12-06T09:00:00Z".len(), "{time}");
    assert!(time.ends_with('Z') && time.as_bytes()[10] == b'T', "{time}");
    // The file reads back as the same entry, to the second.
    let read = read_session_index(&dirs);
    let back = &read.entries()[0];
    let original = &state.session_index().entries()[0];
    assert_eq!(
        (&back.agent, &back.id, &back.cwd, &back.title),
        (
            &original.agent,
            &original.id,
            &original.cwd,
            &original.title
        )
    );
    let drift = original.updated_at.duration_since(back.updated_at).unwrap();
    assert!(drift.as_secs() == 0, "{drift:?}");
}

// Scenario: sessions > Format of the local index > File of a later version
#[test]
fn a_file_of_a_later_version_is_an_empty_index() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(&root);
    let file = json!({
        "version": 2,
        "sessions": [{
            "agent": "fake",
            "sessionId": "s1",
            "cwd": "/work/app",
            "title": null,
            "updatedAt": "2026-12-06T09:00:00Z"
        }]
    });
    dirs.write(LottFile::Sessions, file.to_string().as_bytes())
        .unwrap();

    let index = read_session_index(&dirs);

    assert_eq!(index, SessionIndex::default());
    // `lott` starts with the empty index.
    let mut state = State::default();
    state.load_session_index(index);
    assert!(state.session_index().entries().is_empty());
}

#[test]
fn an_entry_with_a_null_title_reads_as_no_title() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(&root);
    let file = json!({
        "version": 1,
        "sessions": [
            { "agent": "fake", "sessionId": "s1", "cwd": "/work/app", "title": null,
              "updatedAt": "2026-12-06T09:00:00Z" },
            { "agent": "fake", "sessionId": "bad" }
        ]
    });
    dirs.write(LottFile::Sessions, file.to_string().as_bytes())
        .unwrap();

    let index = read_session_index(&dirs);

    assert_eq!(index.entries().len(), 1);
    assert_eq!(index.entries()[0].title, None);
    assert_eq!(index.entries()[0].id.0, "s1");
}

fn started_state() -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.set_selected_agent(SelectedAgent::Program {
        identity: "fake".into(),
    });
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    state
}

fn update(update: SessionUpdate) -> Event {
    session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update,
    })
}

fn state_report(state: ReportedState, stop_reason: Option<StopReason>) -> Event {
    update(SessionUpdate::State(StateReport {
        state,
        stop_reason,
        background: None,
    }))
}

// Scenario: sessions > Local session index > Entry after a turn
#[test]
fn entry_after_a_turn() {
    let mut state = started_state();
    for c in "fix the parser".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    state.update(Event::Key(Key::plain(KeyCode::Enter)));
    state.update(state_report(ReportedState::Running, None));
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: None,
        block: ContentBlock::Text("Done.".into()),
    }));
    state.update(state_report(ReportedState::Idle, Some(StopReason::EndTurn)));
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(&root);

    write_session_index(&dirs, state.session_index().entries()).unwrap();

    let text = std::fs::read_to_string(dirs.path(LottFile::Sessions)).unwrap();
    let file: Value = serde_json::from_str(&text).unwrap();
    let entry = &file["sessions"][0];
    assert_eq!(entry["sessionId"], "s1");
    assert_eq!(entry["firstPrompt"], "fix the parser");
    assert_eq!(entry["messages"], 2);
}

// Scenario: sessions > Format of the local index > Entry with no optional keys
#[test]
fn entry_with_no_optional_keys() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(&root);
    let file = json!({
        "version": 1,
        "sessions": [{
            "agent": "fake",
            "sessionId": "s1",
            "cwd": "/work/app",
            "title": "Port race",
            "updatedAt": "2026-12-06T09:00:00Z"
        }]
    });
    dirs.write(LottFile::Sessions, file.to_string().as_bytes())
        .unwrap();

    let index = read_session_index(&dirs);

    assert_eq!(index.entries().len(), 1);
    assert_eq!(index.entries()[0].first_prompt, None);
    assert_eq!(index.entries()[0].messages, None);
    // The session list shows one row for the session.
    let mut state = State::default();
    state.set_selected_agent(SelectedAgent::Program {
        identity: "fake".into(),
    });
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.load_session_index(index);
    state.update(Event::Run(
        lott_core::action::action("session.list").unwrap(),
    ));
    let view = state.session_list().expect("the list is open");
    let sessions: Vec<_> = view.rows.iter().filter(|row| row.is_session()).collect();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].detail(), None);
}
