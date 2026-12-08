//! The state rules of the `agent-connection` capability: the notes of a
//! failure in the live sessions, and the agent restart.

use std::path::PathBuf;

use lott_core::model::{
    ContentBlock, Item, MessageKind, Note, NoteKind, SessionEvent, SessionUpdate,
};
use lott_core::{
    AgentEvent, AgentFailure, Connection, Event, FailureKind, Key, KeyCode, ProcessEnd, State,
    action,
};

fn session(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })
}

fn agent_message(id: &str, text: &str) -> Event {
    session(SessionEvent::Update {
        session: id.into(),
        time: None,
        update: SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text(text.into()),
        },
    })
}

fn failed(kind: FailureKind) -> Event {
    Event::Agent(AgentEvent::Failed(AgentFailure {
        kind,
        error_output: Vec::new(),
    }))
}

fn exited(status: i32) -> Event {
    failed(FailureKind::Exit(ProcessEnd::Status(status)))
}

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("the action exists"))
}

fn apply(state: &mut State, events: impl IntoIterator<Item = Event>) {
    for event in events {
        state.update(event);
    }
}

fn notes(state: &State, id: &str) -> Vec<Note> {
    let session = state
        .sessions()
        .get(&id.into())
        .expect("the session is known");
    session
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note.clone()),
            _ => None,
        })
        .collect()
}

fn has_agent_message(state: &State, id: &str, text: &str) -> bool {
    let session = state
        .sessions()
        .get(&id.into())
        .expect("the session is known");
    session.timeline.items().iter().any(|item| match item {
        Item::Message(message) => {
            message.kind == MessageKind::Agent
                && message
                    .content
                    .iter()
                    .any(|block| *block == ContentBlock::Text(text.into()))
        }
        _ => false,
    })
}

// Scenario: agent-connection > Agent exit > Exit with a visible session
#[test]
fn an_exit_with_a_visible_session_writes_a_note_in_each_live_session() {
    let mut state = State::default();
    apply(&mut state, [opened("s1"), opened("s2"), exited(1)]);

    for id in ["s1", "s2"] {
        let notes = notes(&state, id);
        assert_eq!(notes.len(), 1, "{id}: {notes:?}");
        assert_eq!(notes[0].kind, NoteKind::Error);
        assert!(notes[0].text.contains("Agent exited"), "{:?}", notes[0]);
        assert!(notes[0].text.contains("status 1"), "{:?}", notes[0]);
    }
}

// Scenario: agent-connection > Failure of a restart > Program is gone at the restart
#[test]
fn a_start_failure_after_a_restart_writes_a_note_and_keeps_the_timeline() {
    let mut state = State::default();
    apply(
        &mut state,
        [opened("s1"), agent_message("s1", "hello"), exited(1)],
    );

    apply(&mut state, [run("agent.restart")]);
    assert!(state.take_restart());
    apply(
        &mut state,
        [
            Event::AgentStarting,
            failed(FailureKind::Start {
                program: "fake-agent".into(),
                error: "No such file or directory (os error 2)".into(),
                not_found: true,
            }),
        ],
    );

    let notes = notes(&state, "s1");
    let last = notes.last().expect("the session has a note");
    assert!(last.text.contains("Agent failed to start"), "{last:?}");
    assert!(last.text.contains("No such file or directory"), "{last:?}");
    assert!(has_agent_message(&state, "s1", "hello"));
    assert_eq!(state.visible().map(|s| s.id.clone()), Some("s1".into()));
}

#[test]
fn a_restart_runs_again_after_a_failed_restart() {
    let mut state = State::default();
    apply(&mut state, [exited(1), run("agent.restart")]);
    assert!(state.take_restart());
    apply(
        &mut state,
        [
            Event::AgentStarting,
            failed(FailureKind::Start {
                program: "fake-agent".into(),
                error: "gone".into(),
                not_found: false,
            }),
        ],
    );

    apply(&mut state, [run("agent.restart")]);

    assert!(state.take_restart());
    assert_eq!(*state.connection(), Connection::Connecting);
}

#[test]
fn a_restart_shows_connecting_and_ignores_the_events_of_the_old_agent() {
    let mut state = State::default();
    apply(
        &mut state,
        [
            Event::Agent(AgentEvent::Connected {
                name: "Old Agent".into(),
            }),
            run("agent.restart"),
        ],
    );
    assert!(state.take_restart());
    assert!(!state.take_restart());
    assert_eq!(*state.connection(), Connection::Connecting);

    // The old agent ends while `lott` stops it.
    apply(&mut state, [exited(0)]);
    assert_eq!(*state.connection(), Connection::Connecting);

    apply(
        &mut state,
        [
            Event::AgentStarting,
            Event::Agent(AgentEvent::Connected {
                name: "New Agent".into(),
            }),
        ],
    );
    assert_eq!(
        *state.connection(),
        Connection::Connected {
            name: "New Agent".into()
        }
    );
}

#[test]
fn the_slash_name_restart_runs_the_restart_and_clears_the_draft() {
    let mut state = State::default();
    apply(&mut state, [exited(1)]);
    let keys = "/restart"
        .chars()
        .map(|c| Event::Key(Key::plain(KeyCode::Char(c))))
        .chain([Event::Key(Key::plain(KeyCode::Enter))]);

    apply(&mut state, keys);

    assert!(state.take_restart());
    assert_eq!(state.draft(), "");
    assert_eq!(state.take_submitted(), None);
}

#[test]
fn two_restarts_ignore_the_events_of_the_agent_between_them() {
    let mut state = State::default();
    apply(&mut state, [exited(1), run("agent.restart")]);
    assert!(state.take_restart());
    // The loop stops the old agent. The user runs the restart again before
    // the state reads the first start event.
    apply(&mut state, [run("agent.restart")]);
    assert!(state.take_restart());

    apply(
        &mut state,
        [
            Event::AgentStarting,
            // The second agent ends while the loop stops it.
            exited(0),
            Event::AgentStarting,
        ],
    );
    assert_eq!(*state.connection(), Connection::Connecting);

    apply(
        &mut state,
        [Event::Agent(AgentEvent::Connected {
            name: "Third Agent".into(),
        })],
    );
    assert_eq!(
        *state.connection(),
        Connection::Connected {
            name: "Third Agent".into()
        }
    );
}
