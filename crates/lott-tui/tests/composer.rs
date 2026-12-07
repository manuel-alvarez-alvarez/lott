//! View and cursor tests of the `composer` capability on a backend in memory.

use lott_core::model::SessionEvent;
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
    let inner = text_area(composer);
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

/// The text rows of the composer: under the rule, from column 4, ending 3
/// columns before the send icon.
fn text_area(composer: Rect) -> Rect {
    Rect::new(
        composer.x + 4,
        composer.y + 1,
        composer.width.saturating_sub(8),
        composer.height.saturating_sub(1),
    )
}

fn composer_inner(state: &State, columns: u16, rows: u16) -> Rect {
    let composer = lott_tui::regions(state, Rect::new(0, 0, columns, rows)).composer;
    text_area(composer)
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
    // 42 screen columns = 40 text columns inside the border.
    state.update(Event::Resize {
        columns: 42,
        rows: 24,
    });
    apply(
        &mut state,
        typed("alpha beta gamma delta epsilon zeta theta"),
    );

    let terminal = screen_of(&state, 42, 24);
    let shown: Vec<String> = composer_rows(&state, &terminal)
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect();

    assert_eq!(shown, ["alpha beta gamma delta epsilon", "zeta theta"]);
    assert_eq!(state.draft(), "alpha beta gamma delta epsilon zeta theta");
}

// Scenario: composer > Line wrap > Long word
#[test]
fn word_wider_than_the_text_width_breaks_at_the_text_width() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 42,
        rows: 24,
    });
    let text = "x".repeat(45);
    apply(&mut state, typed(&text));

    let terminal = screen_of(&state, 42, 24);
    let shown: Vec<String> = composer_rows(&state, &terminal)
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect();

    assert_eq!(shown, ["x".repeat(34), "x".repeat(11)]);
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
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    })));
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

    assert_eq!(shown[0].trim_end(), "Message Fake Agent");
    assert_eq!(state.draft(), "");
    let buffer = terminal.backend().buffer();
    for x in inner.x..inner.x + "Message Fake Agent".len() as u16 {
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
        "Message Fake Agent"
    );

    apply(&mut state, typed("h"));

    let terminal = screen_of(&state, 40, 24);
    let inner = composer_inner(&state, 40, 24);
    let shown = composer_rows(&state, &terminal);

    assert_eq!(shown[0].trim_end(), "h");
    assert!(!shown[0].contains("Message Fake Agent"));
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
                    not_found: true,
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

fn connected_with_suggestion(blocks: Vec<Vec<lott_core::model::ContentBlock>>) -> State {
    use lott_core::model::{SessionEvent, SessionUpdate};
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Suggestions(blocks),
    })));
    state
}

// Scenario: composer > Prompt suggestion > Suggestion as dim text
#[test]
fn a_suggestion_shows_as_dim_text_in_the_empty_composer() {
    use lott_core::model::ContentBlock;
    let state = connected_with_suggestion(vec![vec![ContentBlock::Text("Run the tests".into())]]);
    let terminal = screen_of(&state, 80, 24);
    let inner = composer_inner(&state, 80, 24);
    let rows = composer_rows(&state, &terminal);
    assert!(rows[0].starts_with("Run the tests"));
    let buffer = terminal.backend().buffer();
    for x in inner.x..inner.x + 13 {
        assert!(buffer[(x, inner.y)].modifier.contains(Modifier::DIM));
    }
    assert_eq!(state.draft(), "");
}

#[test]
fn a_suggestion_shows_only_its_first_line_cut_to_the_width() {
    use lott_core::model::ContentBlock;
    let text = "Run all the tests of the whole workspace again\nthen commit";
    let state = connected_with_suggestion(vec![vec![ContentBlock::Text(text.into())]]);
    let terminal = screen_of(&state, 42, 12);
    assert_eq!(
        composer_rows(&state, &terminal)[0],
        "Run all the tests of the whole wo…"
    );
}

#[test]
fn a_paste_chip_shows_its_label_and_a_wide_chip_is_cut() {
    let mut state = State::default();
    state.update(Event::Paste("1\n2\n3\n4\n5\n6\n7\n8\n9\n10".into()));
    let terminal = screen_of(&state, 80, 24);
    assert!(composer_rows(&state, &terminal)[0].starts_with("[Pasted #1 +10 lines]"));

    // At a text width of 10 columns: 9 columns of label and the ellipsis.
    // A screen that small shows only `Terminal too small`, so the layout gives the row.
    let draft = state.composer();
    let layout = draft.layout(10);
    assert_eq!(
        layout.display_row(draft, 0, lott_core::safety::DisplayOptions::unicode()),
        "[Pasted #…"
    );
}

