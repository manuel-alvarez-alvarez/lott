//! The view rules of the `prompt-turn` capability, on a backend in memory:
//! the status row and the spinner.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::model::{
    BackgroundWork, ReportedState, SessionEvent, SessionUpdate, StateReport, StopReason,
};
use lott_core::{Abilities, AgentEvent, Chip, Event, Key, KeyCode, Settings, State, action};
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
    let row = rows
        .into_iter()
        .find(|row| row.contains("Working"))
        .expect("the status row shows");
    // The spinner is in column 1 and the text starts in column 4.
    let icon: String = row.chars().nth(1).map(String::from).unwrap_or_default();
    let text: String = row.chars().skip(4).collect();
    format!("{icon} {}", text.trim_end())
        .trim_start()
        .to_owned()
}

/// The part of `row` from column 4, with no trailing spaces.
fn body(row: &str) -> String {
    row.chars()
        .skip(4)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The place of the row with `text` and `fact`: the text starts in column 4 and
/// the fact ends the row.
fn find_row(rows: &[String], text: &str, fact: &str) -> Option<usize> {
    rows.iter().position(|row| {
        let body = body(row);
        body.starts_with(text) && body.ends_with(fact)
    })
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

    assert_eq!(row, "⠋ Working · 12s");
}

// Scenario: prompt-turn > Status row > Status table
#[test]
fn the_status_row_shows_the_act_and_the_turn_time() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    open_call(&mut state, "t1", ToolKind::Execute, |call| {
        call.content = Field::Value(vec![ToolContent::Terminal("term1".into())]);
    });
    session_update(
        &mut state,
        SessionUpdate::Terminal(lott_core::model::TerminalUpdate {
            id: "term1".into(),
            command: Field::Value("cargo test".into()),
            ..lott_core::model::TerminalUpdate::default()
        }),
    );

    let rows = render(&state, 60, 12, base + Duration::from_secs(12));

    let row = rows
        .iter()
        .find(|row| row.contains("Running cargo test"))
        .expect("the status row shows the act");
    assert_eq!(body(row), "Running cargo test · 12s");
    assert!(!rows.iter().any(|row| row.contains("Working")));
}

// Scenario: prompt-turn > Status row > Status row during an interrupt
#[test]
fn status_row_during_an_interrupt() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    let base = Instant::now();
    let mut state = running_state(settings, base);
    state.update_at(Event::Key(Key::parse("esc").unwrap()), base);

    let rows = render(&state, 60, 12, base + Duration::from_secs(48));

    let row = rows
        .iter()
        .find(|row| row.contains("Interrupting"))
        .expect("the status row shows");
    assert_eq!(body(row), "Interrupting · 48s");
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

fn render(state: &State, columns: u16, rows: u16, now: Instant) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn type_and_enter(state: &mut State, text: &str, at: Instant) {
    for c in text.chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), at);
    }
    state.update_at(Event::Key(Key::parse("enter").unwrap()), at);
}

// Scenario: prompt-turn > Background work row > Three types of background work
#[test]
fn the_live_area_draws_the_background_row() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    let report = |background| {
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Idle,
                stop_reason: None,
                background,
            }),
        }))
    };
    state.update_at(
        report(Some(vec![
            BackgroundWork::Terminal("t1".into()),
            BackgroundWork::Terminal("t2".into()),
            BackgroundWork::ToolCall("c1".into()),
            BackgroundWork::Subagent("c2".into()),
        ])),
        base,
    );

    let rows = render(&state, 60, 12, base);
    assert!(
        rows.iter()
            .any(|row| body(row) == "Background: 2 terminals, 1 tool call, 1 subagent"),
        "{rows:#?}"
    );

    state.update_at(report(Some(Vec::new())), base);
    let rows = render(&state, 60, 12, base);
    assert!(
        !rows.iter().any(|row| row.contains("Background")),
        "{rows:#?}"
    );
}

// Scenario: prompt-turn > Queue rows > Two queued prompts
#[test]
fn the_live_area_shows_queued_prompts_in_order() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    type_and_enter(&mut state, "a", base);
    type_and_enter(&mut state, "b", base);

    let rows = render(&state, 60, 12, base);

    let first = find_row(&rows, "a", "queued");
    let second = find_row(&rows, "b", "queued · Alt+Up edit");
    assert!(
        first.is_some() && second == first.map(|i| i + 1),
        "{rows:#?}"
    );
}

