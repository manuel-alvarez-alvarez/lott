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
    state.update(Event::Agent(AgentEvent::LoginNeeded {
        command: None,
        retry: false,
    }));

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

// --- Live sessions, marks and switch actions ---

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn run_action(state: &mut State, id: &str) {
    state.update(Event::Run(action::action(id).expect("the action exists")));
}

fn open_ready(state: &mut State, id: &str) {
    let local = state
        .take_commands()
        .into_iter()
        .rev()
        .find_map(|cmd| match cmd {
            ModelCommand::NewSession { local, .. } => Some(local),
            _ => None,
        });
    match local {
        Some(local) => state.update(session(SessionEvent::Started {
            local,
            id: id.into(),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
            config_options: Vec::new(),
        })),
        None => state.update(opened(id)),
    }
}

fn ready_sessions(ids: &[&str]) -> State {
    let mut state = connected_state();
    for (index, id) in ids.iter().enumerate() {
        if index > 0 {
            run_action(&mut state, "session.new");
        }
        open_ready(&mut state, id);
    }
    state.take_commands();
    state
}

// Scenario: sessions > Live session limit > New session at the limit
#[test]
fn new_session_at_the_live_limit_sends_nothing_and_explains() {
    let mut state = ready_sessions(&["s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8"]);
    assert_eq!(state.sessions().live().count(), 8);

    press(&mut state, "ctrl+n");

    assert!(state.take_commands().is_empty());
    assert_eq!(state.sessions().live().count(), 8);
    assert_eq!(
        state.footer_message(),
        Some("Close a session first (8 live sessions)")
    );
}

#[test]
fn live_limit_of_one_uses_singular_and_child_sessions_do_not_count() {
    let mut settings = lott_core::Settings::default();
    settings.sessions.max_live = 1;
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work/app"));
    state.update(connected());
    open_ready(&mut state, "s1");

    // Add a child session; live count stays 1, limit still hit at 1.
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: lott_core::model::SessionUpdate::Subagent(Box::new(
            lott_core::model::SubagentUpdate {
                session: "c1".into(),
                ..lott_core::model::SubagentUpdate::default()
            },
        )),
    }));
    assert_eq!(state.sessions().live().count(), 1);

    press(&mut state, "ctrl+n");

    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("Close a session first (1 live session)")
    );
}

// Scenario: sessions > New session action > Second session
#[test]
fn new_session_starts_a_second_session_with_an_empty_draft() {
    let mut state = ready_sessions(&["s1"]);
    typed(&mut state, "later");
    assert_eq!(state.draft(), "later");

    press(&mut state, "ctrl+n");

    assert!(matches!(
        state.take_commands().as_slice(),
        [ModelCommand::NewSession { .. }]
    ));
    assert!(state.visible().unwrap().is_starting());
    assert_eq!(state.draft(), "");
}

// Scenario: sessions > New session action > Draft of the old session stays
#[test]
fn switching_back_to_the_old_session_restores_its_draft() {
    let mut state = ready_sessions(&["s1"]);
    typed(&mut state, "later");

    run_action(&mut state, "session.new");
    open_ready(&mut state, "s2");
    assert_eq!(visible_id(&state), "s2");
    assert_eq!(state.draft(), "");

    run_action(&mut state, "session.previous");

    assert_eq!(visible_id(&state), "s1");
    assert_eq!(state.draft(), "later");
}

#[test]
fn new_session_from_the_session_list_closes_the_list() {
    let mut state = ready_sessions(&["s1"]);
    run_action(&mut state, "session.list");
    assert_eq!(
        state.views().overlay(),
        Some(lott_core::shell::Overlay::SessionList)
    );

    press(&mut state, "ctrl+n");

    assert_eq!(state.views().overlay(), None);
    assert!(state.visible().unwrap().is_starting());
}

