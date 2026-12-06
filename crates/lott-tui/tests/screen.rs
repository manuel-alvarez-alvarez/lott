//! Snapshots of the screen on a backend in memory.

use insta::assert_snapshot;
use lott_core::{AgentEvent, AgentFailure, Event, FailureKind, ProcessEnd, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn draw(terminal: &mut Terminal<TestBackend>) {
    terminal
        .draw(|frame| lott_tui::view(&State::default(), frame))
        .expect("the screen draws");
}

#[test]
fn the_first_screen_shows_the_name_and_the_quit_hint() {
    let mut terminal = Terminal::new(TestBackend::new(30, 5)).unwrap();

    draw(&mut terminal);

    assert_snapshot!(terminal.backend(), @r#"
    "lott                          "
    "Connecting                    "
    "                              "
    "                              "
    "Ctrl+C: quit                  "
    "#);
}

#[test]
fn a_smaller_terminal_gets_a_screen_of_its_size() {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    draw(&mut terminal);

    terminal.backend_mut().resize(60, 20);
    draw(&mut terminal);

    assert_snapshot!(terminal.backend(), @r#"
    "lott                                                        "
    "Connecting                                                  "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "Ctrl+C: quit                                                "
    "#);
}

fn screen_after(event: AgentEvent) -> Terminal<TestBackend> {
    let mut state = State::default();
    state.update(Event::Agent(event));
    let mut terminal = Terminal::new(TestBackend::new(40, 8)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(&state, frame))
        .expect("the screen draws");
    terminal
}

#[test]
fn a_connected_agent_shows_its_name() {
    let terminal = screen_after(AgentEvent::Connected {
        name: "Fake Agent".into(),
    });

    assert_snapshot!(terminal.backend(), @r#"
    "lott                                    "
    "Connected: Fake Agent                   "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "Ctrl+C: quit                            "
    "#);
}

#[test]
fn a_failure_shows_its_cause_and_the_error_output() {
    let terminal = screen_after(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(3)),
        error_output: vec!["line-1".into(), "line-2".into()],
    }));

    assert_snapshot!(terminal.backend(), @r#"
    "lott                                    "
    "Agent exited: status 3                  "
    "                                        "
    "Agent error output:                     "
    "line-1                                  "
    "line-2                                  "
    "                                        "
    "Ctrl+C: quit                            "
    "#);
}

#[test]
fn the_first_screen_shows_each_note_below_the_connection() {
    let state = State::new(
        lott_core::Settings::default(),
        vec![lott_core::Note::warning("unknown setting ui.sparkle")],
    );
    let mut terminal = Terminal::new(TestBackend::new(40, 5)).unwrap();

    terminal
        .draw(|frame| lott_tui::view(&state, frame))
        .expect("the screen draws");

    assert_snapshot!(terminal.backend(), @r#"
    "lott                                    "
    "Connecting                              "
    "                                        "
    "Warning: unknown setting ui.sparkle     "
    "Ctrl+C: quit                            "
    "#);
}