// Scenario: prompt-turn > Queue rows > Five queued prompts
#[test]
fn the_live_area_shows_three_queued_rows_and_a_more_row() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    for text in ["one", "two", "three", "four", "five"] {
        type_and_enter(&mut state, text, base);
    }

    let rows = render(&state, 60, 14, base);

    let first = find_row(&rows, "one", "queued");
    let second = find_row(&rows, "two", "queued");
    let third = find_row(&rows, "three", "queued");
    let more = rows.iter().position(|r| body(r) == "+2 more");
    assert!(
        first.is_some()
            && second == first.map(|i| i + 1)
            && third == first.map(|i| i + 2)
            && more == first.map(|i| i + 3),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|r| r.contains("four")), "{rows:#?}");
}

// Scenario: prompt-turn > Queue rows > Prompt with only an image
#[test]
fn the_live_area_shows_no_text_for_an_image_only_prompt_and_cuts_long_rows() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    state.insert_chip(Chip::image("[Image #1]"));
    state.update_at(Event::Key(Key::parse("enter").unwrap()), base);
    type_and_enter(
        &mut state,
        "a very long queued prompt that must be truncated at the screen width",
        base,
    );

    let rows = render(&state, 40, 12, base);

    assert!(
        find_row(&rows, "(no text)", "queued").is_some(),
        "{rows:#?}"
    );
    let second = rows
        .iter()
        .find(|r| body(r).starts_with("a very long"))
        .expect("second queued row");
    // The text ends with `…` and the fact stays.
    assert!(body(second).contains('…'), "{second:?}");
    assert!(body(second).ends_with("queued · Alt+Up edit"), "{second:?}");
}

// Scenario: prompt-turn > Paused queue > Turn ends with an interrupt
#[test]
fn the_live_area_shows_the_paused_row_before_the_queued_rows() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    type_and_enter(&mut state, "a", base);
    state.take_commands();
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(std::time::SystemTime::UNIX_EPOCH),
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Idle,
                stop_reason: Some(StopReason::Cancelled),
                background: None,
            }),
        })),
        base,
    );

    assert!(state.take_commands().is_empty());
    let rows = render(&state, 60, 12, base);

    let paused = find_row(&rows, "Queue paused", "Ctrl+X send");
    let queued = find_row(&rows, "a", "queued · Alt+Up edit");
    assert!(
        paused.is_some() && queued == paused.map(|i| i + 1),
        "{rows:#?}"
    );
}

// Scenario: prompt-turn > One prompt that waits for the agent > Enter before the answer
#[test]
fn the_live_area_shows_sending_as_the_first_queue_row() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                steering: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
        base,
    );
    for c in "use the other file".chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), base);
    }
    state.update_at(Event::Key(Key::parse("ctrl+x").unwrap()), base);
    type_and_enter(&mut state, "and the tests", base);

    let rows = render(&state, 60, 12, base);

    let sending = find_row(&rows, "use the other file", "sending");
    let queued = find_row(&rows, "and the tests", "queued · Alt+Up edit");
    assert!(
        sending.is_some() && queued == sending.map(|i| i + 1),
        "{rows:#?}"
    );
}

// Scenario: prompt-turn > Queue overlay > Open the queue
// Scenario: prompt-turn > Queue overlay > Empty queue
#[test]
fn the_queue_overlay_draws_its_rows_and_its_empty_message() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    state.update_at(Event::Run(action::action("queue.open").unwrap()), base);
    let empty_screen = render(&state, 50, 12, base);
    assert!(
        empty_screen
            .iter()
            .any(|r| r.contains("The queue is empty")),
        "{empty_screen:#?}"
    );
    state.update_at(Event::Key(Key::parse("esc").unwrap()), base);

    for text in ["one", "two", "three", "four", "five"] {
        type_and_enter(&mut state, text, base);
    }
    type_and_enter(&mut state, "/queue", base);

    let screen = render(&state, 50, 14, base);
    for (place, text) in [
        ("1", "one"),
        ("2", "two"),
        ("3", "three"),
        ("4", "four"),
        ("5", "five"),
    ] {
        // The row has its place in the first column and its text after it.
        assert!(
            screen.iter().any(|r| r
                .trim_start_matches('▌')
                .trim_start()
                .starts_with(&format!("{place}  {text}"))),
            "missing {place} {text} in {screen:#?}"
        );
    }
    assert!(!screen.iter().any(|r| r.contains("Queued")), "{screen:#?}");
}