// Scenario: sessions > State of each live session > Update for a session that is not visible
#[test]
fn update_for_a_non_visible_session_stays_on_that_session() {
    let mut state = ready_sessions(&["s1", "s2"]);
    assert_eq!(visible_id(&state), "s2");

    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update: lott_core::model::SessionUpdate::MessageChunk {
            kind: lott_core::model::MessageKind::Agent,
            id: None,
            block: lott_core::model::ContentBlock::Text("done".into()),
        },
    }));

    assert!(state.visible().unwrap().timeline.items().is_empty());

    run_action(&mut state, "session.previous");

    assert_eq!(visible_id(&state), "s1");
    let items = state.visible().unwrap().timeline.items();
    assert_eq!(items.len(), 1);
    assert!(
        matches!(
            &items[0],
            lott_core::model::Item::Message(msg)
                if msg.content == [lott_core::model::ContentBlock::Text("done".into())]
        ),
        "{items:?}"
    );
}

// Scenario: sessions > State of each live session > Scroll position and detail stay
#[test]
fn scroll_position_and_detail_stay_across_session_switches() {
    let mut state = ready_sessions(&["s1", "s2"]);
    state.update(Event::Resize {
        columns: 60,
        rows: 12,
    });
    run_action(&mut state, "session.previous");
    assert_eq!(visible_id(&state), "s1");

    // Populate s1 so it can scroll away from the end.
    for index in 0..20 {
        state.update(session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(std::time::SystemTime::now()),
            update: lott_core::model::SessionUpdate::MessageChunk {
                kind: lott_core::model::MessageKind::Agent,
                id: Some(format!("m{index}").into()),
                block: lott_core::model::ContentBlock::Text(format!("line {index}")),
            },
        }));
    }

    run_action(&mut state, "transcript.top");
    run_action(&mut state, "transcript.detail_toggle");
    assert!(!state.visible().unwrap().is_following());
    assert_eq!(
        state.visible().unwrap().detail(),
        lott_core::settings::Detail::Compact
    );

    run_action(&mut state, "session.next");
    assert_eq!(visible_id(&state), "s2");
    assert_eq!(
        state.visible().unwrap().detail(),
        lott_core::settings::Detail::Quiet
    );

    run_action(&mut state, "session.previous");
    assert_eq!(visible_id(&state), "s1");
    assert!(!state.visible().unwrap().is_following());
    assert_eq!(
        state.visible().unwrap().detail(),
        lott_core::settings::Detail::Compact
    );
}

// Scenario: sessions > Next and previous session > Next wraps to the first session
#[test]
fn session_next_wraps_to_the_first_session() {
    let mut state = ready_sessions(&["s1", "s2", "s3"]);
    assert_eq!(visible_id(&state), "s3");

    press(&mut state, "alt+.");

    assert_eq!(visible_id(&state), "s1");
}

// Scenario: sessions > Next and previous session > Previous wraps to the last session
#[test]
fn session_previous_wraps_to_the_last_session() {
    let mut state = ready_sessions(&["s1", "s2", "s3"]);
    press(&mut state, "alt+.");
    assert_eq!(visible_id(&state), "s1");

    press(&mut state, "alt+,");

    assert_eq!(visible_id(&state), "s3");
}

// Scenario: sessions > Next and previous session > One live session
#[test]
fn session_next_with_one_live_session_has_no_effect() {
    let mut state = ready_sessions(&["s1"]);

    press(&mut state, "alt+.");

    assert_eq!(visible_id(&state), "s1");
}

// Scenario: sessions > Next session that waits > Jump to the session that waits
#[test]
fn next_waiting_jumps_to_the_session_with_a_waiting_request() {
    let mut state = ready_sessions(&["s1", "s2", "s3"]);
    // Make s2 visible.
    press(&mut state, "alt+,");
    assert_eq!(visible_id(&state), "s2");

    // Put a waiting permission request on s1.
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update: lott_core::model::SessionUpdate::RequestWaiting(lott_core::model::PendingRequest {
            id: "r1".into(),
            kind: lott_core::model::RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    }));

    press(&mut state, "alt+w");

    assert_eq!(visible_id(&state), "s1");
}

// Scenario: sessions > Next session that waits > No session waits
#[test]
fn next_waiting_when_no_other_session_waits_shows_a_footer_message() {
    let mut state = ready_sessions(&["s1", "s2"]);
    assert_eq!(visible_id(&state), "s2");

    press(&mut state, "alt+w");

    assert_eq!(visible_id(&state), "s2");
    assert_eq!(state.footer_message(), Some("No session waits for you"));
}

