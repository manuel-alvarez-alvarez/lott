//! View and cursor tests of the `composer` capability on a backend in memory.

use lott_core::{
    AgentEvent, AgentFailure, Event, FailureKind, Key, KeyCode, ProcessEnd, Settings, State,
};
use ratatui::Terminal;
use ratatui::backend::{Backend, TestBackend};
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;

fn typed(text: &str) -> Vec<Event> {
    text.chars()
        .map(|c| Event::Key(Key::plain(KeyCode::Char(c))))
        .collect()
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn apply(state: &mut State, events: impl IntoIterator<Item = Event>) {
    for event in events {
        state.update(event);
    }
}

fn screen_of(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

/// The inner text rows of the composer as drawn on `terminal`.
fn composer_rows(state: &State, terminal: &Terminal<TestBackend>) -> Vec<String> {
    let area = terminal.backend().buffer().area;
    let composer = lott_tui::regions(state, area).composer;
    let inner = Rect::new(
        composer.x + 1,
        composer.y + 1,
        composer.width.saturating_sub(2),
        composer.height.saturating_sub(2),
    );
    let buffer = terminal.backend().buffer();
    (inner.y..inner.bottom())
        .map(|y| {
            let mut row = String::new();
            for x in inner.x..inner.right() {
                row.push_str(buffer[(x, y)].symbol());
            }
            row
        })
        .collect()
}

fn composer_inner(state: &State, columns: u16, rows: u16) -> Rect {
    let composer = lott_tui::regions(state, Rect::new(0, 0, columns, rows)).composer;
    Rect::new(
        composer.x + 1,
        composer.y + 1,
        composer.width.saturating_sub(2),
        composer.height.saturating_sub(2),
    )
}

fn type_numbered_lines(state: &mut State, count: usize) {
    for i in 1..=count {
        if i > 1 {
            state.update(key("ctrl+j"));
        }
        apply(state, typed(&format!("line-{i}")));
    }
}

// Scenario: composer > Composer rows > Empty draft
#[test]
fn empty_draft_shows_one_text_row() {
    let state = State::default();

    let inner = composer_inner(&state, 80, 30);

    assert_eq!(inner.height, 1);
}

// Scenario: composer > Composer rows > Draft of four lines
#[test]
fn draft_of_four_short_lines_shows_four_text_rows() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 30,
    });
    type_numbered_lines(&mut state, 4);

    let inner = composer_inner(&state, 80, 30);

    assert_eq!(inner.height, 4);
}

// Scenario: composer > Composer rows > Limit of a short screen
#[test]
fn composer_height_stops_at_one_third_of_a_short_screen() {
    let mut settings = Settings::default();
    settings.composer.max_rows = 10;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    type_numbered_lines(&mut state, 20);

    let inner = composer_inner(&state, 80, 24);

    assert_eq!(inner.height, 8);
}

// Scenario: composer > Draft longer than the composer > Cursor at the end of a long draft
#[test]
fn long_draft_scrolls_to_keep_the_cursor_at_the_end_in_view() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 40,
        rows: 30,
    });
    type_numbered_lines(&mut state, 15);

    let terminal = screen_of(&state, 40, 30);
    let shown: Vec<String> = composer_rows(&state, &terminal)
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect();

    let expected: Vec<String> = (6..=15).map(|n| format!("line-{n}")).collect();
    assert_eq!(shown, expected);
    assert!(!shown.iter().any(|row| row == "line-5"));
}

// Scenario: composer > Draft longer than the composer > Cursor moves above the view
#[test]
fn moving_cursor_above_the_view_scrolls_the_composer_up() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 40,
        rows: 30,
    });
    type_numbered_lines(&mut state, 15);

    for _ in 0..10 {
        state.update(key("up"));
    }

    let terminal = screen_of(&state, 40, 30);
    let shown: Vec<String> = composer_rows(&state, &terminal)
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect();

    let expected: Vec<String> = (5..=14).map(|n| format!("line-{n}")).collect();
    assert_eq!(shown, expected);
}

// Scenario: composer > Line wrap > Wrap at a word boundary
#[test]
fn long_line_wraps_after_the_last_whitespace_that_fits() {
    let mut state = State::default();
    // 22 screen columns = 20 text columns inside the border.
    state.update(Event::Resize {
        columns: 22,
        rows: 24,
    });
    apply(&mut state, typed("alpha beta gamma delta"));

    let terminal = screen_of(&state, 22, 24);
    let shown: Vec<String> = composer_rows(&state, &terminal)
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect();

    assert_eq!(shown, ["alpha beta gamma", "delta"]);
    assert_eq!(state.draft(), "alpha beta gamma delta");
}

// Scenario: composer > Line wrap > Long word
#[test]
fn word_wider_than_the_text_width_breaks_at_the_text_width() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 22,
        rows: 24,
    });
    let text = "x".repeat(25);
    apply(&mut state, typed(&text));

    let terminal = screen_of(&state, 22, 24);
    let shown: Vec<String> = composer_rows(&state, &terminal)
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect();

    assert_eq!(shown, ["x".repeat(20), "x".repeat(5)]);
    assert_eq!(state.draft(), text);
}

// Scenario: composer > Tab character > Pasted tab
#[test]
fn pasted_tab_shows_as_four_spaces_and_stays_a_tab_in_the_prompt() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 40,
        rows: 24,
    });
    state.update(Event::Paste("a\tb".into()));

    let terminal = screen_of(&state, 40, 24);
    let shown = composer_rows(&state, &terminal);
    assert_eq!(shown[0].trim_end(), "a    b");

    state.update(key("enter"));
    assert_eq!(state.take_submitted().as_deref(), Some("a\tb"));
}

