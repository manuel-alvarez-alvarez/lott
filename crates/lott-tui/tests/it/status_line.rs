//! The view rules of the `status-line` capability, on a backend in memory.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::model::{
    ConfigOption, ConfigValue, ContextUse, Cost, Field, PendingRequest, ReportedState, RequestKind,
    SelectValue, SessionEvent, SessionUpdate, StateReport, SubagentUpdate, TokenUse,
};
use lott_core::settings::Colors;
use lott_core::{AgentEvent, Event, Key, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn rows(state: &State, columns: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, 24)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(usize::from(columns))
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect()
}

/// The last row of the screen, with no trailing spaces.
fn footer(state: &State, columns: u16) -> String {
    rows(state, columns).pop().unwrap().trim_end().to_owned()
}

fn state_with(items: &[&str]) -> State {
    let mut settings = Settings::default();
    settings.footer.items = items.iter().map(|item| (*item).to_owned()).collect();
    State::new(settings, Vec::new())
}

fn connect(state: &mut State) {
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
}

fn open(state: &mut State, id: &str, cwd: &str) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from(cwd),
        additional_directories: Vec::new(),
    })));
}

fn update(state: &mut State, id: &str, update: SessionUpdate) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: id.into(),
        time: None,
        update,
    })));
}

fn select(id: &str, name: &str, category: &str, current: &str, value: &str) -> ConfigOption {
    ConfigOption {
        id: id.into(),
        name: name.into(),
        description: None,
        category: Some(category.into()),
        value: ConfigValue::Select {
            current: current.into(),
            values: vec![SelectValue {
                id: current.into(),
                name: value.into(),
                description: None,
                group: None,
            }],
        },
    }
}

fn set_options(state: &mut State, id: &str, options: Vec<ConfigOption>) {
    update(state, id, SessionUpdate::ConfigOptions(options));
}

fn usage(state: &mut State, id: &str, used: u64, size: u64) {
    update(
        state,
        id,
        SessionUpdate::Usage {
            context: Field::Value(ContextUse { used, size }),
            cost: Field::Keep,
        },
    );
}

fn cost(state: &mut State, id: &str, amount: f64, currency: &str) {
    update(
        state,
        id,
        SessionUpdate::Usage {
            context: Field::Keep,
            cost: Field::Value(Cost {
                amount,
                currency: currency.into(),
            }),
        },
    );
}

fn report(state: &mut State, id: &str, reported: ReportedState) {
    update(
        state,
        id,
        SessionUpdate::State(StateReport {
            state: reported,
            stop_reason: None,
            background: None,
        }),
    );
}

fn handshake(state: &mut State, protocol: u8) {
    state.update(Event::Agent(AgentEvent::Handshake(
        lott_core::HandshakeInfo {
            protocol,
            name: None,
            title: None,
            version: None,
        },
    )));
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
}

/// A connected state with one session with the mode `Plan` and the model `Opus`.
fn plan_opus(items: &[&str]) -> State {
    let mut state = state_with(items);
    connect(&mut state);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![
            select("mode", "Mode", "mode", "plan", "Plan"),
            select("model", "Model", "model", "opus", "Opus"),
        ],
    );
    state
}

const ALL: [&str; 7] = [
    "agent",
    "mode",
    "model",
    "thought_level",
    "context",
    "cost",
    "sessions",
];

const HINTS: &str = " Enter send  ? keys  / commands";

/// The last row ends with `text`, with no trailing spaces.
fn ends_with(state: &State, columns: u16, text: &str) {
    let row = footer(state, columns);
    assert!(row.ends_with(text), "{row:?} does not end with {text:?}");
}

fn tokens(input: u64, output: u64) -> SessionUpdate {
    SessionUpdate::TurnUsage(TokenUse {
        input: Some(input),
        output: Some(output),
        total: input + output,
        thought: None,
        cached_read: None,
        cached_write: None,
    })
}

fn finish_turn(state: &mut State, id: &str) {
    report(state, id, ReportedState::Running);
    report(state, id, ReportedState::Idle);
}

