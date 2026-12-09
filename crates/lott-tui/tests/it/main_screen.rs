//! The view rules of the main screen under the selected identity: the first
//! screen, the live area, the composer, the popups and the footer, on a
//! backend in memory.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    ConfigOption, ConfigValue, EntryStatus, Item, Message, MessageKind, Plan, PlanEntry, Priority,
    ReportedState, SelectValue, SessionEvent, SessionUpdate, StateReport, StopReason,
};
use lott_core::settings::{Background, Colors, KeyEntries};
use lott_core::{AgentEvent, Event, HandshakeInfo, Key, KeyCode, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;

use crate::rgb_theme;

fn draw_at(state: &State, columns: u16, rows: u16, now: Instant) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    terminal
}

fn draw(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    draw_at(state, columns, rows, Instant::now())
}

fn row(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

fn rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height).map(|y| row(buffer, y)).collect()
}

/// The cell of column `x` on the row of `y`, as text.
fn at(buffer: &Buffer, x: u16, y: u16) -> String {
    buffer[(x, y)].symbol().to_owned()
}

fn session(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn update(update: SessionUpdate) -> Event {
    session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn connect(state: &mut State, name: &str) {
    state.update(Event::Agent(AgentEvent::Connected { name: name.into() }));
}

fn open(state: &mut State, cwd: &str) {
    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from(cwd),
        additional_directories: Vec::new(),
    }));
}

fn report(state: &mut State, reported: ReportedState, stop: Option<StopReason>, at: Instant) {
    state.update_at(
        update(SessionUpdate::State(StateReport {
            state: reported,
            stop_reason: stop,
            background: None,
        })),
        at,
    );
}

fn mode_option(current: &str) -> SessionUpdate {
    let value = |name: &str| SelectValue {
        id: name.into(),
        name: name.into(),
        description: None,
        group: None,
    };
    SessionUpdate::ConfigOptions(vec![ConfigOption {
        id: "mode".into(),
        name: "Mode".into(),
        description: None,
        category: Some("mode".into()),
        value: ConfigValue::Select {
            current: current.into(),
            values: vec![value("Default"), value("Plan")],
        },
    }])
}

fn keyed(context: &str, entries: &[(&str, &[&str])]) -> Settings {
    let mut settings = Settings::default();
    let map: KeyEntries = entries
        .iter()
        .map(|(id, keys)| {
            (
                (*id).to_owned(),
                keys.iter().map(|k| (*k).to_owned()).collect(),
            )
        })
        .collect();
    settings.keys = BTreeMap::from([(context.to_owned(), map)]);
    settings
}