// Scenario: composer > Terminal cursor at the caret > Cursor after typed text
#[test]
fn terminal_cursor_sits_directly_after_typed_text() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 40,
        rows: 24,
    });
    apply(&mut state, typed("abc"));

    let mut terminal = screen_of(&state, 40, 24);
    let inner = composer_inner(&state, 40, 24);
    let cursor = terminal.backend_mut().get_cursor_position().unwrap();

    assert_eq!(cursor, Position::new(inner.x + 3, inner.y));
    let buffer = terminal.backend().buffer();
    for x in inner.x..inner.right() {
        assert!(!buffer[(x, inner.y)].modifier.contains(Modifier::REVERSED));
    }
}

// Scenario: composer > Terminal cursor at the caret > Cursor in the middle
#[test]
fn terminal_cursor_moves_onto_the_cell_of_c_after_left() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 40,
        rows: 24,
    });
    apply(&mut state, typed("abc"));
    state.update(key("left"));

    let mut terminal = screen_of(&state, 40, 24);
    let inner = composer_inner(&state, 40, 24);
    let cursor = terminal.backend_mut().get_cursor_position().unwrap();

    assert_eq!(cursor, Position::new(inner.x + 2, inner.y));
    assert_eq!(
        terminal.backend().buffer()[(cursor.x, cursor.y)].symbol(),
        "c"
    );
}

// Scenario: composer > Placeholder > Agent name in the placeholder
#[test]
fn connected_empty_composer_shows_agent_name_as_dim_placeholder() {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));

    let terminal = screen_of(&state, 40, 24);
    let inner = composer_inner(&state, 40, 24);
    let shown = composer_rows(&state, &terminal);

    assert_eq!(shown[0].trim_end(), "Ask Fake Agent");
    assert_eq!(state.draft(), "");
    let buffer = terminal.backend().buffer();
    for x in inner.x..inner.x + "Ask Fake Agent".len() as u16 {
        assert!(
            buffer[(x, inner.y)].modifier.contains(Modifier::DIM),
            "expected dim placeholder cell at column {x}"
        );
    }
}

// Scenario: composer > Placeholder > Placeholder goes with the first character
#[test]
fn typing_the_first_character_replaces_the_placeholder() {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    let before = screen_of(&state, 40, 24);
    assert_eq!(
        composer_rows(&state, &before)[0].trim_end(),
        "Ask Fake Agent"
    );

    apply(&mut state, typed("h"));

    let terminal = screen_of(&state, 40, 24);
    let inner = composer_inner(&state, 40, 24);
    let shown = composer_rows(&state, &terminal);

    assert_eq!(shown[0].trim_end(), "h");
    assert!(!shown[0].contains("Ask Fake Agent"));
    assert!(
        !terminal.backend().buffer()[(inner.x, inner.y)]
            .modifier
            .contains(Modifier::DIM)
    );
}

// Scenario: composer > Reason that the session takes no prompt > Reason table
#[test]
fn connection_states_show_their_reason_as_dim_placeholder() {
    let cases = [
        (vec![], "Connecting"),
        (
            vec![
                Event::Agent(AgentEvent::Connected {
                    name: "Fake Agent".into(),
                }),
                Event::Agent(AgentEvent::Failed(AgentFailure {
                    kind: FailureKind::Exit(ProcessEnd::Status(1)),
                    error_output: Vec::new(),
                })),
            ],
            "The agent exited · /restart",
        ),
        (
            vec![Event::Agent(AgentEvent::Failed(AgentFailure {
                kind: FailureKind::Start {
                    program: "fake-agent".into(),
                    error: "not found".into(),
                },
                error_output: Vec::new(),
            }))],
            "The agent did not start · /restart",
        ),
        (
            vec![Event::Agent(AgentEvent::Failed(AgentFailure {
                kind: FailureKind::Handshake {
                    cause: "invalid response".into(),
                },
                error_output: Vec::new(),
            }))],
            "The agent did not start · /restart",
        ),
    ];

    for (events, expected) in cases {
        let mut state = State::default();
        apply(&mut state, events);
        let terminal = screen_of(&state, 50, 24);
        let inner = composer_inner(&state, 50, 24);
        let shown = composer_rows(&state, &terminal);

        assert_eq!(shown[0].trim_end(), expected);
        assert!(
            terminal.backend().buffer()[(inner.x, inner.y)]
                .modifier
                .contains(Modifier::DIM),
            "expected dim text for {expected:?}"
        );
    }
}

// Scenario: composer > Grapheme clusters > Wide character
#[test]
fn wide_characters_take_two_columns_and_left_places_cursor_on_second_character() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 40,
        rows: 24,
    });
    apply(&mut state, typed("日本"));
    state.update(key("left"));

    let mut terminal = screen_of(&state, 40, 24);
    let inner = composer_inner(&state, 40, 24);
    let buffer = terminal.backend().buffer();

    assert_eq!(buffer[(inner.x, inner.y)].symbol(), "日");
    assert_eq!(buffer[(inner.x + 2, inner.y)].symbol(), "本");
    assert_eq!(buffer[(inner.x + 4, inner.y)].symbol(), " ");
    let cursor = terminal.backend_mut().get_cursor_position().unwrap();
    assert_eq!(cursor, Position::new(inner.x + 2, inner.y));
}