/// Three live sessions and a state for the narrow screen scenarios.
fn narrow_state() -> State {
    let mut state = state_with(&[
        "agent",
        "mode",
        "model",
        "thought_level",
        "context",
        "cost",
        "sessions",
    ]);
    connect(&mut state);
    open(&mut state, "s1", "/work/app");
    open(&mut state, "s2", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![
            select("mode", "Mode", "mode", "plan", "Plan"),
            select("model", "Model", "model", "opus", "Opus"),
            select("thought", "Thought", "thought_level", "high", "high"),
        ],
    );
    usage(&mut state, "s1", 50_000, 200_000);
    cost(&mut state, "s1", 0.416, "USD");
    state
}

// Scenario: status-line > Footer row > Default footer
#[test]
fn the_default_footer_shows_the_hints_and_the_items() {
    // The default items: the agent name is not one of them.
    let items = Settings::default().footer.items;
    let items: Vec<&str> = items.iter().map(String::as_str).collect();
    let state = plan_opus(&items);

    let row = footer(&state, 100);

    assert!(row.starts_with(HINTS), "{row:?}");
    assert!(row.ends_with("Plan · Opus"), "{row:?}");
    assert!(!row.contains("Fake Agent"), "{row:?}");
}

// Scenario: status-line > Footer row > Order from the setting
#[test]
fn the_items_follow_the_order_of_the_setting() {
    let state = plan_opus(&["model", "agent"]);

    let row = footer(&state, 100);

    assert!(row.ends_with("Opus · Fake Agent"), "{row:?}");
    assert!(!row.contains("Plan"), "{row:?}");
}

// Scenario: status-line > Footer row > Footer under an overlay
#[test]
fn the_footer_still_shows_the_items_under_an_overlay() {
    let mut state = plan_opus(&ALL);
    state.update(Event::Run(
        lott_core::action::action("session.list").unwrap(),
    ));

    ends_with(&state, 100, "Fake Agent · Plan · Opus");
}

// Scenario: status-line > Footer items > Directory and protocol
#[test]
fn the_cwd_and_protocol_items_show_the_directory_name_and_the_version() {
    let mut state = plan_opus(&["cwd", "protocol"]);
    handshake(&mut state, 1);

    ends_with(&state, 100, "app · ACP v1");
}

// Scenario: status-line > Footer items > Footer item table
#[test]
fn each_item_shows_its_content_and_is_absent_without_its_data() {
    let mut state = state_with(&[
        "agent",
        "mode",
        "model",
        "thought_level",
        "context",
        "cost",
        "sessions",
        "tokens",
        "cwd",
        "session",
        "protocol",
    ]);
    // No handshake and no session: the footer shows no item.
    assert_eq!(footer(&state, 160), HINTS);

    connect(&mut state);
    handshake(&mut state, 1);
    ends_with(&state, 160, "Fake Agent · ACP v1");

    open(&mut state, "s1", "/work/app");
    open(&mut state, "s2", "/work/other");
    set_options(
        &mut state,
        "s1",
        vec![
            select("mode", "Mode", "mode", "plan", "Plan"),
            select("model", "Model", "model", "opus", "Opus"),
            select("thought", "Thought", "thought_level", "high", "high"),
        ],
    );
    usage(&mut state, "s1", 50_000, 200_000);
    cost(&mut state, "s1", 0.416, "USD");
    update(
        &mut state,
        "s1",
        SessionUpdate::Info {
            title: Field::Value("Fix".into()),
            updated_at: Field::Keep,
        },
    );
    finish_turn(&mut state, "s1");
    update(&mut state, "s1", tokens(12_345, 950));

    ends_with(
        &state,
        160,
        "Fake Agent · Plan · Opus · high · ctx 25% · $0.42 · 2 sessions · 12.3k in / 950 out · app · Fix · ACP v1",
    );
}

// Scenario: status-line > Item names that are not valid > Unknown item
#[test]
fn an_unknown_item_is_skipped_with_a_warning_note() {
    let mut state = plan_opus(&["mode", "weather"]);
    ends_with(&state, 100, "Plan");

    // The note shows on the start view, before a session is on screen.
    let mut settings = Settings::default();
    settings.footer.items = vec!["mode".into(), "weather".into()];
    state = State::new(settings, Vec::new());
    let screen = rows(&state, 100).join("\n");
    // The mark is in column 1 and the text starts in column 4.
    let row = rows(&state, 100)
        .into_iter()
        .find(|row| row.contains("footer.items: unknown item weather"))
        .expect("the first screen shows the note");
    assert!(
        row.starts_with(" !  footer.items: unknown item weather"),
        "{row:?}"
    );
    assert!(!screen.contains("Warning:"), "{screen}");
}