/// The settings of the custom theme `rgb` at the depth `truecolor`.
fn rgb_settings() -> Settings {
    let mut settings = Settings::default();
    settings.ui.theme = Some(rgb_theme::NAME.into());
    settings.ui.background = Background::Dark;
    settings.ui.colors = Colors::TrueColor;
    settings.ui.animations = false;
    settings
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn handshake(state: &mut State, protocol: u8) {
    state.update(Event::Agent(AgentEvent::Handshake(HandshakeInfo {
        protocol,
        name: None,
        title: None,
        version: None,
    })));
}

fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// A connected state of the agent `Claude Code` with an empty session.
fn claude(settings: Settings) -> State {
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/home/ana/work/app"));
    state.set_home(Some(PathBuf::from("/home/ana")));
    connect(&mut state, "Claude Code");
    open(&mut state, "/home/ana/work/app");
    state
}

// Scenario: app-shell > First screen > First screen at 80 by 24
#[test]
fn the_first_screen_has_a_quarter_of_empty_rows_and_the_title_row() {
    let state = claude(Settings::default());

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();

    // The transcript has 21 rows: 5 empty rows come first.
    for y in 0..5 {
        assert_eq!(row(buffer, y).trim(), "", "row {y}");
    }
    let title = row(buffer, 5);
    assert_eq!(at(buffer, 1, 5), "◇");
    assert!(
        title[title.char_indices().nth(4).unwrap().0..].starts_with("lott 0.1.0"),
        "{title:?}"
    );
    assert!(title.contains("Claude Code"), "{title:?}");
}

// Scenario: app-shell > Content of the first screen > First screen table
#[test]
fn the_first_screen_shows_the_title_the_welcome_text_and_the_hint_row() {
    let mut state = claude(Settings::default());
    state.update(update(mode_option("Default")));

    let terminal = draw(&state, 120, 24);
    let rows: Vec<String> = rows(terminal.backend().buffer())
        .into_iter()
        .map(|row| row.chars().skip(4).collect::<String>().trim().to_owned())
        .collect();

    let title = format!(
        "lott {}  ·  Claude Code  ·  ~/work/app",
        env!("CARGO_PKG_VERSION")
    );
    let welcome = "Write a request. The conversation comes first; select an item with F3 to see all its detail.";
    let hints = "? keys   Ctrl+P commands   @ files   ! shell   Shift+Tab mode";
    let find = |text: &str| {
        rows.iter()
            .position(|row| row == text)
            .unwrap_or_else(|| panic!("no row {text:?} in {rows:#?}"))
    };
    let (t, w, h) = (find(&title), find(welcome), find(hints));
    assert!(t < w && w < h);
    // One empty row between two parts.
    assert_eq!(rows[t + 1], "");
    assert_eq!(rows[w + 1], "");
}

// Scenario: app-shell > Content of the first screen > Changed key on the first screen
#[test]
fn the_first_screen_names_the_keys_of_the_key_map() {
    let mut settings = keyed(
        "global",
        &[("transcript.view", &["f9"]), ("app.palette", &["ctrl+k"])],
    );
    settings.shell.enabled = true;
    let state = claude(settings);

    let terminal = draw(&state, 120, 24);
    let text = rows(terminal.backend().buffer()).join("\n");

    assert!(text.contains("select an item with F9"), "{text}");
    assert!(text.contains("Ctrl+K commands"), "{text}");
    assert!(!text.contains("Ctrl+P"), "{text}");
}

// Scenario: app-shell > Content of the first screen > First screen with shell commands turned off
#[test]
fn the_hint_row_has_no_shell_hint_and_no_mode_hint_without_them() {
    let mut settings = Settings::default();
    settings.shell.enabled = false;
    let state = claude(settings);

    let terminal = draw(&state, 120, 24);
    let rows: Vec<String> = rows(terminal.backend().buffer())
        .into_iter()
        .map(|row| row.trim().to_owned())
        .collect();

    assert!(
        rows.iter()
            .any(|row| row == "? keys   Ctrl+P commands   @ files"),
        "{rows:#?}"
    );
}

// Scenario: app-shell > Look of the live area > Live area of a busy turn
#[test]
fn the_busy_live_area_has_the_spinner_in_column_1_and_a_plan_row_with_two_roles() {
    let base = Instant::now();
    let mut settings = rgb_settings();
    settings.ui.animations = true;
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    open(&mut state, "/work");
    report(&mut state, ReportedState::Running, None, base);
    state.update_at(
        update(SessionUpdate::Plan {
            id: "default".into(),
            plan: Plan::Items(vec![
                PlanEntry {
                    content: "Write".into(),
                    priority: Priority::Medium,
                    status: EntryStatus::Completed,
                },
                PlanEntry {
                    content: "Run the tests".into(),
                    priority: Priority::Medium,
                    status: EntryStatus::InProgress,
                },
            ]),
        }),
        base,
    );

    let terminal = draw_at(&state, 80, 24, base + Duration::from_secs(8));
    let buffer = terminal.backend().buffer();
    let all = rows(buffer);
    let status = all.iter().position(|r| r.contains("Working · 8s")).unwrap() as u16;
    let plan = all.iter().position(|r| r.contains("Plan")).unwrap() as u16;

    assert!("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".contains(&at(buffer, 1, status)));
    assert_eq!(
        row(buffer, status)
            .chars()
            .skip(4)
            .take(12)
            .collect::<String>(),
        "Working · 8s"
    );
    // `Plan` has the role `text` and the rest has the role `text_dim`.
    assert_eq!(buffer[(4, plan)].fg, rgb(0xe4e6e9));
    assert_eq!(
        buffer[(20, plan)].fg,
        rgb(0x90959d),
        "{:?}",
        row(buffer, plan)
    );
}

// Scenario: app-shell > Look of the live area > Paused queue in the live area
#[test]
fn the_paused_row_has_an_empty_gutter_and_the_queue_row_has_the_user_icon() {
    let base = Instant::now();
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    open(&mut state, "/work");
    report(&mut state, ReportedState::Running, None, base);
    type_text(&mut state, "a");
    state.update_at(Event::Key(Key::parse("enter").unwrap()), base);
    report(
        &mut state,
        ReportedState::Idle,
        Some(StopReason::Cancelled),
        base,
    );

    let terminal = draw_at(&state, 80, 24, base);
    let buffer = terminal.backend().buffer();
    let all = rows(buffer);
    let paused = all.iter().position(|r| r.contains("Queue paused")).unwrap() as u16;

    assert_eq!(
        row(buffer, paused).chars().take(4).collect::<String>(),
        "    "
    );
    assert_eq!(buffer[(4, paused)].fg, rgb(0xffb02e));
    assert_eq!(at(buffer, 1, paused + 1), "»");
    assert!(row(buffer, paused).trim_end().ends_with("Ctrl+X send"));
}

// Scenario: app-shell > Popups > Slash list
#[test]
fn the_slash_list_has_three_aligned_columns_and_the_selection_bar() {
    let mut state = State::default();
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");
    state.update(update(SessionUpdate::Commands(vec![
        lott_core::model::AdvertisedCommand {
            name: "web".into(),
            description: "Search the web".into(),
            hint: None,
            skill: false,
        },
    ])));
    type_text(&mut state, "/");

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    let rows = rows(buffer);
    let web = rows.iter().position(|r| r.contains("/web")).unwrap() as u16;

    assert_eq!(at(buffer, 0, web), "▌");
    assert!(row(buffer, web).contains("Search the web"));
    assert!(row(buffer, web).trim_end().ends_with("Fake Agent"));
    // The popup sits directly above the composer rule.
    assert!(rows[web as usize + 1..].iter().any(|r| r.starts_with('─')));
    let names: Vec<usize> = rows
        .iter()
        .filter(|r| r.starts_with('▌') || r.starts_with(' '))
        .filter(|r| r.chars().nth(4) == Some('/'))
        .map(|r| r.chars().take_while(|c| *c != '/').count())
        .collect();
    assert!(names.windows(2).all(|pair| pair[0] == pair[1]), "{names:?}");
}

// Scenario: composer > Border labels > Shell mode
#[test]
fn the_rule_starts_with_the_shell_label_in_shell_mode() {
    let mut state = State::default();
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");
    type_text(&mut state, "!");

    let terminal = draw(&state, 80, 24);
    let all = rows(terminal.backend().buffer());

    assert!(all.iter().any(|r| r.starts_with("── shell")), "{all:#?}");
}

// Scenario: composer > Border colour > Composer without the keys
#[test]
fn the_rule_has_the_border_colour_while_the_composer_has_no_keys() {
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");
    state.update(Event::Run(
        lott_core::action::action("session.list").unwrap(),
    ));

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();

    assert_eq!(buffer[(40, 20)].fg, rgb(0x90959d));
    assert_eq!(at(buffer, 40, 20), "─");
}

// Scenario: app-shell > Footer rule > Footer rule of an idle session
#[test]
fn the_footer_rule_fills_the_row_above_the_footer_in_the_focus_colour() {
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();

    assert_eq!(row(buffer, 22), "─".repeat(80));
    assert!((0..80).all(|x| buffer[(x, 22)].fg == rgb(0x3fd6a0)));
}

// Scenario: app-shell > Footer rule > Footer rule in shell mode
#[test]
fn the_footer_rule_has_the_shell_colour_in_shell_mode() {
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    open(&mut state, "/work");
    type_text(&mut state, "!");

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();

    assert_eq!(row(buffer, 22), "─".repeat(80));
    assert!((0..80).all(|x| buffer[(x, 22)].fg == rgb(0xc9b2f5)));
}

// Scenario: composer > Composer row > Composer row at 80 columns
#[test]
fn the_composer_row_has_the_user_icon_the_placeholder_and_the_send_icon() {
    let mut state = State::default();
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();

    assert_eq!(at(buffer, 1, 21), "»");
    assert_eq!(at(buffer, 78, 21), "⏎");
    let text: String = (4..76).map(|x| at(buffer, x, 21)).collect();
    assert!(text.starts_with("Message Fake Agent"), "{text:?}");
    // The text width is 72 columns: it ends 3 columns before the send icon.
    type_text(&mut state, &"x".repeat(100));
    let terminal = draw(&state, 80, 24);
    let rule = lott_tui::regions(&state, ratatui::layout::Rect::new(0, 0, 80, 24))
        .composer
        .y;
    let first = row(terminal.backend().buffer(), rule + 1);
    assert_eq!(first.chars().filter(|c| *c == 'x').count(), 72, "{first:?}");
    assert_eq!(first.chars().nth(75), Some('x'));
    assert_eq!(first.chars().nth(76), Some(' '));
}

// Scenario: composer > Composer row > Composer in ASCII
#[test]
fn the_composer_row_has_ascii_icons() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let mut state = State::new(settings, Vec::new());
    open(&mut state, "/work");

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();

    assert_eq!(at(buffer, 1, 21), ">");
    assert_eq!(at(buffer, 78, 21), "<");
}

