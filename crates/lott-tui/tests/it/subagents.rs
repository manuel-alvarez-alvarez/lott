//! The view rules of the `subagents` capability, on a backend in memory: the
//! row of a child view, the subagents row, the subagent list and the use data
//! of a child session.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::model::{
    ChildState, ConfigOption, ConfigValue, ContextUse, Cost, Field, ReportedState, SelectValue,
    SessionEvent, SessionUpdate, SubagentUpdate,
};
use lott_core::{AgentEvent, Event, Key, KeyCode, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn rows(state: &State, columns: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, height)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(usize::from(columns))
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn state_with(items: &[&str]) -> State {
    let mut settings = Settings::default();
    settings.footer.items = items.iter().map(|item| (*item).to_owned()).collect();
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    state
}

fn update(state: &mut State, id: &str, update: SessionUpdate) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: id.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })));
}

fn child(state: &mut State, id: &str, title: &str, reported: ReportedState) {
    update(
        state,
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: id.into(),
            title: Field::Value(title.into()),
            state: Field::Value(ChildState {
                state: reported,
                stop_reason: None,
            }),
            ..SubagentUpdate::default()
        })),
    );
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn open_list_and_enter(state: &mut State) {
    state.update(Event::Run(
        lott_core::action::action("subagent.view").unwrap(),
    ));
    press(state, "enter");
}

// Scenario: subagents > Subagents row > Children that work and wait
#[test]
fn the_live_area_shows_the_subagents_row() {
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "A", ReportedState::Running);
    child(&mut state, "c2", "B", ReportedState::Running);
    child(&mut state, "c3", "C", ReportedState::RequiresAction);
    child(&mut state, "c4", "D", ReportedState::Idle);

    let screen = rows(&state, 60, 14);

    assert!(
        screen
            .iter()
            .any(|row| row == "    Subagents: 2 working, 1 waiting"),
        "{screen:#?}"
    );
}

// Scenario: subagents > Subagents row > All children are idle
#[test]
fn the_live_area_shows_no_row_when_each_child_is_idle() {
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "A", ReportedState::Idle);

    let screen = rows(&state, 60, 14);

    assert!(screen.iter().all(|row| !row.contains("Subagents")));
}

// Scenario: subagents > Child view > Row of the child view
#[test]
fn the_row_of_a_child_view_shows_in_place_of_the_composer() {
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    state.update(Event::Key(Key::plain(KeyCode::Char('x'))));
    assert_eq!(state.draft(), "x");
    press(&mut state, "backspace");
    open_list_and_enter(&mut state);

    let screen = rows(&state, 60, 12);

    // The rule stays, and the one row under it replaces the text rows.
    let rule = screen
        .iter()
        .position(|row| row.starts_with('─'))
        .expect("the rule of the composer");
    let row = &screen[rule + 1];
    assert!(
        row.starts_with("    Subagent Explore · read only"),
        "{screen:#?}"
    );
    assert!(row.ends_with("Esc back"), "{screen:#?}");
    assert!(
        screen.iter().all(|row| !row.contains('┌')),
        "no composer box: {screen:#?}"
    );
    assert!(
        screen.iter().all(|row| !row.contains('»')),
        "no composer text row: {screen:#?}"
    );
}

// Scenario: subagents > Child view > Text in a child view
#[test]
fn text_in_a_child_view_changes_no_screen_row() {
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    open_list_and_enter(&mut state);
    let before = rows(&state, 60, 12);

    type_text(&mut state, "/he");

    assert_eq!(rows(&state, 60, 12), before);
}

// Scenario: subagents > Child session with an unknown state > Agent loses sight of a child
#[test]
fn the_child_view_shows_state_unknown_in_its_status_row() {
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "Explore", ReportedState::Unknown);
    open_list_and_enter(&mut state);

    let screen = rows(&state, 60, 12);

    assert!(
        screen.iter().any(|row| row == "    State unknown"),
        "{screen:#?}"
    );
}

// Scenario: subagents > Subagent list > List with a child of a child
#[test]
fn the_list_overlay_draws_one_row_for_each_child() {
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "Explore", ReportedState::Running);
    update(
        &mut state,
        "c1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c2".into(),
            title: Field::Value("Grep".into()),
            ..SubagentUpdate::default()
        })),
    );
    child(&mut state, "c3", "Test", ReportedState::Idle);
    state.update(Event::Run(
        lott_core::action::action("subagent.view").unwrap(),
    ));

    let screen = rows(&state, 60, 12);

    let at = |name: &str| screen.iter().position(|row| row.contains(name)).unwrap();
    assert!(at("Explore") < at("Grep") && at("Grep") < at("Test"));
    let col = |name: &str| {
        let row = &screen[at(name)];
        row[..row.find(name).unwrap()].chars().count()
    };
    assert_eq!(col("Grep"), col("Explore") + 2);
}

fn usage(state: &mut State, id: &str, used: u64, size: u64, cost: Option<f64>) {
    update(
        state,
        id,
        SessionUpdate::Usage {
            context: Field::Value(ContextUse { used, size }),
            cost: cost.map_or(Field::Keep, |amount| {
                Field::Value(Cost {
                    amount,
                    currency: "USD".into(),
                })
            }),
        },
    );
}