// Scenario: status-line > Item names that are not valid > Name two times
#[test]
fn a_name_that_the_list_has_two_times_shows_one_time() {
    let state = plan_opus(&["mode", "model", "mode"]);

    ends_with(&state, 100, "Plan · Opus");
    assert!(!footer(&state, 100).contains("Plan · Opus · Plan"));
}

// Scenario: status-line > Option items > Select option
#[test]
fn a_select_option_shows_the_name_of_its_current_value() {
    let mut state = state_with(&["mode"]);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![select(
            "mode",
            "Mode",
            "mode",
            "acceptEdits",
            "Accept edits",
        )],
    );

    ends_with(&state, 100, "Accept edits");
}

// Scenario: status-line > Option items > Boolean option
#[test]
fn a_boolean_option_shows_its_name_and_on_or_off() {
    let mut state = state_with(&["thought_level"]);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![ConfigOption {
            id: "thinking".into(),
            name: "Thinking".into(),
            description: None,
            category: Some("thought_level".into()),
            value: ConfigValue::Boolean(true),
        }],
    );

    ends_with(&state, 100, "Thinking: on");
}

// Scenario: status-line > Option items > Agent with no model option
#[test]
fn no_model_option_means_no_model_item_and_no_separator() {
    let mut state = state_with(&["agent", "model", "mode"]);
    connect(&mut state);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![select("mode", "Mode", "mode", "plan", "Plan")],
    );

    ends_with(&state, 100, "Fake Agent · Plan");
}

fn context_row(used: u64, size: u64) -> String {
    let mut state = state_with(&["context"]);
    open(&mut state, "s1", "/work/app");
    usage(&mut state, "s1", used, size);
    footer(&state, 100)
}

// Scenario: status-line > Context item > Context use
#[test]
fn the_context_item_shows_the_use_as_a_percent() {
    assert!(context_row(50_000, 200_000).ends_with("ctx 25%"));
}

// Scenario: status-line > Context item > Round down
#[test]
fn the_context_percent_rounds_down() {
    assert!(context_row(159_999, 200_000).ends_with("ctx 79%"));
}

// Scenario: status-line > Context item > Size of zero
#[test]
fn a_context_size_of_zero_hides_the_item() {
    assert!(!context_row(500, 0).contains("ctx"));
}

// Scenario: status-line > Context item > New update replaces the values
#[test]
fn a_new_usage_update_replaces_the_context_values() {
    let mut state = state_with(&["context"]);
    open(&mut state, "s1", "/work/app");
    usage(&mut state, "s1", 50_000, 200_000);
    ends_with(&state, 100, "ctx 25%");

    usage(&mut state, "s1", 20_000, 200_000);

    ends_with(&state, 100, "ctx 10%");
}

// Scenario: status-line > Context warning > Warning table
#[test]
fn the_context_item_warns_at_80_and_95_percent() {
    let table = [
        (79, "ctx 79%", None),
        (80, "ctx 80% !", Some(ratatui::style::Color::Yellow)),
        (94, "ctx 94% !", Some(ratatui::style::Color::Yellow)),
        (95, "ctx 95% !!", Some(ratatui::style::Color::Red)),
        (104, "ctx 104% !!", Some(ratatui::style::Color::Red)),
    ];
    for (percent, text, colour) in table {
        let mut state = state_with(&["context"]);
        open(&mut state, "s1", "/work/app");
        usage(&mut state, "s1", percent * 10, 1000);

        let mut terminal = Terminal::new(TestBackend::new(100, 12)).unwrap();
        terminal
            .draw(|frame| lott_tui::view(&state, frame))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let row: String = (0..100).map(|x| buffer[(x, 11)].symbol()).collect();
        assert!(row.trim_end().ends_with(text), "{percent}: {row:?}");
        let first = row.find("ctx").unwrap();
        let cell = &buffer[(u16::try_from(first).unwrap(), 11)];
        assert_eq!(
            Some(cell.fg).filter(|fg| *fg != ratatui::style::Color::Reset),
            colour,
            "{percent}"
        );
    }
}