// Scenario: status-line > Footer items > Protocol of a v2 agent
#[test]
fn the_protocol_item_names_the_version_of_the_handshake() {
    let mut settings = Settings::default();
    settings.footer.items = vec!["protocol".into()];
    let mut state = State::new(settings, Vec::new());
    connect(&mut state, "Fake Agent");
    handshake(&mut state, 2);

    let terminal = draw(&state, 100, 24);
    let footer = row(terminal.backend().buffer(), 23);

    assert!(footer.trim_end().ends_with("ACP v2"), "{footer:?}");
    assert!(!footer.contains("ACP v1"));
}

// Scenario: status-line > Footer items > Mode in its colour
#[test]
fn the_mode_item_has_the_role_mode_other_when_it_is_not_the_first_value() {
    let mut settings = rgb_settings();
    settings.footer.items = vec!["mode".into()];
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    open(&mut state, "/work");
    state.update(update(mode_option("Plan")));

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    let footer = row(buffer, 23);
    let column = footer.chars().position(|c| c == 'P').unwrap() as u16;

    assert!(footer.trim_end().ends_with("Plan"));
    assert_eq!(buffer[(column, 23)].fg, rgb(0xffb02e));
}

// Scenario: status-line > Hints > Transcript with a thought
#[test]
fn the_hints_name_select_and_thoughts_when_the_timeline_has_a_thought() {
    let mut state = State::default();
    open(&mut state, "/work");
    for (kind, id, text) in [
        (MessageKind::User, "u", "hi"),
        (MessageKind::Thought, "t", "hmm"),
        (MessageKind::Agent, "a", "ok"),
    ] {
        state.update(update(SessionUpdate::MessageChunk {
            kind,
            id: Some(id.into()),
            block: lott_core::model::ContentBlock::Text(text.into()),
        }));
    }
    let items = state.on_screen().unwrap().timeline.items().to_vec();
    assert!(items.iter().any(|item| matches!(
        item,
        Item::Message(Message {
            kind: MessageKind::Thought,
            ..
        })
    )));

    let terminal = draw(&state, 80, 24);
    let footer = row(terminal.backend().buffer(), 23);

    assert!(
        footer.starts_with(" Enter send  F3 select  Alt+T thoughts  ? keys"),
        "{footer:?}"
    );
}