// Scenario: sessions > Session actions without a connection > New session after the agent exited
#[test]
fn new_session_after_the_agent_exited_makes_no_session_and_explains() {
    let mut state = ready_sessions(&["s1"]);
    state.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));

    press(&mut state, "ctrl+n");

    assert!(state.take_commands().is_empty());
    assert_eq!(state.sessions().live().count(), 1);
    assert_eq!(state.footer_message(), Some("The agent is not connected"));
}

// Scenario: sessions > Unread flag > Turn ends in a session that is not visible
#[test]
fn turn_end_in_a_non_visible_session_sets_unread_flag() {
    let mut state = ready_sessions(&["s1", "s2"]);
    // s2 is visible; start and end a turn on s1.
    let now = std::time::SystemTime::now();
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Idle,
            stop_reason: Some(lott_core::model::StopReason::EndTurn),
            background: None,
        }),
    }));

    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(lott_core::SessionMark::Unread)
    );
    assert_eq!(lott_core::SessionMark::Unread.symbol(false), "•");
}

// Scenario: sessions > Unread flag > User reads the session
#[test]
fn showing_an_unread_session_clears_its_unread_flag() {
    let mut state = ready_sessions(&["s1", "s2"]);
    let now = std::time::SystemTime::now();
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::Note(lott_core::model::Note {
            kind: lott_core::model::NoteKind::Information,
            text: "background note".into(),
        }),
    }));
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(lott_core::SessionMark::Unread)
    );

    // Show s1, then switch back to s2.
    press(&mut state, "alt+,");
    assert_eq!(visible_id(&state), "s1");
    press(&mut state, "alt+.");
    assert_eq!(visible_id(&state), "s2");

    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(lott_core::SessionMark::Idle)
    );
    assert_eq!(lott_core::SessionMark::Idle.symbol(false), "○");
}

#[test]
fn replay_updates_do_not_set_the_unread_flag() {
    let mut state = ready_sessions(&["s1", "s2"]);
    // time: None represents a replay update.
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: lott_core::model::SessionUpdate::Note(lott_core::model::Note {
            kind: lott_core::model::NoteKind::Information,
            text: "replayed note".into(),
        }),
    }));

    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(lott_core::SessionMark::Idle)
    );
}

// Scenario: sessions > Session marks > Session mark table
#[test]
fn session_mark_table_matches_each_priority_row_and_ascii() {
    use lott_core::SessionMark;

    // 1. Needs the user (waiting request on child or session)
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update: lott_core::model::SessionUpdate::Subagent(Box::new(
            lott_core::model::SubagentUpdate {
                session: "c1".into(),
                ..lott_core::model::SubagentUpdate::default()
            },
        )),
    }));
    state.update(session(SessionEvent::Update {
        session: "c1".into(),
        time: Some(std::time::SystemTime::now()),
        update: lott_core::model::SessionUpdate::RequestWaiting(lott_core::model::PendingRequest {
            id: "r1".into(),
            kind: lott_core::model::RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    }));
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(SessionMark::NeedsUser)
    );
    assert_eq!(SessionMark::NeedsUser.symbol(false), "!");
    assert_eq!(SessionMark::NeedsUser.symbol(true), "!");

    // 2. Working (running / busy / starting / loading)
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(SessionMark::Working)
    );
    assert_eq!(SessionMark::Working.symbol(false), "●");
    assert_eq!(SessionMark::Working.symbol(true), "*");

    // 3. State unknown
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::now()),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Unknown,
            stop_reason: None,
            background: None,
        }),
    }));
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(SessionMark::Unknown)
    );
    assert_eq!(SessionMark::Unknown.symbol(false), "?");
    assert_eq!(SessionMark::Unknown.symbol(true), "?");

    // 4. Failed (last turn ended with error, or disconnected)
    let mut state = ready_sessions(&["s1"]);
    let now = std::time::SystemTime::now();
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Idle,
            stop_reason: Some(lott_core::model::StopReason::Error(None)),
            background: None,
        }),
    }));
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(SessionMark::Failed)
    );
    assert_eq!(SessionMark::Failed.symbol(false), "✗");
    assert_eq!(SessionMark::Failed.symbol(true), "x");

    let mut disconnected = ready_sessions(&["s1"]);
    disconnected.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
    assert_eq!(
        disconnected.sessions().mark(&"s1".into()),
        Some(SessionMark::Failed)
    );

    // 5. Unread
    assert_eq!(SessionMark::Unread.symbol(false), "•");
    assert_eq!(SessionMark::Unread.symbol(true), "+");

    // 6. Idle
    let state = ready_sessions(&["s1"]);
    assert_eq!(state.sessions().mark(&"s1".into()), Some(SessionMark::Idle));
    assert_eq!(SessionMark::Idle.symbol(false), "○");
    assert_eq!(SessionMark::Idle.symbol(true), "o");
}