// Scenario: status-line > Context warning > No colour
#[test]
fn the_context_marks_show_with_no_colour() {
    let mut settings = Settings::default();
    settings.footer.items = vec!["context".into()];
    settings.ui.colors = Colors::None;
    let mut state = State::new(settings, Vec::new());
    open(&mut state, "s1", "/work/app");
    usage(&mut state, "s1", 85, 100);

    ends_with(&state, 100, "ctx 85% !");
    let mut terminal = Terminal::new(TestBackend::new(100, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(&state, frame))
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert!((0..100).all(|x| buffer[(x, 11)].fg == ratatui::style::Color::Reset));
}

fn cost_row(amount: f64, currency: &str) -> String {
    let mut state = state_with(&["cost"]);
    open(&mut state, "s1", "/work/app");
    cost(&mut state, "s1", amount, currency);
    footer(&state, 100)
}

// Scenario: status-line > Cost item > Cost in dollars
#[test]
fn the_cost_in_dollars_shows_a_dollar_sign_and_two_decimals() {
    assert!(cost_row(0.416, "USD").ends_with("$0.42"));
}

// Scenario: status-line > Cost item > Other currency
#[test]
fn the_cost_in_another_currency_shows_the_currency_text() {
    assert!(cost_row(12.0, "credits").ends_with("12.00 credits"));
}

// Scenario: status-line > Cost item > Update with no cost
#[test]
fn an_update_with_no_cost_keeps_the_last_cost() {
    let mut state = state_with(&["cost"]);
    open(&mut state, "s1", "/work/app");
    cost(&mut state, "s1", 0.416, "USD");

    usage(&mut state, "s1", 100, 1000);

    ends_with(&state, 100, "$0.42");
}

// Scenario: status-line > Cost item > Agent reports no cost
#[test]
fn no_cost_report_means_no_cost_item() {
    let mut state = state_with(&["cost"]);
    open(&mut state, "s1", "/work/app");
    usage(&mut state, "s1", 100, 1000);

    assert!(!footer(&state, 100).contains('$'));
}

// Scenario: status-line > Sessions item > One live session
#[test]
fn one_live_session_shows_no_sessions_item() {
    let mut state = state_with(&["sessions"]);
    open(&mut state, "s1", "/work/app");

    assert!(!footer(&state, 100).contains("sessions"));
}

// Scenario: status-line > Sessions item > Three live sessions
#[test]
fn three_live_sessions_show_the_count() {
    let mut state = state_with(&["sessions"]);
    for id in ["s1", "s2", "s3"] {
        open(&mut state, id, "/work/app");
    }

    ends_with(&state, 100, "3 sessions");
}

// Scenario: status-line > Sessions item > One session waits
#[test]
fn a_waiting_session_adds_the_wait_count() {
    let mut state = state_with(&["sessions"]);
    for id in ["s1", "s2", "s3"] {
        open(&mut state, id, "/work/app");
    }

    update(
        &mut state,
        "s2",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    );

    ends_with(&state, 100, "3 sessions, 1 wait");
}

// Scenario: status-line > Tokens item > Token use of the last turn
#[test]
fn the_tokens_item_shows_the_use_of_the_last_turn() {
    let mut state = state_with(&["tokens"]);
    open(&mut state, "s1", "/work/app");
    finish_turn(&mut state, "s1");

    update(&mut state, "s1", tokens(12_345, 950));

    ends_with(&state, 100, "12.3k in / 950 out");
}

// Scenario: status-line > Tokens item > Token use of the last turn
#[test]
fn a_turn_with_no_usage_keeps_the_last_reported_tokens() {
    let mut state = state_with(&["tokens"]);
    open(&mut state, "s1", "/work/app");
    finish_turn(&mut state, "s1");
    update(&mut state, "s1", tokens(12_345, 950));

    finish_turn(&mut state, "s1");

    ends_with(&state, 100, "12.3k in / 950 out");
}

// Scenario: status-line > Tokens item > Agent reports no token use
#[test]
fn no_token_report_means_no_tokens_item() {
    let mut state = state_with(&["tokens"]);
    open(&mut state, "s1", "/work/app");
    finish_turn(&mut state, "s1");

    assert!(!footer(&state, 100).contains(" in / "));
}

// Scenario: status-line > Narrow screen > Items leave at 80 columns
#[test]
fn items_leave_from_the_end_at_80_columns() {
    let state = narrow_state();

    let row = footer(&state, 80);

    assert!(
        row.ends_with("Fake Agent · Plan · Opus · high · ctx 25%"),
        "{row:?}"
    );
    assert!(
        !row.contains("$0.42") && !row.contains("2 sessions"),
        "{row:?}"
    );
}

// Scenario: status-line > Narrow screen > Mode stays at 40 columns
#[test]
fn the_mode_stays_at_40_columns() {
    let state = narrow_state();

    assert_eq!(footer(&state, 40), format!("{HINTS}    Plan"));
}

// Scenario: status-line > Narrow screen > Hints leave for a long mode name
#[test]
fn hints_leave_for_a_long_mode_name() {
    let mut state = state_with(&["mode"]);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![select(
            "mode",
            "Mode",
            "mode",
            "bypass",
            "Bypass permissions",
        )],
    );

    assert_eq!(
        footer(&state, 40),
        " Enter send  ? keys  Bypass permissions"
    );
}

