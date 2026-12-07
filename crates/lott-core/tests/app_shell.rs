//! The state rules of the `app-shell` capability: the layered `Ctrl+C`, the
//! overlays, the quit and the redraw.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::model::{Activity, ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{AgentEvent, Event, Exit, Key, KeyCode, State, action};

fn ctrl_c() -> Event {
    Event::Key(Key::ctrl('c'))
}

fn typed(text: &str) -> Vec<Event> {
    text.chars()
        .map(|c| Event::Key(Key::plain(KeyCode::Char(c))))
        .collect()
}

/// Apply `events` one after the other at the time `at`.
fn apply(state: &mut State, at: Instant, events: impl IntoIterator<Item = Event>) {
    for event in events {
        state.update_at(event, at);
    }
}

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

fn running(id: &str) -> Event {
    session(SessionEvent::Update {
        session: id.into(),
        time: None,
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    })
}

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("the action exists"))
}

/// The state with the live session `s1`, which is idle, and the live
/// session `s2`, which is busy. `s1` is the visible session.
fn one_busy_session_that_is_not_visible() -> State {
    let mut state = State::default();
    apply(
        &mut state,
        Instant::now(),
        [opened("s1"), opened("s2"), running("s2")],
    );
    assert_eq!(state.visible().map(|s| s.id.clone()), Some("s1".into()));
    state
}

// Scenario: app-shell > Quit key > Cancel table
#[test]
fn ctrl_c_does_the_first_step_of_the_cancel_table_that_applies() {
    let now = Instant::now();
    let mut state = State::default();
    apply(&mut state, now, typed("fix"));
    apply(&mut state, now, [Event::Key(Key::plain(KeyCode::F(3)))]);

    // An overlay is open: it closes, and the draft stays.
    apply(&mut state, now, [ctrl_c()]);
    assert_eq!(state.views().overlay(), None);
    assert_eq!(state.draft(), "fix");
    assert!(!state.quit_hint());

    // The draft is not empty: it clears.
    apply(&mut state, now, [ctrl_c()]);
    assert_eq!(state.draft(), "");
    assert!(!state.quit_hint());

    // Each other case: the hint.
    apply(&mut state, now, [ctrl_c()]);
    assert!(state.quit_hint());
    assert_eq!(state.exit(), None);
}

#[test]
fn two_ctrl_c_within_2_seconds_quit_with_status_0() {
    let start = Instant::now();
    let mut state = State::default();

    apply(&mut state, start, [ctrl_c()]);
    apply(&mut state, start + Duration::from_millis(1900), [ctrl_c()]);

    assert_eq!(state.exit(), Some(Exit::Quit));
    assert_eq!(Exit::Quit.status(), 0);
}

// Scenario: app-shell > Quit key > One Ctrl+C
#[test]
fn one_ctrl_c_shows_the_hint_and_keeps_the_application_running() {
    let start = Instant::now();
    let mut state = State::default();

    apply(&mut state, start, [ctrl_c()]);
    assert!(state.quit_hint());
    assert_eq!(state.deadline(), Some(start + Duration::from_secs(2)));

    apply(&mut state, start + Duration::from_secs(3), [Event::Tick]);
    assert_eq!(state.exit(), None);
    assert!(!state.quit_hint());
}

// Scenario: app-shell > Quit key > Ctrl+C clears the draft
#[test]
fn ctrl_c_clears_the_draft() {
    let now = Instant::now();
    let mut state = State::default();
    apply(&mut state, now, typed("fix the test"));
    assert_eq!(state.draft(), "fix the test");

    apply(&mut state, now, [ctrl_c()]);

    assert_eq!(state.draft(), "");
    assert_eq!(state.exit(), None);
}