// Scenario: prompt-turn > Send-now hint > Send-now hint table
#[test]
fn the_footer_shows_the_send_now_hint_for_v1_with_and_without_steering() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);

    let without = render(&state, 60, 12, base);
    assert_eq!(
        without.last().map(String::as_str),
        Some(" Enter queue  Ctrl+X interrupt and send  Esc interrupt")
    );

    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                steering: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
        base,
    );

    let with = render(&state, 60, 12, base);
    assert_eq!(
        with.last().map(String::as_str),
        Some(" Enter queue  Ctrl+X steer  Esc interrupt")
    );
}

/// The cells of the screen at `now`.
fn cells(state: &State, columns: u16, rows: u16, now: Instant) -> ratatui::buffer::Buffer {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    terminal.backend().buffer().clone()
}

/// The place of the first row that starts with `text` in column 4.
fn row_with(rows: &[String], text: &str) -> u16 {
    let at = rows
        .iter()
        .position(|row| body(row).starts_with(text))
        .unwrap_or_else(|| panic!("no row with {text:?}: {rows:#?}"));
    u16::try_from(at).unwrap()
}

/// The cells of `row` from column 0 to `last` have the plane `user_background`.
fn assert_plane(buffer: &ratatui::buffer::Buffer, row: u16, last: u16) {
    for x in 0..=last {
        assert_eq!(
            buffer[(x, row)].bg,
            ratatui::style::Color::DarkGray,
            "({x}, {row})"
        );
    }
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Queue rows on the plane
#[test]
fn the_queue_rows_are_on_the_plane() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    type_and_enter(&mut state, "a", base);
    type_and_enter(&mut state, "b", base);

    let rows = render(&state, 80, 24, base);
    let buffer = cells(&state, 80, 24, base);
    assert_plane(&buffer, row_with(&rows, "a "), 79);
    assert_plane(&buffer, row_with(&rows, "b "), 79);
    assert!(
        rows.iter()
            .all(|row| !row.contains('▄') && !row.contains('▀')),
        "{rows:#?}"
    );
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Sending row on the plane
#[test]
fn the_sending_row_is_on_the_plane() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                steering: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
        base,
    );
    for c in "use the other file".chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), base);
    }
    state.update_at(Event::Key(Key::parse("ctrl+x").unwrap()), base);

    let rows = render(&state, 80, 24, base);
    let buffer = cells(&state, 80, 24, base);
    assert_plane(&buffer, row_with(&rows, "use the other file"), 79);
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Queue rows at the smallest screen
#[test]
fn the_queue_rows_fit_the_smallest_screen() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    type_and_enter(&mut state, "run the tests", base);

    let rows = render(&state, 40, 10, base);
    let buffer = cells(&state, 40, 10, base);
    let y = row_with(&rows, "run the tests");
    let row: Vec<char> = rows[usize::from(y)].chars().collect();
    assert_eq!(row[1], '»', "the user icon");
    assert_eq!(row[4..17].iter().collect::<String>(), "run the tests");
    assert_eq!(
        row[19..39].iter().collect::<String>(),
        "queued · Alt+Up edit"
    );
    assert_plane(&buffer, y, 39);
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Queue rows on the plane
#[test]
fn the_more_row_is_on_the_plane() {
    let base = Instant::now();
    let mut state = running_state(Settings::default(), base);
    for text in ["a", "b", "c", "d", "e"] {
        type_and_enter(&mut state, text, base);
    }

    let rows = render(&state, 80, 24, base);
    let buffer = cells(&state, 80, 24, base);
    assert_plane(&buffer, row_with(&rows, "+2 more"), 79);
}

// ---- The act of a turn ----

use lott_core::model::{
    Diff, Field, MessageKind, ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};

fn act(state: &State) -> String {
    state
        .visible()
        .expect("the session")
        .act(lott_core::safety::DisplayOptions::unicode())
}

fn session_update(state: &mut State, update: SessionUpdate) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(std::time::SystemTime::UNIX_EPOCH),
        update,
    })));
}