// Scenario: status-line > Footer message on a narrow screen > Long message at 40 columns
#[test]
fn a_long_message_is_cut_and_the_mode_stays() {
    let mut state = state_with(&["mode"]);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![select("mode", "Mode", "mode", "plan", "Plan")],
    );
    state.set_footer_message("The agent does not let you stop this subagent");

    assert_eq!(
        footer(&state, 40),
        " The agent does not let you stop…  Plan"
    );
}

// Scenario: status-line > Hints > Busy session
#[test]
fn a_busy_session_shows_the_queue_and_send_now_hints() {
    let mut state = state_with(&[]);
    open(&mut state, "s1", "/work/app");
    report(&mut state, "s1", ReportedState::Running);

    assert_eq!(
        footer(&state, 100),
        " Enter queue  Ctrl+X interrupt and send  Esc interrupt"
    );
}

// Scenario: status-line > Hints > Draft with text
#[test]
fn a_draft_with_text_shows_the_send_and_new_line_hints() {
    let mut state = state_with(&[]);
    open(&mut state, "s1", "/work/app");
    type_text(&mut state, "fix");

    assert_eq!(footer(&state, 100), " Enter send  Ctrl+J new line");
}

// Scenario: status-line > Hints > No session
#[test]
fn with_no_session_the_footer_shows_the_default_hints() {
    let state = state_with(&[]);

    assert_eq!(footer(&state, 100), HINTS);
}

// Scenario: status-line > Hints > Hint table
#[test]
fn the_hint_table_picks_the_first_true_row() {
    let mut state = state_with(&[]);
    open(&mut state, "s1", "/work/app");
    // Last row.
    assert_eq!(footer(&state, 100), HINTS);
    // The draft is not empty.
    type_text(&mut state, "fix");
    assert_eq!(footer(&state, 100), " Enter send  Ctrl+J new line");
    // Busy comes before the draft.
    report(&mut state, "s1", ReportedState::Running);
    assert_eq!(
        footer(&state, 100),
        " Enter queue  Ctrl+X interrupt and send  Esc interrupt"
    );
    // A sheet comes before busy and gives its own hints.
    state.update(Event::Run(
        lott_core::action::action("session.list").unwrap(),
    ));
    assert_eq!(
        footer(&state, 100),
        " Enter select  Up Down move  Esc close"
    );
    // The first `Ctrl+C` comes before all rows.
    let mut state = state_with(&[]);
    state.update(Event::Key(Key::ctrl('c')));
    assert_eq!(footer(&state, 100), " Ctrl+C again to quit");
}

fn keyed_state(entries: &[(&str, &str)]) -> State {
    let mut settings = Settings::default();
    settings.footer.items = Vec::new();
    for (context, line) in entries {
        let (action, keys) = line.split_once('=').unwrap();
        settings
            .keys
            .entry((*context).to_owned())
            .or_default()
            .insert(
                action.to_owned(),
                keys.split(',')
                    .filter(|k| !k.is_empty())
                    .map(str::to_owned)
                    .collect(),
            );
    }
    let mut state = State::new(settings, Vec::new());
    open(&mut state, "s1", "/work/app");
    type_text(&mut state, "fix");
    state
}

// Scenario: status-line > Keys in the hints > Changed key
#[test]
fn a_changed_key_shows_in_the_hint() {
    let state = keyed_state(&[("composer", "prompt.newline=alt+n")]);

    assert_eq!(footer(&state, 100), " Enter send  Alt+N new line");
}