fn footer(state: &State) -> String {
    rows(state, 100, 12).pop().unwrap()
}

// Scenario: subagents > Use data of a child session > Cost of a child
#[test]
fn the_footer_of_a_child_view_shows_the_cost_of_the_child_only() {
    let mut state = state_with(&["cost"]);
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    usage(&mut state, "s1", 1000, 10_000, Some(1.0));
    usage(&mut state, "c1", 1000, 10_000, Some(0.25));
    assert!(footer(&state).ends_with("$1.00"), "{:?}", footer(&state));

    open_list_and_enter(&mut state);

    assert!(footer(&state).ends_with("$0.25"), "{:?}", footer(&state));
}

fn model_option(name: &str) -> ConfigOption {
    ConfigOption {
        id: "model".into(),
        name: "Model".into(),
        description: None,
        category: Some("model".into()),
        value: ConfigValue::Select {
            current: name.to_lowercase(),
            values: vec![SelectValue {
                id: name.to_lowercase(),
                name: name.into(),
                description: None,
                group: None,
            }],
        },
    }
}

// Scenario: status-line > Session on screen > Child view
#[test]
fn the_footer_of_a_child_view_shows_the_model_and_the_context_of_the_child() {
    let mut state = state_with(&["model", "context"]);
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    update(
        &mut state,
        "s1",
        SessionUpdate::ConfigOptions(vec![model_option("Opus")]),
    );
    update(
        &mut state,
        "c1",
        SessionUpdate::ConfigOptions(vec![model_option("Haiku")]),
    );
    usage(&mut state, "s1", 4000, 10_000, None);
    usage(&mut state, "c1", 1000, 10_000, None);
    let row = footer(&state);
    assert!(row.contains("Opus") && row.contains("ctx 40%"), "{row:?}");

    open_list_and_enter(&mut state);

    let row = footer(&state);
    assert!(row.contains("Haiku") && row.ends_with("ctx 10%"), "{row:?}");
    assert!(!row.contains("Opus") && !row.contains("ctx 40%"), "{row:?}");
}

// Scenario: subagents > Use data of a child session > Child with no cost
#[test]
fn a_child_with_no_cost_shows_the_context_and_no_cost() {
    let mut state = state_with(&["context", "cost"]);
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    usage(&mut state, "s1", 1000, 10_000, Some(1.0));
    usage(&mut state, "c1", 1000, 10_000, None);

    open_list_and_enter(&mut state);

    let row = footer(&state);
    assert!(row.trim_end().ends_with("ctx 10%"), "{row:?}");
    assert!(!row.contains('$'), "{row:?}");
}

// Scenario: subagents > Requests of a child session > Permission request of a child
#[test]
fn the_dialog_of_a_child_request_has_the_subagent_line_first() {
    use lott_core::model::{OptionKind, PendingRequest, PermissionOption, RequestKind};
    let mut state = state_with(&["agent"]);
    child(&mut state, "c1", "Explore", ReportedState::Running);
    update(
        &mut state,
        "c1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: vec![PermissionOption {
                    id: "allow".into(),
                    name: "Allow".into(),
                    kind: OptionKind::AllowOnce,
                }],
                details: None,
            },
        }),
    );

    let screen = rows(&state, 60, 14);

    // The title row of the band comes first, then the subagent line.
    let title = screen.iter().position(|row| row.contains("Permission"));
    let heading = screen
        .iter()
        .position(|row| row.contains("Subagent Explore"));
    assert!(
        heading.is_some() && title.is_some() && title < heading,
        "{screen:#?}"
    );
    assert!(screen.iter().any(|row| row.contains("y  Allow")));
}

// Requirement "Transcript actions in a child view": the viewer draws the items of the child. The spec has no scenario for it.
#[test]
fn the_viewer_in_a_child_view_draws_the_items_of_the_child() {
    use lott_core::model::{ContentBlock, MessageKind};
    let mut state = state_with(&[]);
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    for (id, text) in [("s1", "Parent text"), ("c1", "Child text")] {
        update(
            &mut state,
            id,
            SessionUpdate::MessageChunk {
                kind: MessageKind::Agent,
                id: None,
                block: ContentBlock::Text(text.into()),
            },
        );
    }
    state.update(Event::Run(
        lott_core::action::action("subagent.view").unwrap(),
    ));
    press(&mut state, "enter");

    press(&mut state, "f3");

    let screen = rows(&state, 60, 12).join("\n");
    assert!(screen.contains("Child text"), "{screen}");
    assert!(!screen.contains("Parent text"), "{screen}");
}

// ---- The Subagent item ----