fn open_call(state: &mut State, id: &str, kind: ToolKind, edit: impl FnOnce(&mut ToolCallUpdate)) {
    let mut call = ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value("Work".into()),
        kind: Field::Value(kind),
        status: Field::Value(ToolStatus::InProgress),
        ..ToolCallUpdate::default()
    };
    edit(&mut call);
    session_update(state, SessionUpdate::ToolCall(Box::new(call)));
}

fn chunk(state: &mut State, kind: MessageKind, text: &str) {
    session_update(
        state,
        SessionUpdate::MessageChunk {
            kind,
            id: None,
            block: lott_core::model::ContentBlock::Text(text.into()),
        },
    );
}

// Scenario: prompt-turn > Act of a turn > Act table
#[test]
fn act_table() {
    let base = Instant::now();
    let fresh = || running_state(Settings::default(), base);
    // The user interrupted the turn.
    let mut state = fresh();
    state.update(Event::Run(action::action("app.interrupt").unwrap()));
    assert_eq!(act(&state), "Interrupting");
    // A request waits for the user.
    let mut state = fresh();
    session_update(
        &mut state,
        SessionUpdate::State(StateReport {
            state: ReportedState::RequiresAction,
            stop_reason: None,
            background: None,
        }),
    );
    assert_eq!(act(&state), "Waiting for you");
    // A thought streams.
    let mut state = fresh();
    open_call(&mut state, "t1", ToolKind::Execute, |_| {});
    chunk(&mut state, MessageKind::Thought, "hmm");
    assert_eq!(act(&state), "Thinking");
    // An agent message streams.
    let mut state = fresh();
    open_call(&mut state, "t1", ToolKind::Execute, |_| {});
    chunk(&mut state, MessageKind::Agent, "ok");
    assert_eq!(act(&state), "Writing");
    // The kinds of the newest open tool call.
    for (kind, verb) in [
        (ToolKind::Read, "Exploring"),
        (ToolKind::Search, "Exploring"),
        (ToolKind::Fetch, "Exploring"),
        (ToolKind::Edit, "Editing"),
        (ToolKind::Delete, "Editing"),
        (ToolKind::Move, "Editing"),
        (ToolKind::Execute, "Running"),
    ] {
        let mut state = fresh();
        open_call(&mut state, "t1", ToolKind::Other, |_| {});
        open_call(&mut state, "t2", kind.clone(), |_| {});
        assert_eq!(act(&state), format!("{verb} Work"), "{kind:?}");
    }
    // Each other case.
    assert_eq!(act(&fresh()), "Working");
}

// Scenario: prompt-turn > Act of a turn > Command that runs
#[test]
fn command_that_runs() {
    let mut state = running_state(Settings::default(), Instant::now());
    open_call(&mut state, "t1", ToolKind::Execute, |call| {
        call.content = Field::Value(vec![ToolContent::Terminal("term1".into())]);
    });
    session_update(
        &mut state,
        SessionUpdate::Terminal(lott_core::model::TerminalUpdate {
            id: "term1".into(),
            command: Field::Value("cargo test".into()),
            ..lott_core::model::TerminalUpdate::default()
        }),
    );
    assert_eq!(act(&state), "Running cargo test");
}

// Scenario: prompt-turn > Act of a turn > Edit of a file
#[test]
fn edit_of_a_file() {
    let mut state = running_state(Settings::default(), Instant::now());
    open_call(&mut state, "t1", ToolKind::Edit, |call| {
        call.content = Field::Value(vec![ToolContent::Diff(Diff {
            path: "/work/src/parser.rs".into(),
            old_text: Some("a".into()),
            new_text: "b".into(),
        })]);
    });
    assert_eq!(act(&state), "Editing parser.rs");
}

// Scenario: prompt-turn > Act of a turn > Open tool call of a different kind
#[test]
fn open_tool_call_of_a_different_kind() {
    let mut state = running_state(Settings::default(), Instant::now());
    open_call(&mut state, "t1", ToolKind::Other, |_| {});
    assert_eq!(act(&state), "Working");
}

// Scenario: prompt-turn > Act of a turn > Act table
// Requirement: tool-calls > Think tool call: the thought streams while the tool call is open.
#[test]
fn an_open_think_call_is_a_thought_that_streams() {
    let mut state = running_state(Settings::default(), Instant::now());
    open_call(&mut state, "t1", ToolKind::Execute, |_| {});
    open_call(&mut state, "k", ToolKind::Think, |_| {});
    assert_eq!(act(&state), "Thinking");
}
