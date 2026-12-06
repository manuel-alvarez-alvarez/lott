//! The state rules of the `sessions` capability: the first session, the
//! setup states and the setup failures.

use std::path::PathBuf;

use lott_core::model::{LocalId, SessionEvent};
use lott_core::{AgentEvent, Event, Key, KeyCode, ModelCommand, State, action};

fn session(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })
}

fn setup_failed(text: &str) -> Event {
    session(SessionEvent::SetupFailed {
        local: None,
        text: text.to_owned(),
        login: false,
    })
}

fn connected() -> Event {
    Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    })
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn new_session() -> Event {
    Event::Run(action::action("session.new").expect("the action exists"))
}

/// A state that ran in `/work/app`, with the handshake done.
fn connected_state() -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.update(connected());
    state
}

fn visible_id(state: &State) -> String {
    state.visible().expect("a session is visible").id.0.clone()
}

// Scenario: sessions > First session > Session in the directory of the run
#[test]
fn the_handshake_sends_session_new_with_the_directory_of_the_run() {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    assert!(
        state.take_commands().is_empty(),
        "nothing before the handshake"
    );

    state.update(connected());

    assert_eq!(
        state.take_commands(),
        [ModelCommand::NewSession {
            local: LocalId(1),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
        }]
    );
}

#[test]
fn a_connected_agent_with_a_live_session_gets_no_first_session() {
    let mut state = State::default();
    state.update(opened("s1"));

    state.update(connected());

    assert!(state.take_commands().is_empty());
}

// Scenario: sessions > First session > Session is ready
#[test]
fn the_response_makes_the_session_ready_with_its_id() {
    let mut state = connected_state();
    assert!(state.visible().unwrap().is_starting());

    state.update(opened("s1"));

    assert_eq!(visible_id(&state), "s1");
    assert!(!state.visible().unwrap().is_starting());
    assert_eq!(state.sessions().live().count(), 1);
}

// Scenario: sessions > Session setup states > Agent has not answered
#[test]
fn a_starting_session_is_live_and_visible_before_the_answer() {
    let state = connected_state();

    let starting = state.visible().expect("the starting session is visible");
    assert!(starting.is_starting());
    assert_eq!(state.sessions().live().count(), 1);
}

// Scenario: sessions > Session setup states > Draft typed while the session starts
#[test]
fn a_draft_typed_while_the_session_starts_goes_to_the_ready_session() {
    let mut state = connected_state();
    typed(&mut state, "hello");

    state.update(opened("s1"));

    assert_eq!(visible_id(&state), "s1");
    assert_eq!(state.draft(), "hello");
}

// Scenario: sessions > Draft before the first session > Text typed during the handshake
#[test]
fn text_typed_before_the_handshake_ends_is_the_draft_of_the_first_session() {
    let mut state = State::default();
    typed(&mut state, "fix the test");
    state.update(connected());
    state.update(opened("s1"));

    assert_eq!(visible_id(&state), "s1");
    assert_eq!(state.visible().unwrap().draft.text(), "fix the test");
}

// Scenario: sessions > Session start failure > First session fails
#[test]
fn a_failed_first_session_leaves_no_live_session_and_keeps_the_error() {
    let mut state = connected_state();

    state.update(setup_failed("Error -32603: boom"));

    assert_eq!(state.sessions().live().count(), 0);
    assert!(state.visible().is_none());
    assert_eq!(state.setup_failure(), Some("Error -32603: boom"));
}

// Scenario: sessions > Session start failure > Second session fails
#[test]
fn a_failed_second_session_shows_the_first_again_with_a_footer_message() {
    let mut state = connected_state();
    state.update(opened("s1"));
    state.update(new_session());
    assert!(state.visible().unwrap().is_starting());

    state.update(setup_failed("Error -32603: boom"));

    assert_eq!(visible_id(&state), "s1");
    assert_eq!(
        state.footer_message(),
        Some("Session failed: Error -32603: boom")
    );
    assert_eq!(state.setup_failure(), None);
}