// Scenario: status-line > Keys in the hints > Action with no key
#[test]
fn an_action_with_no_key_shows_no_hint() {
    let state = keyed_state(&[("composer", "prompt.newline=")]);

    assert_eq!(footer(&state, 100), " Enter send");
}

// Scenario: status-line > Keys in the hints > Last key of the list
#[test]
fn the_hint_names_the_last_key_of_the_list() {
    let state = keyed_state(&[]);

    let row = footer(&state, 100);

    assert!(row.contains("Ctrl+J"), "{row:?}");
    assert!(!row.contains("Shift+Enter"), "{row:?}");
}

// Scenario: status-line > Key names in the hints > Key name table
#[test]
fn key_names_have_an_upper_case_first_letter_in_each_part() {
    let table = [
        ("enter", "Enter"),
        ("esc", "Esc"),
        ("ctrl+j", "Ctrl+J"),
        ("shift+tab", "Shift+Tab"),
        ("alt+up", "Alt+Up"),
        ("ctrl+pagedown", "Ctrl+PageDown"),
        ("f2", "F2"),
        ("a", "a"),
        ("shift+g", "G"),
        ("[", "["),
    ];
    for (name, text) in table {
        assert_eq!(Key::parse(name).unwrap().hint_label(), text);
    }
}

// Scenario: status-line > Key names in the hints > Key in the status row
#[test]
fn the_status_row_names_the_last_key_of_the_interrupt() {
    let mut settings = Settings::default();
    let entries: lott_core::settings::KeyEntries = [(
        "app.interrupt".to_owned(),
        vec!["esc".to_owned(), "ctrl+g".to_owned()],
    )]
    .into_iter()
    .collect();
    settings.keys.insert("global".to_owned(), entries);
    let mut state = State::new(settings, Vec::new());
    connect(&mut state);
    open(&mut state, "s1", "/work/app");
    report(&mut state, "s1", ReportedState::Running);

    let screen = rows(&state, 80);
    assert!(
        screen.last().unwrap().contains("Ctrl+G interrupt"),
        "{screen:#?}"
    );
    assert!(
        screen[..screen.len() - 1]
            .iter()
            .all(|row| !row.contains("Ctrl+G")),
        "{screen:#?}"
    );
}

// Scenario: status-line > Session on screen > Change of the visible session
#[test]
fn the_mode_item_follows_the_visible_session() {
    let mut state = plan_opus(&["mode"]);
    open(&mut state, "s2", "/work/app");
    set_options(
        &mut state,
        "s2",
        vec![select("mode", "Mode", "mode", "default", "Default")],
    );
    // `s2` opened last, so it is visible. Show `s1` first.
    for _ in 0..2 {
        if state.visible().map(|s| s.id.0.as_str()) != Some("s1") {
            state.update(Event::Key(Key::parse("alt+.").unwrap()));
        }
    }
    assert_eq!(state.visible().map(|s| s.id.0.as_str()), Some("s1"));
    ends_with(&state, 100, "Plan");

    state.update(Event::Key(Key::parse("alt+.").unwrap()));

    assert_eq!(state.visible().map(|s| s.id.0.as_str()), Some("s2"));
    ends_with(&state, 100, "Default");
}

// Scenario: status-line > Footer message > Message goes after 5 seconds
#[test]
fn a_message_goes_after_five_seconds() {
    let mut state = state_with(&[]);
    let start = Instant::now();
    state.update_at(Event::Tick, start);
    state.set_footer_message("No session waits for you");
    assert_eq!(footer(&state, 100), " No session waits for you");

    state.update_at(Event::Tick, start + Duration::from_secs(4));
    assert_eq!(footer(&state, 100), " No session waits for you");
    state.update_at(Event::Tick, start + Duration::from_secs(5));

    assert_eq!(footer(&state, 100), HINTS);
}

// Scenario: status-line > Footer message > Message goes at the next key
#[test]
fn a_message_goes_at_the_next_key_and_the_key_keeps_its_effect() {
    let mut state = state_with(&[]);
    open(&mut state, "s1", "/work/app");
    state.set_footer_message("No session waits for you");

    type_text(&mut state, "a");

    assert!(!footer(&state, 100).contains("No session"));
    assert_eq!(state.draft(), "a");
}