// Scenario: sessions > Session marks > Request wins over work
#[test]
fn waiting_request_wins_over_running_work() {
    let mut state = ready_sessions(&["s1"]);
    let now = std::time::SystemTime::now();
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::RequestWaiting(lott_core::model::PendingRequest {
            id: "r1".into(),
            kind: lott_core::model::RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    }));

    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(lott_core::SessionMark::NeedsUser)
    );
}

// --- Session list, titles, times, pagination, failures and filter ---

fn list_agent_state(ids: &[&str]) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities {
            list_sessions: true,
            ..lott_core::Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(connected());
    if ids.is_empty() {
        // Fail the automatic first session so 0 sessions are live.
        state.update(setup_failed("none"));
        state.take_commands();
        return state;
    }
    for (index, id) in ids.iter().enumerate() {
        if index > 0 {
            run_action(&mut state, "session.new");
        }
        open_ready(&mut state, id);
    }
    state.take_commands();
    state
}

fn utc(secs: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)
}

fn stored(
    id: &str,
    cwd: &str,
    title: Option<&str>,
    updated_at: Option<std::time::SystemTime>,
) -> lott_core::StoredSession {
    lott_core::StoredSession {
        id: id.into(),
        cwd: PathBuf::from(cwd),
        title: title.map(str::to_owned),
        updated_at,
    }
}

fn session_row_ids(view: &lott_core::SessionListView) -> Vec<String> {
    view.rows
        .iter()
        .filter_map(|row| match row {
            lott_core::SessionListRow::Live { id, .. }
            | lott_core::SessionListRow::Stored { id, .. } => Some(id.0.clone()),
            _ => None,
        })
        .collect()
}

// Scenario: sessions > Session list > Order of the rows
#[test]
fn session_list_orders_live_first_then_stored_newest_first_without_duplicates() {
    let mut state = list_agent_state(&["s1", "s2"]);
    press(&mut state, "f2");
    state.take_commands();

    // 2026-12-05T10:00:00Z = 1796464800, 2026-12-06T09:00:00Z = 1796547600
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![
            stored("s9", "/work/app", Some("Nine"), Some(utc(1_796_464_800))),
            stored("s8", "/work/app", Some("Eight"), Some(utc(1_796_547_600))),
            stored("s1", "/work/app", Some("One"), Some(utc(1_796_550_000))),
        ],
        next_cursor: None,
    }));

    let view = state
        .session_list_at(utc(1_796_558_400))
        .expect("list is open");
    assert_eq!(session_row_ids(&view), ["s1", "s2", "s8", "s9"]);
    assert!(matches!(
        view.rows[0],
        lott_core::SessionListRow::Live { .. }
    ));
    assert!(matches!(
        view.rows[1],
        lott_core::SessionListRow::Live { .. }
    ));
    assert!(matches!(
        view.rows[2],
        lott_core::SessionListRow::Stored { .. }
    ));
    assert!(matches!(
        view.rows[3],
        lott_core::SessionListRow::Stored { .. }
    ));
}

// Scenario: sessions > Session list > Empty list
#[test]
fn empty_session_list_shows_no_sessions() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: Vec::new(),
        next_cursor: None,
    }));

    let view = state.session_list().expect("list is open");
    assert_eq!(view.rows, [lott_core::SessionListRow::Empty]);
    // Enter on No sessions has no effect.
    press(&mut state, "enter");
    assert!(state.take_commands().is_empty());
    assert!(state.session_list().is_some());
}

