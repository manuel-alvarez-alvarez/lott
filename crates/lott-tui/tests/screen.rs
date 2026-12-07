//! Snapshots of the start view on a backend in memory.

use insta::assert_snapshot;
use lott_core::{AgentEvent, AgentFailure, Event, FailureKind, ProcessEnd, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen_of(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn screen_after(event: AgentEvent) -> Terminal<TestBackend> {
    let mut state = State::default();
    state.update(Event::Agent(event));
    screen_of(&state, 40, 10)
}

#[test]
fn the_first_screen_shows_the_name_and_the_version() {
    let terminal = screen_of(&State::default(), 40, 10);

    assert_snapshot!(terminal.backend(), @r#"
    "lott 0.1.0                              "
    "Connecting                              "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "┌──────────────────────────────────────┐"
    "│Connecting                            │"
    "└──────────────────────────────────────┘"
    "? help · / commands · @ files           "
    "#);
}

// Scenario: app-shell > Start view > Agent that does not answer the session request
#[test]
fn a_connected_agent_shows_its_name_and_the_session_start() {
    let terminal = screen_after(AgentEvent::Connected {
        name: "Fake Agent".into(),
    });

    assert_snapshot!(terminal.backend(), @r#"
    "lott 0.1.0                              "
    "Connected: Fake Agent                   "
    "Starting session                        "
    "                                        "
    "                                        "
    "                                        "
    "┌──────────────────────────────────────┐"
    "│Ask Fake Agent                        │"
    "└──────────────────────────────────────┘"
    "? help · / commands · @ files           "
    "#);
}

#[test]
fn a_failure_shows_its_cause_and_the_error_output() {
    let terminal = screen_after(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(3)),
        error_output: vec!["line-1".into(), "line-2".into()],
    }));

    assert_snapshot!(terminal.backend(), @r#"
    "lott 0.1.0                              "
    "Agent exited: status 3                  "
    "                                        "
    "Agent error output:                     "
    "line-1                                  "
    "line-2                                  "
    "┌──────────────────────────────────────┐"
    "│The agent exited · /restart           │"
    "└──────────────────────────────────────┘"
    "? help · / commands · @ files           "
    "#);
}

// Scenario: app-shell > Start view > Configuration fault before a session
#[test]
fn the_start_view_shows_each_note_below_the_connection() {
    let state = State::new(
        lott_core::Settings::default(),
        vec![lott_core::Note::warning("unknown setting ui.sparkle")],
    );

    let terminal = screen_of(&state, 40, 10);

    assert_snapshot!(terminal.backend(), @r#"
    "lott 0.1.0                              "
    "Connecting                              "
    "                                        "
    "Warning: unknown setting ui.sparkle     "
    "                                        "
    "                                        "
    "┌──────────────────────────────────────┐"
    "│Connecting                            │"
    "└──────────────────────────────────────┘"
    "? help · / commands · @ files           "
    "#);
}
