//! The view rules of the `prompt-turn` capability, on a backend in memory:
//! the status row and the spinner.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::{AgentEvent, Event, Key, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn running_state(settings: Settings, base: Instant) -> State {
    let mut state = State::new(settings, Vec::new());
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        })),
        base,
    );
    state
}

/// The text of the status row at `now`: the first row above the composer
/// border. The screen has 12 rows, and the status row is the row 7.
fn status_row(state: &State, now: Instant) -> String {
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    let rows: Vec<String> = buffer
        .content
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect();
    rows.into_iter()
        .find(|row| row.contains("Working"))
        .expect("the status row shows")
        .trim_end()
        .to_owned()
}

// Scenario: prompt-turn > Spinner > Spinner moves
#[test]
fn the_spinner_frame_changes_each_100_ms() {
    let base = Instant::now();
    let state = running_state(Settings::default(), base);

    assert!(status_row(&state, base).starts_with("⠋ Working"));
    assert!(status_row(&state, base + Duration::from_millis(100)).starts_with("⠙ Working"));
    assert!(status_row(&state, base + Duration::from_millis(1000)).starts_with("⠋ Working"));
}

// Scenario: prompt-turn > Spinner > ASCII spinner
#[test]
fn the_ascii_spinner_uses_one_of_the_four_frames() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let base = Instant::now();
    let state = running_state(settings, base);

    for step in 0..8 {
        let row = status_row(&state, base + Duration::from_millis(100 * step));
        let first = row.chars().next().expect("a character");
        assert!(['|', '/', '-', '\\'].contains(&first), "{row:?}");
    }
    assert!(status_row(&state, base).starts_with("| Working"));
}

// Scenario: prompt-turn > Status row > Status table
#[test]
fn the_screen_shows_the_status_row_with_the_elapsed_time() {
    let base = Instant::now();
    let state = running_state(Settings::default(), base);

    let row = status_row(&state, base + Duration::from_secs(12));

    assert_eq!(row, "⠋ Working 12s · Esc to interrupt");
}

#[test]
fn a_running_session_asks_for_a_redraw_each_frame() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);

    assert_eq!(state.deadline(), Some(base + Duration::from_millis(100)));
    state.update_at(Event::Key(Key::parse("esc").unwrap()), base);
    // The interrupting row has no spinner, so no frame changes.
    assert_eq!(state.deadline(), None);
}
