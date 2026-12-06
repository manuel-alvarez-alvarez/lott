//! The view rules of the `sessions` capability, on a backend in memory.

use std::path::PathBuf;

use lott_core::model::SessionEvent;
use lott_core::{AgentEvent, Event, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen_text(state: &State) -> String {
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn session(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn connected_state() -> State {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state
}

// Scenario: sessions > Session setup states > Agent has not answered
#[test]
fn the_start_view_shows_the_agent_and_the_starting_session() {
    let state = connected_state();

    let screen = screen_text(&state);

    assert!(screen.contains("Connected"), "{screen}");
    assert!(screen.contains("Fake Agent"), "{screen}");
    assert!(screen.contains("Starting session"), "{screen}");
}

// Scenario: sessions > First session > Session is ready
#[test]
fn a_ready_session_hides_the_starting_text() {
    let mut state = connected_state();

    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));

    assert_eq!(state.visible().unwrap().id.0, "s1");
    let screen = screen_text(&state);
    assert!(!screen.contains("Starting session"), "{screen}");
}

// Scenario: sessions > Session start failure > First session fails
#[test]
fn a_failed_first_session_shows_the_failure_on_the_start_view() {
    let mut state = connected_state();

    state.update(session(SessionEvent::SetupFailed {
        local: None,
        text: "Error -32603: boom".into(),
        login: false,
    }));

    let screen = screen_text(&state);
    assert!(screen.contains("Session failed"), "{screen}");
    assert!(screen.contains("Error -32603: boom"), "{screen}");
    assert!(!screen.contains("Starting session"), "{screen}");
    assert_eq!(state.sessions().live().count(), 0);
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

    let screen = screen_text(&state);
    assert!(!screen.contains("Session failed"), "{screen}");
}

// Scenario: sessions > Session start failure > Second session fails
#[test]
fn a_failed_second_session_shows_its_error_in_the_footer() {
    let mut state = connected_state();
    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));
    state.update(Event::Run(
        lott_core::action::action("session.new").unwrap(),
    ));

    state.update(session(SessionEvent::SetupFailed {
        local: None,
        text: "Error -32603: boom".into(),
        login: false,
    }));

    assert_eq!(state.visible().unwrap().id.0, "s1");
    let screen = screen_text(&state);
    assert!(
        screen.contains("Session failed: Error -32603: boom"),
        "{screen}"
    );
}