// Scenario: sessions > Row of the session list > Relative time table
#[test]
fn relative_time_table_rounds_down_each_unit() {
    let base = utc(1_796_558_400);
    let cases = [
        (30, "now"),
        (2 * 60 + 59, "2m"),
        (3 * 3600 + 10 * 60, "3h"),
        (5 * 86_400 + 2 * 3600, "5d"),
        (400 * 86_400, "400d"),
    ];
    for (age_secs, expected) in cases {
        let mut state = list_agent_state(&[]);
        press(&mut state, "f2");
        state.take_commands();
        state.update(Event::Agent(AgentEvent::SessionList {
            sessions: vec![stored(
                "s1",
                "/work/app",
                Some("Work"),
                Some(base - std::time::Duration::from_secs(age_secs)),
            )],
            next_cursor: None,
        }));
        let view = state.session_list_at(base).expect("list is open");
        match &view.rows[0] {
            lott_core::SessionListRow::Stored { time, .. } => {
                assert_eq!(time.as_deref(), Some(expected), "age {age_secs}s");
            }
            other => panic!("unexpected row: {other:?}"),
        }
    }
}

// Scenario: sessions > Row of the session list > Directory in the scope all directories
#[test]
fn directory_in_all_directories_scope_shortens_home_to_tilde() {
    let mut state = list_agent_state(&[]);
    state.set_home(Some(PathBuf::from("/home/ana")));
    press(&mut state, "f2");
    state.take_commands();
    press(&mut state, "tab");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![stored("s9", "/home/ana/src/lib", Some("Lib"), None)],
        next_cursor: None,
    }));

    let view = state.session_list().expect("list is open");
    match &view.rows[0] {
        lott_core::SessionListRow::Stored { directory, .. } => {
            assert_eq!(directory.as_deref(), Some("~/src/lib"));
        }
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Row of the session list > Stored session with no time
#[test]
fn stored_session_with_no_updated_at_shows_title_and_no_time() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![stored("s7", "/work/app", Some("Quiet"), None)],
        next_cursor: None,
    }));

    let view = state.session_list().expect("list is open");
    match &view.rows[0] {
        lott_core::SessionListRow::Stored { title, time, .. } => {
            assert_eq!(title, "Quiet");
            assert_eq!(time, &None);
        }
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Long rows of the session list > Row on a screen of 40 columns
#[test]
fn long_row_on_40_columns_keeps_mark_cut_title_and_time() {
    let now = utc(1_796_558_400);
    let mut state = list_agent_state(&["s1"]);
    let long_title = "a".repeat(60);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Value(long_title),
            updated_at: lott_core::model::Field::Value(now - std::time::Duration::from_secs(120)),
        },
    }));
    press(&mut state, "f2");
    let view = state.session_list_at(now).expect("list is open");
    let formatted = lott_core::session_list::format_row(
        &view.rows[0],
        40,
        lott_core::safety::DisplayOptions::unicode(),
    );

    assert!(
        lott_core::safety::display_width(&formatted) <= 40,
        "{formatted:?}"
    );
    assert!(formatted.starts_with("○ a"), "{formatted:?}");
    assert!(formatted.contains("…"), "{formatted:?}");
    assert!(formatted.ends_with("2m"), "{formatted:?}");
}

#[test]
fn long_row_with_directory_cuts_directory_from_start_before_cutting_title() {
    let row = lott_core::SessionListRow::Live {
        place: lott_core::model::Place::Ready("s1".into()),
        id: "s1".into(),
        mark: lott_core::SessionMark::Idle,
        title: "Port race".into(),
        directory: Some("/very/long/workspace/path/to/nested/project".into()),
        time: Some("2m".into()),
        detail: None,
    };
    let formatted =
        lott_core::session_list::format_row(&row, 40, lott_core::safety::DisplayOptions::unicode());

    assert!(
        lott_core::safety::display_width(&formatted) <= 40,
        "{formatted:?}"
    );
    assert!(formatted.starts_with("○ Port race"), "{formatted:?}");
    assert!(formatted.contains("…"), "{formatted:?}");
    assert!(formatted.contains("project"), "{formatted:?}");
    assert!(formatted.ends_with("2m"), "{formatted:?}");
}

// Scenario: sessions > Stored sessions from the agent > List of this directory
#[test]
fn opening_session_list_requests_this_directory_with_no_cursor() {
    let mut state = list_agent_state(&["s1"]);

    press(&mut state, "f2");

    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: Some(PathBuf::from("/work/app")),
            cursor: None,
            archived: false,
        }]
    );
}