// Scenario: app-shell > Quit key > Slow second Ctrl+C
#[test]
fn a_second_ctrl_c_after_3_seconds_shows_the_hint_again() {
    let start = Instant::now();
    let later = start + Duration::from_secs(3);
    let mut state = State::default();

    apply(&mut state, start, [ctrl_c()]);
    apply(&mut state, later, [Event::Tick, ctrl_c()]);

    assert_eq!(state.exit(), None);
    assert!(state.quit_hint());
}

// Scenario: app-shell > Quit key > User presses q
#[test]
fn q_goes_to_the_draft_and_does_not_quit() {
    let mut state = State::default();

    apply(&mut state, Instant::now(), typed("q"));

    assert_eq!(state.exit(), None);
    assert_eq!(state.draft(), "q");
}

#[test]
fn a_key_between_two_ctrl_c_makes_the_second_use_the_table() {
    let now = Instant::now();
    let mut state = State::default();

    apply(&mut state, now, [ctrl_c()]);
    apply(&mut state, now, typed("a"));
    apply(&mut state, now, [ctrl_c()]);

    assert_eq!(state.exit(), None);
    assert_eq!(state.draft(), "");
}

// Scenario: app-shell > Overlays > Second overlay
#[test]
fn a_second_overlay_closes_the_first() {
    let mut state = State::default();

    apply(&mut state, Instant::now(), [run("session.list")]);
    assert_eq!(state.views().overlay(), Some(Overlay::SessionList));
    apply(
        &mut state,
        Instant::now(),
        [Event::Key(Key::plain(KeyCode::F(3)))],
    );

    assert_eq!(state.views().overlay(), Some(Overlay::TranscriptViewer));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::TranscriptViewer));
}

#[test]
fn app_quit_with_no_work_quits_with_status_0() {
    let mut state = State::default();
    apply(&mut state, Instant::now(), [opened("s1")]);

    apply(&mut state, Instant::now(), [run(action::QUIT)]);

    assert_eq!(state.exit(), Some(Exit::Quit));
}

// Scenario: app-shell > Quit > Quit while a session works
// Scenario: keymap > Default keys of confirmations > Confirm with a letter
#[test]
fn app_quit_asks_first_while_a_session_works() {
    for answer in ["y", "enter"] {
        let mut state = one_busy_session_that_is_not_visible();

        apply(&mut state, Instant::now(), [run(action::QUIT)]);
        assert_eq!(state.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));
        assert_eq!(state.exit(), None);

        let key = Key::parse(answer).expect("a valid key name");
        apply(&mut state, Instant::now(), [Event::Key(key)]);
        assert_eq!(state.exit(), Some(Exit::Quit), "answer {answer}");
    }
}

// Scenario: app-shell > Quit > Stay
#[test]
fn esc_closes_the_quit_confirmation() {
    let mut state = one_busy_session_that_is_not_visible();
    apply(&mut state, Instant::now(), [run(action::QUIT)]);

    apply(
        &mut state,
        Instant::now(),
        [Event::Key(Key::plain(KeyCode::Esc))],
    );

    assert_eq!(state.views().dialog(), None);
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.exit(), None);
    let busy = state.sessions().get(&"s2".into()).expect("s2 is live");
    assert_eq!(busy.activity(), Activity::Running);
}

#[test]
fn two_ctrl_c_while_a_session_works_ask_first() {
    let mut state = one_busy_session_that_is_not_visible();
    let now = Instant::now();

    apply(&mut state, now, [ctrl_c(), ctrl_c()]);

    assert_eq!(state.views().dialog(), Some(Dialog::Quit { working: 1 }));
    assert_eq!(state.exit(), None);
}

#[test]
fn ctrl_l_asks_for_a_redraw_and_keeps_the_draft() {
    let now = Instant::now();
    let mut state = State::default();
    apply(&mut state, now, typed("fix"));

    apply(&mut state, now, [Event::Key(Key::ctrl('l'))]);

    assert_eq!(state.redraws(), 1);
    assert_eq!(state.draft(), "fix");
}