use lott_core::model::{
    TerminalUpdate, ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use std::time::{Duration, Instant};

/// The rows of the transcript at `now`, on a screen of 60 columns.
fn items_at(state: &State, now: Instant) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(60, 16)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let area = lott_tui::regions(state, buffer.area).transcript;
    (area.y..area.bottom())
        .map(|y| {
            (area.x..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

fn announce_at(state: &mut State, edit: impl FnOnce(&mut SubagentUpdate), at: Instant) {
    let mut update = SubagentUpdate {
        session: "c1".into(),
        title: Field::Value("Explore".into()),
        ..SubagentUpdate::default()
    };
    edit(&mut update);
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(SystemTime::UNIX_EPOCH),
            update: SessionUpdate::Subagent(Box::new(update)),
        })),
        at,
    );
}

fn child_is(reported: ReportedState) -> Field<ChildState> {
    Field::Value(ChildState {
        state: reported,
        stop_reason: None,
    })
}

/// The text of a row from column 4, and its fact at the right edge.
fn text_and_fact(row: &str) -> (String, String) {
    let text: String = row.chars().skip(4).collect();
    match text.rsplit_once("  ") {
        Some((text, fact)) => (text.trim_end().to_owned(), fact.trim().to_owned()),
        None => (text.trim_end().to_owned(), String::new()),
    }
}

// Scenario: subagents > Act row of a subagent > Child that runs a command
#[test]
fn child_that_runs_a_command() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Running),
        base,
    );
    update(
        &mut state,
        "c1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("Run".into()),
            kind: Field::Value(ToolKind::Execute),
            status: Field::Value(ToolStatus::InProgress),
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..ToolCallUpdate::default()
        })),
    );
    update(
        &mut state,
        "c1",
        SessionUpdate::Terminal(TerminalUpdate {
            id: "term1".into(),
            command: Field::Value("cargo test".into()),
            ..TerminalUpdate::default()
        }),
    );
    let rows = items_at(&state, base);
    assert_eq!(rows[1], "    Running cargo test");
    // The act row is dim.
    let mut terminal = Terminal::new(TestBackend::new(60, 16)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(&state, frame, base))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    assert!(
        buffer[(4, 1)]
            .modifier
            .contains(ratatui::style::Modifier::DIM)
            || buffer[(4, 1)].fg != buffer[(4, 0)].fg,
        "the act row is dim"
    );
}

// Scenario: subagents > Act row of a subagent > Child that waits for the user
#[test]
fn child_that_waits_for_the_user() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::RequiresAction),
        base,
    );
    assert_eq!(items_at(&state, base)[1], "    Waiting for you");
}

// Scenario: subagents > Act row of a subagent > Child with an unknown state
#[test]
fn child_with_an_unknown_state() {
    let mut state = state_with(&["agent"]);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            title: Field::Value("Explore".into()),
            ..SubagentUpdate::default()
        })),
    })));
    let rows = items_at(&state, Instant::now());
    assert_eq!(rows.len(), 1, "no act row: {rows:?}");
}

// Scenario: subagents > Act row of a subagent > Child that ended
#[test]
fn child_that_ended() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| {
            u.description = Field::Value("Reads the parser".into());
            u.state = child_is(ReportedState::Running);
        },
        base,
    );
    for n in 0..9 {
        update(
            &mut state,
            "c1",
            SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from(format!("t{n}").as_str()),
                title: Field::Value("Read".into()),
                kind: Field::Value(ToolKind::Read),
                status: Field::Value(ToolStatus::Completed),
                ..ToolCallUpdate::default()
            })),
        );
    }
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Idle),
        base,
    );
    let rows = items_at(&state, base);
    assert_eq!(rows.len(), 1, "no act row: {rows:?}");
    assert_eq!(
        text_and_fact(&rows[0]).0,
        "Explore · Reads the parser · 9 tool calls"
    );
}

// Scenario: subagents > Duration of a subagent > Ended child
#[test]
fn ended_child() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Running),
        base,
    );
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Idle),
        base + Duration::from_secs(62),
    );
    let rows = items_at(&state, base + Duration::from_secs(70));
    assert_eq!(text_and_fact(&rows[0]).1, "○ 1m 02s");
}

// Scenario: subagents > Duration of a subagent > Running child
#[test]
fn running_child() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Running),
        base,
    );
    let rows = items_at(&state, base + Duration::from_secs(5));
    assert_eq!(text_and_fact(&rows[0]).1, "● 5s");
}

// Scenario: subagents > Duration of a subagent > Child after the agent exits
#[test]
fn child_after_the_agent_exits() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Running),
        base,
    );
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Unknown),
        base + Duration::from_secs(5),
    );
    let rows = items_at(&state, base + Duration::from_secs(6));
    assert_eq!(text_and_fact(&rows[0]).1, "?");
}

// Scenario: subagents > Subagent item > Child with no description
#[test]
fn child_with_no_description() {
    let mut state = state_with(&["agent"]);
    let base = Instant::now();
    announce_at(
        &mut state,
        |u| u.state = child_is(ReportedState::Running),
        base,
    );
    let rows = items_at(&state, base);
    assert_eq!(text_and_fact(&rows[0]), ("Explore".into(), "●".into()));
    assert!(rows[0].starts_with(" ◈  Explore"), "{rows:?}");
}
