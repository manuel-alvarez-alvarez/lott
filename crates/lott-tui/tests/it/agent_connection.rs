//! The view rules of the `agent-connection` capability, on a backend in memory.

use std::path::PathBuf;

use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::{AgentEvent, Event, Key, KeyCode, State, action};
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

/// The state with the visible session `s1`, which is busy.
fn busy_visible_session() -> State {
    let mut state = State::default();
    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));
    state
}

// Scenario: agent-connection > Agent restart > Restart while a session works
#[test]
fn a_restart_while_a_session_works_asks_first() {
    for key in [KeyCode::Char('y'), KeyCode::Enter] {
        let mut state = busy_visible_session();

        state.update(Event::Run(action::action("agent.restart").unwrap()));

        let screen = screen_text(&state);
        assert!(
            screen.contains("Restart the agent? Sessions that still work: 1"),
            "{screen}"
        );
        assert!(!state.take_restart(), "the agent runs until the answer");

        state.update(Event::Key(Key::plain(key)));

        assert!(state.take_restart(), "{key:?} confirms the restart");
        assert!(!screen_text(&state).contains("Restart the agent?"));
    }
}

#[test]
fn a_refused_restart_keeps_the_agent() {
    let mut state = busy_visible_session();
    state.update(Event::Run(action::action("agent.restart").unwrap()));

    state.update(Event::Key(Key::plain(KeyCode::Char('n'))));

    assert!(!state.take_restart());
    assert!(!screen_text(&state).contains("Restart the agent?"));
}