// Scenario: status-line > Footer message > New message
#[test]
fn a_new_message_replaces_the_old_one_and_restarts_the_time() {
    let mut state = state_with(&[]);
    let start = Instant::now();
    state.update_at(Event::Tick, start);
    state.set_footer_message("Clear the draft first");
    state.update_at(Event::Tick, start + Duration::from_secs(4));
    state.set_footer_message("Highest thought level");

    state.update_at(Event::Tick, start + Duration::from_secs(8));

    assert_eq!(footer(&state, 100), " Highest thought level");
    state.update_at(Event::Tick, start + Duration::from_secs(9));
    assert_eq!(footer(&state, 100), HINTS);
}

// Scenario: status-line > Footer message > Message with a line break
#[test]
fn a_message_with_a_line_break_shows_on_one_row() {
    let mut state = state_with(&[]);

    state.set_footer_message("Error -32603: boom\nsee the log");

    assert_eq!(footer(&state, 100), " Error -32603: boom see the log");
}

// Scenario: status-line > Session on screen > No session
#[test]
fn with_no_session_the_footer_shows_only_the_agent() {
    let mut state = state_with(&["agent", "mode", "model", "context"]);
    connect(&mut state);
    state.update(Event::Agent(AgentEvent::Session(
        SessionEvent::SetupFailed {
            local: None,
            text: "boom".into(),
            login: false,
        },
    )));

    let rows = rows(&state, 100);

    assert!(rows.iter().any(|row| row.contains("Session failed")));
    let footer = rows.last().unwrap().trim_end();
    assert!(footer.ends_with("Fake Agent"), "{footer:?}");
    assert!(
        !footer.contains("Plan") && !footer.contains("ctx"),
        "{footer:?}"
    );
}

// Scenario: status-line > Long agent text > Long agent name
#[test]
fn a_long_agent_name_is_cut_at_20_columns() {
    let mut state = state_with(&["agent"]);
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Very Long Agent Name For Tests".into(),
    }));

    ends_with(&state, 100, "Very Long Agent Nam…");
}

// Scenario: status-line > Long agent text > Long model name
#[test]
fn a_long_value_name_is_cut_at_24_columns() {
    let mut state = state_with(&["model"]);
    open(&mut state, "s1", "/work/app");
    set_options(
        &mut state,
        "s1",
        vec![select(
            "model",
            "Model",
            "model",
            "long",
            "claude-opus-4-with-a-very-long-suffix",
        )],
    );

    ends_with(&state, 100, "claude-opus-4-with-a-ve…");
}

// Scenario: status-line > Values of one session only > Parent with a child
#[test]
fn the_footer_does_not_add_the_values_of_a_child_session() {
    let mut state = state_with(&["context", "cost"]);
    open(&mut state, "s1", "/work/app");
    usage(&mut state, "s1", 40, 100);
    cost(&mut state, "s1", 1.0, "USD");
    update(
        &mut state,
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            ..SubagentUpdate::default()
        })),
    );
    usage(&mut state, "c1", 10, 100);
    cost(&mut state, "c1", 0.25, "USD");

    ends_with(&state, 100, "ctx 40% · $1.00");
}

// Scenario: status-line > Values of one session only > Two live sessions
#[test]
fn the_footer_does_not_add_the_values_of_another_live_session() {
    let mut state = state_with(&["cost"]);
    open(&mut state, "s1", "/work/app");
    open(&mut state, "s2", "/work/app");
    cost(&mut state, "s1", 1.0, "USD");
    cost(&mut state, "s2", 2.0, "USD");

    ends_with(&state, 100, "$1.00");
}

// Scenario: configuration > Settings > Defaults of the look
#[test]
fn an_empty_configuration_on_a_truecolor_terminal_has_the_defaults_of_the_look() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.set_theme_files(Vec::new());
    state.set_colour_environment(lott_core::look::ColourEnvironment {
        colorterm: Some("truecolor".into()),
        ..lott_core::look::ColourEnvironment::default()
    });
    connect(&mut state);
    open(&mut state, "s1", "/work/app");

    assert_eq!(state.theme().name(), "terminal");
    assert_eq!(state.settings().ui.icons, lott_core::settings::Icons::Auto);
    assert_eq!(
        state.settings().transcript.thoughts,
        lott_core::settings::Thoughts::Folded
    );
    let row = footer(&state, 100);
    assert!(!row.contains("Fake Agent"), "{row:?}");
}
