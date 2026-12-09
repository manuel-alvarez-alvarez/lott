//! The view rules of the `app-shell` capability, on a backend in memory.

use std::path::PathBuf;
use std::time::Instant;

use insta::assert_snapshot;
use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::{AgentEvent, Event, Key, KeyCode, State, action};
use lott_tui::{LiveArea, Painter, Regions};
use ratatui::Terminal;
use ratatui::backend::{Backend, TestBackend};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

fn screen_of(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn rows(buffer: &Buffer) -> Vec<String> {
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect())
        .collect()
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

// Scenario: app-shell > Main screen regions > Idle session with an empty draft
#[test]
fn an_idle_session_with_an_empty_draft_has_the_five_regions() {
    let mut state = State::default();
    state.update(opened("s1"));

    let regions = lott_tui::regions(&state, Rect::new(0, 0, 80, 24));

    // Rows 1 to 20, then rows 21 and 22 (the rule and one text row), then the
    // footer rule in row 23 and the footer in row 24.
    assert_eq!(regions.transcript, Rect::new(0, 0, 80, 20));
    assert_eq!(regions.live.height, 0);
    assert_eq!(regions.composer, Rect::new(0, 20, 80, 2));
    assert_eq!(regions.footer_rule, Rect::new(0, 22, 80, 1));
    assert_eq!(regions.footer, Rect::new(0, 23, 80, 1));
}

// Scenario: app-shell > Main screen regions > Narrow terminal
#[test]
fn a_narrow_terminal_shows_the_transcript_the_composer_and_the_footer() {
    let mut state = State::default();
    state.update(Event::Key(Key::ctrl('c')));

    let terminal = screen_of(&state, 40, 10);

    let regions = lott_tui::regions(&state, Rect::new(0, 0, 40, 10));
    assert!(regions.transcript.height >= 1);
    assert_eq!(regions.composer.height, 2);
    assert!(regions.screen.width == 40 && regions.screen.height == 10);
    assert!(terminal.backend().buffer().content.chunks(40).all(|row| {
        row.iter()
            .map(|cell| lott_core::safety::display_width(cell.symbol()))
            .sum::<usize>()
            <= 40
    }));
    assert_eq!(regions.footer, Rect::new(0, 9, 40, 1));
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  lott 0.1.0                          "
    "                                        "
    "    Connecting                          "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Ctrl+C again to quit                   "
    "#);
}

// Scenario: app-shell > Live area rows > Order of the rows
#[test]
fn the_status_row_is_above_the_plan_row_and_the_plan_row_above_the_queue_row() {
    let live = LiveArea {
        status: Some("Working".into()),
        plan: vec!["Write the test".into()],
        queue: vec!["Queued 1: hello".into()],
        ..LiveArea::default()
    };

    assert_eq!(
        live.fit(8),
        ["Working", "Write the test", "Queued 1: hello"]
    );
}

#[test]
fn rows_go_in_the_order_of_the_removal_until_they_fit() {
    let live = LiveArea {
        status: Some("status".into()),
        subagents: Some("subagents".into()),
        background: Some("background".into()),
        plan: vec!["plan 1".into(), "plan 2".into()],
        plan_styled: Vec::new(),
        queue: vec!["queue 1".into(), "queue 2".into()],
        ..LiveArea::default()
    };

    let fits: Vec<Vec<&str>> = (1..=8).rev().map(|room| live.fit(room)).collect();

    let expected: [&[&str]; 8] = [
        &[
            "status",
            "subagents",
            "background",
            "plan 1",
            "plan 2",
            "queue 1",
            "queue 2",
        ],
        &[
            "status",
            "subagents",
            "background",
            "plan 1",
            "plan 2",
            "queue 1",
            "queue 2",
        ],
        &[
            "status",
            "subagents",
            "background",
            "plan 1",
            "queue 1",
            "queue 2",
        ],
        &["status", "subagents", "background", "plan 1", "queue 1"],
        &["status", "subagents", "plan 1", "queue 1"],
        &["status", "plan 1", "queue 1"],
        &["status", "queue 1"],
        &["status"],
    ];
    assert_eq!(fits, expected.map(|rows| rows.to_vec()));
}

// Scenario: app-shell > Live area rows > Short terminal
#[test]
fn a_short_terminal_keeps_the_status_row_and_one_transcript_row() {
    let live = LiveArea {
        status: Some("Working".into()),
        plan: (1..=6).map(|n| format!("step {n}")).collect(),
        queue: (1..=3).map(|n| format!("Queued {n}")).collect(),
        ..LiveArea::default()
    };
    let area = Rect::new(0, 0, 80, 10);
    let free = Regions::new(area, 1, 0).transcript.height;

    let shown = live.fit(Regions::live_room(free));
    let regions = Regions::new(area, 1, u16::try_from(shown.len()).unwrap());

    assert_eq!(shown.first(), Some(&"Working"));
    assert!(regions.transcript.height >= 1);
}

#[test]
fn the_live_area_of_a_busy_session_shows_the_status_row_above_the_composer() {
    let base = Instant::now();
    let mut state = State::default();
    state.update_at(opened("s1"), base);
    state.update_at(running("s1"), base);
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(&state, frame, base))
        .expect("the screen draws");

    assert_snapshot!(terminal.backend(), @r#"
    " ◇  lott 0.1.0                          "
    "                                        "
    "    Connecting                          "
    "                                        "
    "                                        "
    " ⠋  Working · 0s                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter queue  Ctrl+X interrupt and send "
    "#);
}

// Scenario: app-shell > Overlays > Footer under an overlay
#[test]
fn the_footer_stays_under_the_transcript_viewer() {
    let mut state = State::default();
    state.update(Event::Run(action::action("transcript.view").unwrap()));

    let terminal = screen_of(&state, 50, 10);

    let regions = lott_tui::regions(&state, Rect::new(0, 0, 50, 10));
    assert_eq!(regions.overlay(), Rect::new(0, 0, 50, 6));
    assert_eq!(regions.footer, Rect::new(0, 9, 50, 1));
    assert_snapshot!(terminal.backend(), @r#"
        "── Transcript ───────────────────── item 0 of 0 ──"
        "No items                                          "
        "                                                  "
        "                                                  "
        "                                                  "
        " [ ] tool  a all  Esc close                       "
        "──────────────────────────────────────────────────"
        " »                                              ⏎ "
        "──────────────────────────────────────────────────"
        "                                                  "
    "#);
}

// Scenario: app-shell > Quit > Quit while a session works
#[test]
fn the_quit_confirmation_shows_the_count_of_the_sessions_that_work() {
    let mut state = State::default();
    for event in [opened("s1"), opened("s2"), running("s2")] {
        state.update(event);
    }
    state.update(Event::Run(action::action(action::QUIT).unwrap()));

    let terminal = screen_of(&state, 41, 10);

    assert_eq!(state.exit(), None);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  lott 0.1.0                           "
    "                                         "
    "    Connecting                           "
    "                                         "
    "▌   Quit                                 "
    "▌   Sessions that still work: 1          "
    "▌                                        "
    " »  Answer above                         "
    "─────────────────────────────────────────"
    " Enter quit  Esc stay                    "
    "#);
}

// Scenario: app-shell > Redraw > Redraw after stray output
#[test]
fn ctrl_l_draws_each_cell_again_and_keeps_the_draft() {
    let mut state = State::default();
    for c in "fix".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    let mut painter = Painter::default();
    painter.draw(&mut terminal, &state).unwrap();
    let before = rows(terminal.backend().buffer());
    // A different program writes on the terminal.
    let stray = Buffer::with_lines(["stray text"]);
    let cells = stray.content.iter().enumerate();
    let cells: Vec<_> = cells.map(|(x, cell)| (x as u16, 5, cell)).collect();
    terminal.backend_mut().draw(cells.into_iter()).unwrap();

    state.update(Event::Key(Key::ctrl('l')));
    painter.draw(&mut terminal, &state).unwrap();

    assert_eq!(rows(terminal.backend().buffer()), before);
    assert_eq!(state.draft(), "fix");
}

#[test]
fn a_dialog_under_an_overlay_does_not_cover_the_overlay() {
    let mut state = State::default();
    for event in [opened("s1"), opened("s2"), running("s2")] {
        state.update(event);
    }
    state.update(Event::Run(action::action(action::QUIT).unwrap()));
    state.update(Event::Key(Key::plain(KeyCode::F(3))));

    let terminal = screen_of(&state, 40, 10);

    let rows = rows(terminal.backend().buffer());
    let regions = lott_tui::regions(&state, Rect::new(0, 0, 40, 10));
    let top = usize::from(regions.overlay().y);
    assert!(rows[top].contains("Transcript"), "{rows:#?}");
    assert!(rows.iter().all(|row| !row.contains("Quit?")), "{rows:#?}");
}

#[test]
fn a_tall_composer_leaves_the_transcript_one_row() {
    for (area, text_rows) in [
        (Rect::new(0, 0, 40, 10), 8),
        (Rect::new(0, 0, 80, 12), 10),
        (Rect::new(0, 0, 40, 10), u16::MAX),
    ] {
        let regions = Regions::new(area, text_rows, 0);

        assert_eq!(regions.transcript.height, 1, "{area:?} {text_rows}");
        assert_eq!(regions.footer.bottom(), area.bottom());
    }
}