// Scenario: sessions > Stored sessions from the agent > Change to all directories
#[test]
fn tab_in_session_list_switches_to_all_directories_and_drops_previous_stored_rows() {
    let mut state = list_agent_state(&["s1"]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![stored("s9", "/work/app", Some("Local"), None)],
        next_cursor: None,
    }));
    assert_eq!(
        session_row_ids(&state.session_list().unwrap()),
        ["s1", "s9"]
    );

    press(&mut state, "tab");

    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: None,
            cursor: None,
            archived: false,
        }]
    );
    let view = state.session_list().unwrap();
    assert_eq!(session_row_ids(&view), ["s1"]);
    assert_eq!(view.header, "Sessions · all directories");
}

// Scenario: sessions > Stored sessions from the agent > Change back
#[test]
fn second_tab_in_session_list_switches_back_to_this_directory() {
    let mut state = list_agent_state(&["s1"]);
    press(&mut state, "f2");
    state.take_commands();
    press(&mut state, "tab");
    state.take_commands();

    press(&mut state, "tab");

    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: Some(PathBuf::from("/work/app")),
            cursor: None,
            archived: false,
        }]
    );
    assert_eq!(
        state.session_list().unwrap().header,
        "Sessions · this directory"
    );
}

// Scenario: sessions > Header of the session list > Header with an agent list
#[test]
fn header_with_agent_list_shows_sessions_and_scope() {
    let mut state = list_agent_state(&["s1"]);

    press(&mut state, "f2");

    assert_eq!(
        state.session_list().unwrap().header,
        "Sessions · this directory"
    );
}

// Scenario: sessions > Header of the session list > Enter on the loading row
#[test]
fn enter_on_the_loading_row_sends_nothing_and_keeps_list_open() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    let view = state.session_list().unwrap();
    assert_eq!(view.rows, [lott_core::SessionListRow::Loading]);
    assert_eq!(view.selected, 0);

    press(&mut state, "enter");

    assert!(state.take_commands().is_empty());
    assert!(state.session_list().is_some());
}

// Scenario: sessions > Header of the session list > Header with the local index
#[test]
fn header_without_agent_list_shows_sessions_known_to_lott() {
    let mut state = ready_sessions(&["s1"]);

    press(&mut state, "f2");
    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.session_list().unwrap().header,
        "Sessions known to lott · this directory"
    );

    press(&mut state, "tab");
    assert_eq!(
        state.session_list().unwrap().header,
        "Sessions known to lott · all directories"
    );
}

fn page_of(count: usize, prefix: &str) -> Vec<lott_core::StoredSession> {
    let base = utc(1_796_558_400);
    (1..=count)
        .map(|i| {
            stored(
                &format!("{prefix}{i}"),
                "/work/app",
                Some(&format!("Session {prefix}{i}")),
                Some(base - std::time::Duration::from_secs(i as u64 * 60)),
            )
        })
        .collect()
}

// Scenario: sessions > Pages of the session list > Next page
#[test]
fn moving_within_five_rows_of_end_requests_the_next_page_and_shows_loading() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: page_of(20, "p"),
        next_cursor: Some("c2".into()),
    }));
    assert!(state.take_commands().is_empty());

    // Move to the 14th row (index 13, 6 rows from the end): no request yet.
    for _ in 0..13 {
        press(&mut state, "down");
    }
    assert!(state.take_commands().is_empty());

    // Move to the 15th row (index 14, 5 rows from the end): requests c2.
    press(&mut state, "down");
    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: Some(PathBuf::from("/work/app")),
            cursor: Some("c2".into()),
            archived: false,
        }]
    );
    let view = state.session_list().unwrap();
    assert_eq!(view.rows.last(), Some(&lott_core::SessionListRow::Loading));

    // Moving further while loading does not send a second request.
    press(&mut state, "down");
    assert!(state.take_commands().is_empty());
}

// Scenario: sessions > Pages of the session list > End of the list
#[test]
fn response_without_next_cursor_ends_the_list_with_no_loading_row() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: page_of(10, "p"),
        next_cursor: None,
    }));

    press(&mut state, "end");

    assert!(state.take_commands().is_empty());
    let view = state.session_list().unwrap();
    assert!(
        !view
            .rows
            .iter()
            .any(|row| matches!(row, lott_core::SessionListRow::Loading))
    );
}