#[test]
fn the_footer_shows_the_message_of_the_last_action() {
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(key("alt+e"));
    let terminal = screen_of(&state, 40, 12);
    let buffer = terminal.backend().buffer();
    let footer: String = (0..40)
        .map(|x| buffer[(x, 11)].symbol().to_owned())
        .collect();
    assert!(
        footer.starts_with(" No pasted text at the cursor"),
        "{footer:?}"
    );
}

#[test]
fn the_history_search_overlay_shows_the_query_and_the_rows() {
    let mut state = State::default();
    state.add_history("Fix the PORT race");
    state.add_history("add a test");
    state.update(key("ctrl+r"));
    apply(&mut state, typed("port"));
    let terminal = screen_of(&state, 40, 12);
    let buffer = terminal.backend().buffer();
    let screen: Vec<String> = (0..12)
        .map(|y| {
            (0..40)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect()
        })
        .collect();
    let all = screen.join("\n");
    // The filter is in the composer row, after the user icon.
    assert!(all.contains("port"), "{all}");
    assert!(!all.contains("> port"), "{all}");
    assert!(all.contains("Fix the PORT race"), "{all}");
    assert!(!all.contains("add a test"), "{all}");
}

// Scenario: composer > Border labels > Session without a mode option
#[test]
fn a_full_stash_shows_stash_on_the_top_border() {
    let mut state = State::default();
    apply(&mut state, typed("one"));
    let terminal = screen_of(&state, 40, 12);
    let composer = lott_tui::regions(&state, Rect::new(0, 0, 40, 12)).composer;
    let border = |terminal: &Terminal<TestBackend>| -> String {
        let buffer = terminal.backend().buffer();
        (0..40)
            .map(|x| buffer[(x, composer.y)].symbol().to_owned())
            .collect()
    };
    assert!(!border(&terminal).contains("stash"));

    state.update(key("ctrl+s"));
    let terminal = screen_of(&state, 40, 12);
    let top = border(&terminal);
    assert!(top.contains("stash"), "{top:?}");
    assert_eq!(top.replace(['─', '┌', '┐'], "").trim(), "stash");
}

// Scenario: composer > Border colour > No colours
#[test]
fn the_mode_label_shows_without_colours() {
    use lott_core::model::{ConfigOption, ConfigValue, SelectValue, SessionEvent, SessionUpdate};
    let mut settings = Settings::default();
    settings.ui.colors = lott_core::settings::Colors::None;
    let mut state = State::new(settings, Vec::new());
    let value = |name: &str| SelectValue {
        id: name.into(),
        name: name.into(),
        description: None,
        group: None,
    };
    for event in [
        SessionEvent::Opened {
            id: "s1".into(),
            cwd: "/work".into(),
            additional_directories: Vec::new(),
        },
        SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::ConfigOptions(vec![ConfigOption {
                id: "mode".into(),
                name: "Mode".into(),
                description: None,
                category: Some("mode".into()),
                value: ConfigValue::Select {
                    current: "Plan".into(),
                    values: vec![value("Default"), value("Plan")],
                },
            }]),
        },
    ] {
        state.update(Event::Agent(AgentEvent::Session(event)));
    }
    let terminal = screen_of(&state, 40, 12);
    let composer = lott_tui::regions(&state, Rect::new(0, 0, 40, 12)).composer;
    let buffer = terminal.backend().buffer();
    let top: String = (0..40)
        .map(|x| buffer[(x, composer.y)].symbol().to_owned())
        .collect();
    // The mode name shows in the footer, and not on the rule.
    assert_eq!(top.replace('─', "").trim(), "");
    let footer: String = (0..40)
        .map(|x| buffer[(x, 11)].symbol().to_owned())
        .collect();
    assert!(footer.trim_end().ends_with("Plan"), "{footer:?}");
    // No colour: the rule has the default style.
    assert_eq!(
        buffer[(composer.x, composer.y)].fg,
        ratatui::style::Color::Reset
    );
}