// Scenario: status-line > Long agent text > Long mode name
#[test]
fn the_mode_item_cuts_a_long_name_to_24_columns() {
    let mut settings = Settings::default();
    settings.footer.items = vec!["mode".into()];
    let mut state = State::new(settings, Vec::new());
    open(&mut state, "/work");
    let long = "m".repeat(30);
    state.update(update(SessionUpdate::ConfigOptions(vec![ConfigOption {
        id: "mode".into(),
        name: "Mode".into(),
        description: None,
        category: Some("mode".into()),
        value: ConfigValue::Select {
            current: long.clone(),
            values: vec![
                SelectValue {
                    id: "d".into(),
                    name: "Default".into(),
                    description: None,
                    group: None,
                },
                SelectValue {
                    id: long.clone(),
                    name: long.clone(),
                    description: None,
                    group: None,
                },
            ],
        },
    }])));

    let terminal = draw(&state, 80, 24);
    let footer = row(terminal.backend().buffer(), 23);

    assert!(
        footer.trim_end().ends_with(&format!("{}…", "m".repeat(23))),
        "{footer:?}"
    );
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn the_rule_labels_join_with_an_ascii_separator_in_ascii() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let mut state = State::new(settings, Vec::new());
    open(&mut state, "/work");
    type_text(&mut state, "half");
    state.update(Event::Key(Key::parse("ctrl+s").unwrap()));
    type_text(&mut state, "!");

    let terminal = draw(&state, 80, 24);
    let all = rows(terminal.backend().buffer());

    assert!(
        all.iter().any(|r| r.starts_with("-- shell - stash -")),
        "{all:#?}"
    );
    assert!(all.iter().all(|r| !r.contains('·')), "{all:#?}");
}

