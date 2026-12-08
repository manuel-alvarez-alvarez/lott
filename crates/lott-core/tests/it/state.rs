use lott_core::{
    AgentEvent, AgentFailure, Connection, Event, Exit, FailureKind, Key, KeyCode, Modifiers,
    ProcessEnd, Signal, State,
};

fn after(events: impl IntoIterator<Item = Event>) -> Option<Exit> {
    let mut state = State::default();
    for event in events {
        state.update(event);
    }
    state.exit()
}

#[test]
fn no_other_key_ends_the_run() {
    let keys = [
        Key::plain(KeyCode::Char('q')),
        Key::plain(KeyCode::Char('c')),
        Key::ctrl('d'),
        Key::new(Modifiers::ALT, KeyCode::Enter),
    ];

    assert_eq!(after(keys.map(Event::Key)), None);
}

#[test]
fn each_signal_ends_the_run_with_128_plus_its_number() {
    for (signal, status) in [
        (Signal::Interrupt, 130),
        (Signal::Terminate, 143),
        (Signal::Hangup, 129),
    ] {
        let exit = after([Event::Signal(signal)]).expect("a signal ends the run");

        assert_eq!(exit.status(), status);
    }
}

#[test]
fn the_first_cause_of_the_end_stays() {
    let exit = after([Event::Signal(Signal::Terminate), Event::Key(Key::ctrl('c'))]);

    assert_eq!(exit, Some(Exit::Signal(Signal::Terminate)));
}

fn failure(kind: FailureKind) -> AgentFailure {
    AgentFailure {
        kind,
        error_output: Vec::new(),
    }
}

fn connection_after(events: impl IntoIterator<Item = AgentEvent>) -> Connection {
    let mut state = State::default();
    for event in events {
        state.update(Event::Agent(event));
    }
    state.connection().clone()
}

#[test]
fn the_connection_starts_as_connecting() {
    assert_eq!(State::default().connection(), &Connection::Connecting);
}

#[test]
fn an_exit_replaces_connected() {
    let exit = failure(FailureKind::Exit(ProcessEnd::Status(0)));

    let connection = connection_after([
        AgentEvent::Connected {
            name: "fake".into(),
        },
        AgentEvent::Failed(exit.clone()),
    ]);

    assert_eq!(connection, Connection::Failed(exit));
}

#[test]
fn a_handshake_failure_stays_after_an_exit() {
    let handshake = failure(FailureKind::Handshake {
        cause: "invalid message".into(),
    });

    let connection = connection_after([
        AgentEvent::Failed(handshake.clone()),
        AgentEvent::Failed(failure(FailureKind::Exit(ProcessEnd::Signal(9)))),
    ]);

    assert_eq!(connection, Connection::Failed(handshake));
}

// The state keeps no control character of agent text, also when the view lets one through.
#[test]
fn the_state_holds_no_control_character_of_the_agent_name() {
    let connection = connection_after([AgentEvent::Connected {
        name: "Evil\x1b]0;pwned\x07Agent".into(),
    }]);

    let Connection::Connected { name } = connection else {
        panic!("the agent is connected");
    };
    assert!(!name.contains('\x1b') && !name.contains('\x07'), "{name:?}");
    assert!(name.starts_with("Evil") && name.ends_with("Agent"));
}

// The same rule applies to the error output of the agent.
#[test]
fn the_state_holds_no_control_character_of_the_error_output() {
    let connection = connection_after([AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: vec!["bad\x1b]0;pwned\x07line".into()],
    })]);

    let Connection::Failed(failure) = connection else {
        panic!("the connection failed");
    };
    assert!(!failure.error_output[0].contains(char::is_control));
}

#[test]
fn the_state_holds_the_settings_and_the_notes_of_the_start() {
    let mut settings = lott_core::Settings::default();
    settings.ui.ascii = true;

    let state = State::new(
        settings.clone(),
        vec![lott_core::Note::warning("unknown setting ui.\u{1b}x")],
    );

    assert_eq!(state.settings(), &settings);
    assert_eq!(
        state.notes(),
        [lott_core::Note::warning("unknown setting ui.\u{fffd}x")]
    );
}

#[test]
fn paste_inserts_multiline_text_at_caret_without_running_actions() {
    let mut state = State::default();
    state.update(Event::Paste("a\r\nb\rc\x1b[A".into()));

    assert_eq!(state.draft(), "a\nb\nc[A");
    assert_eq!(state.composer().cursor(), "a\nb\nc[A".len());
    assert_eq!(state.exit(), None);
}

#[test]
fn focus_event_tracks_focus_and_does_not_change_the_draft() {
    let mut state = State::default();
    assert!(state.focused());

    state.update(Event::Focus(false));
    assert!(!state.focused());
    assert_eq!(state.draft(), "");

    state.update(Event::Focus(true));
    assert!(state.focused());
    assert_eq!(state.draft(), "");
}

#[test]
fn caret_moves_with_char_left_and_right_and_inserts_at_caret() {
    let mut state = State::default();
    for c in "abc".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    assert_eq!(state.composer().cursor(), 3);

    state.update(Event::Key(Key::plain(KeyCode::Left)));
    assert_eq!(state.composer().cursor(), 2);

    state.update(Event::Key(Key::new(Modifiers::SHIFT, KeyCode::Enter)));
    assert_eq!(state.draft(), "ab\nc");
    assert_eq!(state.composer().cursor(), 3);

    state.update(Event::Key(Key::plain(KeyCode::Right)));
    assert_eq!(state.composer().cursor(), 4);
}

#[test]
fn ctrl_z_requests_suspend_once_and_preserves_draft() {
    let mut state = State::default();
    for c in "fix the test".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }

    state.update(Event::Key(Key::ctrl('z')));

    assert!(state.take_suspend());
    assert!(!state.take_suspend());
    assert_eq!(state.draft(), "fix the test");
    assert_eq!(state.exit(), None);
}

#[test]
fn esc_closes_the_open_overlay() {
    let mut state = State::default();
    state.update(Event::Key(Key::plain(KeyCode::F(3))));
    assert!(state.views().overlay().is_some());

    state.update(Event::Key(Key::plain(KeyCode::Esc)));
    assert!(state.views().overlay().is_none());
}