// Scenario: sessions > Pages of the session list > Short first page
#[test]
fn short_first_page_requests_next_page_immediately() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();

    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: page_of(3, "p"),
        next_cursor: Some("c2".into()),
    }));

    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: Some(PathBuf::from("/work/app")),
            cursor: Some("c2".into()),
            archived: false,
        }]
    );
    assert_eq!(
        state.session_list().unwrap().rows.last(),
        Some(&lott_core::SessionListRow::Loading)
    );
}

// Scenario: sessions > Failure of the session list > Error on the second page
#[test]
fn error_on_second_page_keeps_earlier_rows_and_shows_error_row() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: page_of(20, "p"),
        next_cursor: Some("c2".into()),
    }));
    for _ in 0..14 {
        press(&mut state, "down");
    }
    state.take_commands();

    state.update(Event::Agent(AgentEvent::SessionListFailed(
        "Error -32603: boom".into(),
    )));

    let view = state.session_list().unwrap();
    assert_eq!(session_row_ids(&view).len(), 20);
    assert_eq!(
        view.rows.last(),
        Some(&lott_core::SessionListRow::Error(
            "Error -32603: boom".into()
        ))
    );
}

// Scenario: sessions > Failure of the session list > Try again
#[test]
fn enter_on_error_row_retries_the_failed_request_with_same_cursor() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: page_of(20, "p"),
        next_cursor: Some("c2".into()),
    }));
    for _ in 0..14 {
        press(&mut state, "down");
    }
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionListFailed(
        "Error -32603: boom".into(),
    )));

    // Move to the last row (the error row) and press Enter.
    press(&mut state, "end");
    press(&mut state, "enter");

    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: Some(PathBuf::from("/work/app")),
            cursor: Some("c2".into()),
            archived: false,
        }]
    );
}

// Scenario: sessions > Failure of the session list > Agent exited
#[test]
fn session_list_after_agent_exit_sends_nothing_and_shows_disconnected_row() {
    let mut state = list_agent_state(&["s1"]);
    state.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));

    press(&mut state, "f2");

    assert!(state.take_commands().is_empty());
    let view = state.session_list().unwrap();
    assert_eq!(
        view.rows.last(),
        Some(&lott_core::SessionListRow::Disconnected)
    );
}

// Scenario: sessions > Filter of the session list > Filter by title
#[test]
fn filter_by_title_is_case_insensitive() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![
            stored("s1", "/work/app", Some("Port race"), None),
            stored("s2", "/work/app", Some("Fix docs"), None),
        ],
        next_cursor: None,
    }));

    typed(&mut state, "port");

    let view = state.session_list().unwrap();
    assert_eq!(session_row_ids(&view), ["s1"]);
}

// Scenario: sessions > Filter of the session list > Filter by directory
#[test]
fn filter_by_directory_in_all_directories_scope_is_case_insensitive() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    press(&mut state, "tab");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![
            stored("s1", "/work/lib", Some("One"), None),
            stored("s2", "/work/app", Some("Two"), None),
        ],
        next_cursor: None,
    }));

    typed(&mut state, "LIB");

    let view = state.session_list().unwrap();
    assert_eq!(session_row_ids(&view), ["s1"]);
}

// Scenario: sessions > Filter of the session list > Filter loads more rows
#[test]
fn filter_leaving_few_rows_requests_the_next_page() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    let mut rows = page_of(20, "item");
    rows[0].title = Some("Match one".into());
    rows[1].title = Some("Match two".into());
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: rows,
        next_cursor: Some("c2".into()),
    }));
    assert!(state.take_commands().is_empty());

    typed(&mut state, "match");

    assert_eq!(
        state.take_commands(),
        [ModelCommand::ListSessions {
            cwd: Some(PathBuf::from("/work/app")),
            cursor: Some("c2".into()),
            archived: false,
        }]
    );
}