// Scenario: composer > Border colour > Composer without the keys
#[test]
fn the_labels_of_the_rule_have_only_the_style_of_the_composer_role() {
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    open(&mut state, "/work");
    type_text(&mut state, "!");

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    let y = rows(buffer)
        .iter()
        .position(|r| r.starts_with("── shell"))
        .unwrap() as u16;

    // The role `shell` has the colour; no bold or dim comes from the title rule.
    assert_eq!(
        buffer[(4, y)].modifier,
        ratatui::style::Modifier::empty(),
        "{:?}",
        buffer[(4, y)]
    );
    assert_eq!(buffer[(4, y)].fg, buffer[(0, y)].fg);
}

// Scenario: status-line > Hints > Hint table
#[test]
fn the_footer_gives_no_hints_while_a_popup_is_open() {
    let mut state = State::default();
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");
    type_text(&mut state, "/");

    let terminal = draw(&state, 80, 24);
    let footer = row(terminal.backend().buffer(), 23);

    assert!(!footer.contains("Enter send"), "{footer:?}");
    assert!(!footer.contains("new line"), "{footer:?}");
}

// Scenario: app-shell > Popups > Slash list
#[test]
fn the_slash_list_keeps_each_name_at_40_by_10() {
    let mut state = State::default();
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");
    state.update(update(SessionUpdate::Commands(vec![
        lott_core::model::AdvertisedCommand {
            name: "web".into(),
            description: "Search the web for the pages that answer a long question".into(),
            hint: None,
            skill: false,
        },
    ])));
    type_text(&mut state, "/");

    let terminal = draw(&state, 40, 10);
    let all = rows(terminal.backend().buffer());

    for name in ["/web", "/quit", "/help", "/status"] {
        assert!(all.iter().any(|r| r.contains(name)), "{name}: {all:#?}");
    }
    assert!(all.iter().all(|r| r.chars().count() <= 40));
}

// Scenario: prompt-turn > Queue rows > Two queued prompts
#[test]
fn a_queue_row_has_the_user_plane_from_column_0_to_the_last_column() {
    let base = Instant::now();
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    open(&mut state, "/work");
    report(&mut state, ReportedState::Running, None, base);
    type_text(&mut state, "hi");
    state.update_at(Event::Key(Key::parse("enter").unwrap()), base);

    let terminal = draw_at(&state, 80, 24, base);
    let buffer = terminal.backend().buffer();
    let y = rows(buffer)
        .iter()
        .position(|r| r.contains("queued"))
        .unwrap() as u16;

    let plane = rgb(0x1f2227);
    for x in 0..=79 {
        assert_eq!(buffer[(x, y)].bg, plane, "column {x}");
    }
}

// Scenario: composer > Border colour > Composer without the keys
#[test]
fn the_draft_and_the_rows_of_a_popup_have_the_role_text() {
    let mut state = State::new(rgb_settings(), Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    connect(&mut state, "Fake Agent");
    open(&mut state, "/work");
    type_text(&mut state, "/");
    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    let all = rows(buffer);
    let slash = all
        .iter()
        .position(|r| r.chars().nth(4) == Some('/'))
        .unwrap() as u16;
    let composer = all.iter().rposition(|r| r.starts_with(" »")).unwrap() as u16;

    assert_eq!(buffer[(4, composer)].fg, rgb(0xe4e6e9));
    // A row that is not selected: the last row of the popup.
    let last = all
        .iter()
        .rposition(|r| r.chars().nth(4) == Some('/'))
        .unwrap() as u16;
    assert_ne!(last, slash);
    assert_eq!(buffer[(4, last)].fg, rgb(0xe4e6e9));
}