// The login view of the capability `authentication` is not part of this test.
#[test]
fn a_login_error_shows_no_session_failed_text() {
    let mut state = connected_state();

    state.update(session(SessionEvent::SetupFailed {
        local: None,
        text: "Error -32000: authentication required".into(),
        login: true,
    }));
    state.update(Event::Agent(AgentEvent::LoginNeeded));

    assert_eq!(state.setup_failure(), None);
    assert!(state.login_needed());
    assert_eq!(state.sessions().live().count(), 0);
}

// Scenario: sessions > Draft and queue after a setup failure > Draft stays after the first failure
#[test]
fn the_draft_stays_after_the_first_failure() {
    let mut state = connected_state();
    typed(&mut state, "hello");

    state.update(setup_failed("Error -32603: boom"));

    assert_eq!(state.draft(), "hello");
}

#[test]
fn the_draft_of_a_failed_second_session_is_lost() {
    let mut state = connected_state();
    state.update(opened("s1"));
    state.update(new_session());
    typed(&mut state, "second");

    state.update(setup_failed("Error -32603: boom"));

    assert_eq!(state.draft(), "");
}

// Scenario: sessions > Draft and queue after a setup failure > New try after a failure
#[test]
fn a_new_try_after_a_failure_takes_the_draft() {
    let mut state = connected_state();
    typed(&mut state, "hello");
    state.update(setup_failed("Error -32603: boom"));
    state.take_commands();

    state.update(Event::Key(Key::parse("ctrl+n").unwrap()));
    assert_eq!(
        state.take_commands(),
        [ModelCommand::NewSession {
            local: LocalId(2),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
        }]
    );
    state.update(opened("s2"));

    assert_eq!(visible_id(&state), "s2");
    assert_eq!(state.draft(), "hello");
    assert_eq!(state.setup_failure(), None);
}

#[test]
fn a_new_session_needs_a_connection() {
    let mut state = State::default();

    state.update(new_session());

    assert!(state.take_commands().is_empty());
    assert!(state.visible().is_none());
}

#[test]
fn each_response_goes_to_the_session_of_its_request() {
    let mut state = connected_state();
    typed(&mut state, "first");
    state.update(new_session());
    typed(&mut state, "second");
    let started = |local: LocalId, id: &str| {
        session(SessionEvent::Started {
            local,
            id: id.into(),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
            config_options: Vec::new(),
        })
    };

    // The answer to the second request comes first.
    state.update(started(LocalId(2), "s2"));
    state.update(started(LocalId(1), "s1"));

    let draft = |id: &str| {
        state
            .sessions()
            .get(&id.into())
            .unwrap()
            .draft
            .text()
            .to_owned()
    };
    assert_eq!(draft("s1"), "first");
    assert_eq!(draft("s2"), "second");
}

#[test]
fn an_error_ends_the_session_of_its_request() {
    let mut state = connected_state();
    typed(&mut state, "first");
    state.update(new_session());

    state.update(session(SessionEvent::SetupFailed {
        local: Some(LocalId(1)),
        text: "Error -32603: boom".into(),
        login: false,
    }));
    state.update(session(SessionEvent::Started {
        local: LocalId(2),
        id: "s2".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));

    assert_eq!(state.sessions().live().count(), 1);
    assert_eq!(visible_id(&state), "s2");
}

#[test]
fn an_agent_id_that_looks_like_a_local_id_does_not_replace_a_session() {
    let mut state = connected_state();
    state.update(opened("starting-2"));
    typed(&mut state, "kept");
    state.update(new_session());

    state.update(session(SessionEvent::Started {
        local: LocalId(2),
        id: "s2".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));

    let kept = state.sessions().get(&"starting-2".into()).unwrap();
    assert_eq!(kept.draft.text(), "kept");
    assert_eq!(state.sessions().live().count(), 2);
}

#[test]
fn a_failed_session_shows_the_session_that_became_ready_before_it() {
    let mut state = connected_state();
    state.update(opened("a"));
    state.update(new_session()); // B
    state.update(new_session()); // C
    state.update(session(SessionEvent::Started {
        local: LocalId(2),
        id: "b".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));

    state.update(session(SessionEvent::SetupFailed {
        local: Some(LocalId(3)),
        text: "Error -32603: boom".into(),
        login: false,
    }));

    assert_eq!(visible_id(&state), "b");
}