// Scenario: sessions > Session title > Title from the agent
#[test]
fn session_title_comes_from_session_info_update() {
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(utc(1_796_558_400)),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Value("Port race".into()),
            updated_at: lott_core::model::Field::Keep,
        },
    }));
    press(&mut state, "f2");
    let view = state.session_list().unwrap();
    match &view.rows[0] {
        lott_core::SessionListRow::Live { title, .. } => assert_eq!(title, "Port race"),
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Session title > Agent clears the title
#[test]
fn clearing_session_title_falls_back_to_first_line_of_first_user_message() {
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(utc(1_796_558_400)),
        update: lott_core::model::SessionUpdate::MessageChunk {
            kind: lott_core::model::MessageKind::User,
            id: None,
            block: lott_core::model::ContentBlock::Text("fix the port race\nmore detail".into()),
        },
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(utc(1_796_558_400)),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Value("Custom".into()),
            updated_at: lott_core::model::Field::Keep,
        },
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(utc(1_796_558_400)),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Clear,
            updated_at: lott_core::model::Field::Keep,
        },
    }));

    press(&mut state, "f2");
    let view = state.session_list().unwrap();
    match &view.rows[0] {
        lott_core::SessionListRow::Live { title, .. } => assert_eq!(title, "fix the port race"),
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Session title > Session with no title and no message
#[test]
fn live_session_with_no_title_and_no_message_shows_new_session() {
    let mut state = ready_sessions(&["s1"]);
    press(&mut state, "f2");
    let view = state.session_list().unwrap();
    match &view.rows[0] {
        lott_core::SessionListRow::Live { title, .. } => assert_eq!(title, "New session"),
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Session title > Stored session with no title
#[test]
fn stored_session_with_no_title_shows_session_and_first_eight_chars_of_id() {
    let mut state = list_agent_state(&[]);
    press(&mut state, "f2");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![stored("0123456789abcdef", "/work/app", None, None)],
        next_cursor: None,
    }));

    let view = state.session_list().unwrap();
    match &view.rows[0] {
        lott_core::SessionListRow::Stored { title, .. } => {
            assert_eq!(title, "Session 01234567");
        }
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Time of the last activity > Time from the agent
// Scenario: sessions > Time of the last activity > Session info update without a time
#[test]
fn session_info_update_sets_time_and_without_updated_at_keeps_time() {
    let clock = utc(1_796_558_400); // 2026-12-06T12:00:00Z
    let three_hours_ago = utc(1_796_547_600); // 2026-12-06T09:00:00Z
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(clock),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Keep,
            updated_at: lott_core::model::Field::Value(three_hours_ago),
        },
    }));
    press(&mut state, "f2");
    match &state.session_list_at(clock).unwrap().rows[0] {
        lott_core::SessionListRow::Live { time, .. } => assert_eq!(time.as_deref(), Some("3h")),
        other => panic!("unexpected row: {other:?}"),
    }

    // A session_info_update with title and no updatedAt keeps 3h.
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(clock),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Value("Port race".into()),
            updated_at: lott_core::model::Field::Keep,
        },
    }));
    match &state.session_list_at(clock).unwrap().rows[0] {
        lott_core::SessionListRow::Live { title, time, .. } => {
            assert_eq!(title, "Port race");
            assert_eq!(time.as_deref(), Some("3h"));
        }
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Time of the last activity > Time from the clock
#[test]
fn non_info_update_sets_time_from_clock() {
    let t0 = utc(1_796_558_400);
    let mut state = ready_sessions(&["s1"]);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(t0),
        update: lott_core::model::SessionUpdate::MessageChunk {
            kind: lott_core::model::MessageKind::Agent,
            id: None,
            block: lott_core::model::ContentBlock::Text("hi".into()),
        },
    }));

    press(&mut state, "f2");
    let view = state
        .session_list_at(t0 + std::time::Duration::from_secs(30))
        .unwrap();
    match &view.rows[0] {
        lott_core::SessionListRow::Live { time, .. } => assert_eq!(time.as_deref(), Some("now")),
        other => panic!("unexpected row: {other:?}"),
    }
}

// Scenario: sessions > Open a stored session > Live row
#[test]
fn enter_on_a_live_row_shows_that_session_and_sends_nothing() {
    let mut state = ready_sessions(&["s1", "s2"]);
    // Make s1 visible, then open list and select s2.
    press(&mut state, "alt+,");
    assert_eq!(visible_id(&state), "s1");

    press(&mut state, "f2");
    press(&mut state, "down");
    press(&mut state, "enter");

    assert_eq!(visible_id(&state), "s2");
    assert!(state.session_list().is_none());
    assert!(state.take_commands().is_empty());
}
