//! View tests of the overlays of `add-visual-identity` on a backend in
//! memory. Each test cites the scenario that it proves.

use std::path::PathBuf;

use lott_core::model::SessionEvent;
use lott_core::{AgentEvent, Event, Key, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
}

fn send(state: &mut State, text: &str) {
    typed(state, text);
    press(state, "enter");
}

fn state_with(settings: Settings) -> State {
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state
}

fn state() -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    state_with(settings)
}

fn draw(state: &State, columns: u16, rows: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal.backend().buffer().clone()
}

fn rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}

fn screen(state: &State, columns: u16, height: u16) -> Vec<String> {
    rows(&draw(state, columns, height))
}

fn column_of(row: &str, needle: &str) -> usize {
    let byte = row
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} in {row}"));
    row[..byte].chars().count()
}

fn row_with<'a>(rows: &'a [String], needle: &str) -> &'a str {
    rows.iter()
        .find(|row| row.contains(needle))
        .unwrap_or_else(|| panic!("{needle} in {rows:#?}"))
}

fn cell(buffer: &Buffer, x: u16, y: u16) -> &ratatui::buffer::Cell {
    &buffer[(x, y)]
}

// Scenario: app-shell > Sheets > Title rule of the palette
#[test]
fn the_title_rule_of_the_palette_has_the_title_and_the_count() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "/fork");

    let rows = screen(&state, 80, 24);
    assert!(rows[0].starts_with("── Commands "), "{}", rows[0]);
    assert!(rows[0].ends_with(" 1 of 55 ──"), "{}", rows[0]);
    assert_eq!(rows[0].chars().count(), 80);
}

// Scenario: app-shell > Sheets > Title rule with no fact
#[test]
fn the_title_rule_of_the_status_view_has_no_fact() {
    let mut state = state();
    send(&mut state, "/status");

    let rows = screen(&state, 80, 24);
    let expected = format!(
        "── Status {}",
        "─".repeat(80 - "── Status ".chars().count())
    );
    assert_eq!(rows[0], expected);
}

// Scenario: app-shell > Sheets > Title rule in ASCII
#[test]
fn the_title_rule_is_ascii_when_ui_ascii_is_true() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.ascii = true;
    let mut state = state_with(settings);
    press(&mut state, "ctrl+p");

    let rows = screen(&state, 80, 24);
    assert!(rows[0].starts_with("-- Commands "), "{}", rows[0]);
    assert!(rows[0].is_ascii(), "{}", rows[0]);
}

// Scenario: app-shell > Filter of a sheet in the composer row > Filter text in the composer row
#[test]
fn the_filter_text_shows_in_the_composer_row_and_the_draft_stays() {
    let mut state = state();
    typed(&mut state, "fix");
    press(&mut state, "ctrl+p");
    typed(&mut state, "ses");

    let rows = screen(&state, 80, 24);
    assert!(
        rows[20..23].iter().any(|row| row.contains("ses")),
        "{rows:#?}"
    );
    assert!(!rows[20..23].iter().any(|row| row.contains("fix")));

    press(&mut state, "esc");
    let rows = screen(&state, 80, 24);
    assert!(
        rows[20..23].iter().any(|row| row.contains("fix")),
        "{rows:#?}"
    );
}

// Scenario: app-shell > Selected row > Selected row of the palette
#[test]
fn only_the_selected_row_of_the_palette_has_the_bar() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    press(&mut state, "down");

    let rows = screen(&state, 80, 24);
    let bars: Vec<usize> = (0..rows.len())
        .filter(|y| rows[*y].starts_with('▌'))
        .collect();
    assert_eq!(bars.len(), 1, "{rows:#?}");
    // The first row is a heading, so the second action is the third row.
    assert!(rows[bars[0] - 1].starts_with("▌") || !rows[bars[0] - 1].contains("Prompt"));
}

// Scenario: commands > Command palette > Row of the palette
#[test]
fn a_row_of_the_palette_shows_the_description_the_slash_name_and_the_key() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "new");

    let rows = screen(&state, 80, 24);
    let row = row_with(&rows, "Make a new session and show it");
    assert!(row.contains("/new"), "{row}");
    assert!(row.trim_end().ends_with("Ctrl+N"), "{row}");
    assert!(!rows.iter().any(|row| row.contains("session.new")));
}

// Scenario: commands > Command palette > Markdown in a description
#[test]
fn the_description_of_the_palette_has_inline_code_and_no_backtick() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "quit");

    let buffer = draw(&state, 80, 24);
    let rows = rows(&buffer);
    let row = row_with(&rows, "Quit lott");
    assert!(!row.contains('`'), "{row}");
    let y = u16::try_from(rows.iter().position(|r| r == row).unwrap()).unwrap();
    let x = u16::try_from(column_of(row, "lott")).unwrap();
    let plain = cell(&buffer, u16::try_from(column_of(row, "Quit")).unwrap(), y);
    assert!(!plain.modifier.contains(Modifier::DIM), "{row}");
    assert!(
        cell(&buffer, x, y).modifier.contains(Modifier::DIM),
        "{row}"
    );
}

// Scenario: app-shell > Columns of a list > Columns of the palette
#[test]
fn the_columns_of_the_palette_align() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "ses");

    let rows = screen(&state, 80, 24);
    let new = row_with(&rows, "/new");
    let list = row_with(&rows, "/sessions");
    assert_eq!(column_of(new, "/new"), column_of(list, "/sessions"));
    let end = |row: &str| row.trim_end().chars().count();
    assert_eq!(end(new), end(list), "{new}\n{list}");
}

// Scenario: commands > Palette filter > Filter by the action ID
#[test]
fn the_palette_filters_by_the_action_id_under_its_group_heading() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "session.list");

    let rows = screen(&state, 80, 24);
    assert_eq!(rows[1].trim(), "Sessions", "{rows:#?}");
    assert!(rows[2].contains("/sessions"), "{rows:#?}");
}

// Scenario: commands > Groups of the palette and the help > Group table
#[test]
fn the_palette_shows_the_groups_in_the_order_of_the_table() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "e");

    let rows = screen(&state, 120, 60);
    let at = |heading: &str| {
        rows.iter()
            .position(|row| row.trim() == heading)
            .unwrap_or_else(|| panic!("{heading} in {rows:#?}"))
    };
    assert!(at("Prompt") < at("Transcript"));
    assert!(at("Transcript") < at("Sessions"));
}

// Scenario: sessions > Header of the session list > Header with an agent list
#[test]
fn the_session_list_has_its_title_and_its_scope_on_the_title_rule() {
    let mut state = state();
    send(&mut state, "/sessions");

    let rows = screen(&state, 80, 24);
    assert!(rows[0].starts_with("── Sessions "), "{}", rows[0]);
    assert!(rows[0].ends_with(" this directory ──"), "{}", rows[0]);
}

// Scenario: prompt-turn > Queue overlay > Open the queue
#[test]
fn the_queue_overlay_shows_the_place_and_the_text_of_each_prompt() {
    let mut state = state();
    send(&mut state, "go");
    send(&mut state, "first");
    send(&mut state, "second");
    send(&mut state, "/queue");

    let rows = screen(&state, 80, 24);
    assert!(rows[0].starts_with("── Queue "), "{}", rows[0]);
    let first = row_with(&rows, "first");
    let second = row_with(&rows, "second");
    assert!(first.contains('1') && second.contains('2'), "{rows:#?}");
    assert_eq!(column_of(first, "first"), column_of(second, "second"));
    assert!(!first.contains("Queued"), "{first}");
}

// Scenario: diagnostics > Agent error output section > Section in the title rule
#[test]
fn the_protocol_log_names_its_section_at_the_end_of_the_title_rule() {
    let mut state = state();
    press(&mut state, "f12");

    let rows = screen(&state, 80, 24);
    assert!(rows[0].starts_with("── Protocol log "), "{}", rows[0]);
    assert!(rows[0].ends_with("Messages ──"), "{}", rows[0]);
    press(&mut state, "tab");
    let rows = screen(&state, 80, 24);
    assert!(rows[0].ends_with("Agent error output ──"), "{}", rows[0]);
}

// Scenario: sessions > Header of the session list > Header with the local index
#[test]
fn the_session_list_names_the_local_index_in_its_title() {
    let mut state = state();
    send(&mut state, "/sessions");
    press(&mut state, "tab");

    let rows = screen(&state, 80, 24);
    assert!(
        rows[0].starts_with("── Sessions known to lott "),
        "{}",
        rows[0]
    );
    assert!(rows[0].ends_with(" all directories ──"), "{}", rows[0]);
}

// Scenario: sessions > Archived scope > Open the scope
#[test]
fn the_archived_scope_has_its_own_title_and_fact_on_the_title_rule() {
    let mut state = state();
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities {
            list_sessions: true,
            archive: true,
            ..lott_core::Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    send(&mut state, "/sessions");
    press(&mut state, "tab");
    press(&mut state, "tab");

    let rows = screen(&state, 80, 24);
    assert!(rows[0].starts_with("── Archived sessions "), "{}", rows[0]);
    assert!(rows[0].ends_with(" archived ──"), "{}", rows[0]);
}

// Scenario: sessions > Row of the session list > Columns of the rows
#[test]
fn the_marks_and_the_times_of_the_session_rows_align() {
    use lott_core::model::{Field, SessionUpdate};
    let now = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
    let mut state = state();
    for (id, title) in [
        ("s2", "short"),
        ("s3", "a much longer title of thirty chars"),
    ] {
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: id.into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })));
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: id.into(),
            time: Some(now),
            update: SessionUpdate::Info {
                title: Field::Value(title.into()),
                updated_at: Field::Value(now - std::time::Duration::from_secs(120)),
            },
        })));
    }
    press(&mut state, "f2");
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at_time(&state, frame, std::time::Instant::now(), now))
        .unwrap();
    let rows = rows_of(terminal.backend().buffer());
    let short = row_with(&rows, "short");
    let long = row_with(&rows, "a much longer");
    // The mark is in column 1 and the title in column 4.
    assert_eq!(column_of(short, "short"), 4, "{short}");
    assert_eq!(column_of(long, "a much"), 4, "{long}");
    let end = |row: &str| row.trim_end().chars().count();
    assert!(short.trim_end().ends_with("2m") && long.trim_end().ends_with("2m"));
    assert_eq!(end(short), end(long), "{short}\n{long}");
}

fn rows_of(buffer: &Buffer) -> Vec<String> {
    rows(buffer)
}

// Scenario: diff-review > Review header > Header for three files
#[test]
fn the_review_has_its_title_and_its_file_count_on_the_title_rule() {
    use lott_core::model::{
        Diff, Field, SessionUpdate, ToolCallId, ToolCallUpdate, ToolContent, ToolStatus,
    };
    let mut state = state();
    for (id, path) in [
        ("t1", "/work/a.rs"),
        ("t2", "/work/b.rs"),
        ("t3", "/work/c.rs"),
    ] {
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(std::time::SystemTime::UNIX_EPOCH),
            update: SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from(id),
                status: Field::Value(ToolStatus::Completed),
                content: Field::Value(vec![ToolContent::Diff(Diff {
                    path: PathBuf::from(path),
                    old_text: Some("a".into()),
                    new_text: "b".into(),
                })]),
                ..ToolCallUpdate::default()
            })),
        })));
    }
    press(&mut state, "f4");

    let rows = screen(&state, 80, 24);
    assert!(
        rows[0].starts_with("── Changes that the agent reported "),
        "{}",
        rows[0]
    );
    assert!(rows[0].ends_with(" 3 files ──"), "{}", rows[0]);
    assert_eq!(rows[1].trim(), "lott does not read your files");
    assert!(rows[1].starts_with("    lott"), "{}", rows[1]);
}

// Scenario: diagnostics > Capability lines of the status view > Capability line table
#[test]
fn a_capability_line_with_no_has_the_dim_role() {
    use lott_core::{Abilities, HandshakeInfo};
    let mut state = state();
    state.update(Event::Agent(AgentEvent::Handshake(HandshakeInfo {
        protocol: 1,
        name: Some("fake".into()),
        title: None,
        version: None,
    })));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            load_session: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    send(&mut state, "/status");
    state.update(Event::Resize {
        columns: 80,
        rows: 50,
    });

    let buffer = draw(&state, 80, 50);
    let rows = rows(&buffer);
    let yes = row_with(&rows, "session/load: yes");
    let no = row_with(&rows, "session/resume: no");
    let at = |row: &str, needle: &str| {
        let y = u16::try_from(rows.iter().position(|r| r == row).unwrap()).unwrap();
        cell(&buffer, u16::try_from(column_of(row, needle)).unwrap(), y).modifier
    };
    assert!(!at(yes, "yes").contains(Modifier::DIM));
    assert!(at(no, "no").contains(Modifier::DIM));
    let at_heading = rows.iter().position(|r| r.trim() == "Capabilities");
    assert!(at_heading.is_some(), "{rows:#?}");
}

// Scenario: commands > Palette filter > Row that is not available
#[test]
fn the_row_of_an_action_that_is_not_available_shows_its_reason_in_place_of_its_key() {
    let mut state = state();
    press(&mut state, "ctrl+p");
    typed(&mut state, "/fork");

    let rows = screen(&state, 80, 24);
    let row = row_with(&rows, "/fork");
    assert!(
        row.trim_end().ends_with("The agent cannot fork a session"),
        "{row}"
    );
}

fn add_diffs(state: &mut State, files: &[(&str, &str)]) {
    use lott_core::model::{
        Diff, Field, SessionUpdate, ToolCallId, ToolCallUpdate, ToolContent, ToolStatus,
    };
    for (id, path) in files {
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(std::time::SystemTime::UNIX_EPOCH),
            update: SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from(*id),
                status: Field::Value(ToolStatus::Completed),
                content: Field::Value(vec![ToolContent::Diff(Diff {
                    path: PathBuf::from(*path),
                    old_text: Some("a\nb\nc".into()),
                    new_text: "a\nx\nc".into(),
                })]),
                ..ToolCallUpdate::default()
            })),
        })));
    }
}

// Scenario: diff-review > Size of the file list > Selected file
#[test]
fn the_selected_file_has_the_bar_and_the_other_file_has_none() {
    let mut state = state();
    add_diffs(&mut state, &[("t1", "/work/a.rs"), ("t2", "/work/b.rs")]);
    press(&mut state, "f4");
    press(&mut state, "n");

    let rows = screen(&state, 80, 24);
    let first = row_with(&rows, "a.rs");
    let second = row_with(&rows, "b.rs");
    assert!(second.starts_with('▌'), "{second}");
    assert!(!first.starts_with('▌'), "{first}");
}

// Scenario: diff-review > Line cursor > Last line
#[test]
fn the_line_cursor_is_the_bar_and_stops_at_the_last_line() {
    for ascii in [false, true] {
        let mut settings = Settings::default();
        settings.ui.animations = false;
        settings.ui.ascii = ascii;
        let mut state = state_with(settings);
        add_diffs(&mut state, &[("t1", "/work/a.rs")]);
        press(&mut state, "f4");
        let bar = if ascii { '|' } else { '▌' };
        let cursor_rows = |state: &State| -> Vec<usize> {
            let rows = screen(state, 80, 24);
            // The file row is the third row. The diff rows come after it.
            (3..rows.len())
                .filter(|&y| rows[y].starts_with(bar))
                .collect()
        };
        for _ in 0..12 {
            press(&mut state, "j");
        }
        let at_end = cursor_rows(&state);
        assert_eq!(at_end.len(), 1, "ascii {ascii}");
        press(&mut state, "j");
        assert_eq!(cursor_rows(&state), at_end, "ascii {ascii}");
    }
}

/// The states of each overlay of the overlay table and the sheets of the
/// capabilities, with the title and the fact that each title rule shows.
fn overlay_cases(ascii: bool) -> Vec<(&'static str, State, Option<String>)> {
    use lott_core::catalog::{RegistryAvailability, RegistryEntry};
    use lott_core::model::{
        ConfigOption, ConfigValue, EntryStatus, LocalId, Plan, PlanEntry, Priority, SelectValue,
        SubagentUpdate,
    };
    use lott_core::{AuthKind, AuthMethod};
    let started = || {
        let mut settings = Settings::default();
        settings.ui.animations = false;
        settings.ui.ascii = ascii;
        let mut state = State::new(settings, Vec::new());
        state.update(Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".into(),
        }));
        let value = |id: &str, name: &str| SelectValue {
            id: id.into(),
            name: name.into(),
            description: Some("A **bold** note".into()),
            group: None,
        };
        let option = |id: &str, name: &str, category: &str| ConfigOption {
            id: id.into(),
            name: name.into(),
            description: None,
            category: Some(category.into()),
            value: ConfigValue::Select {
                current: "a".into(),
                values: vec![value("a", "Alpha"), value("b", "Beta")],
            },
        };
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Started {
            local: LocalId(1),
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
            config_options: vec![
                option("model", "Model", "model"),
                option("mode", "Mode", "mode"),
            ],
        })));
        state
    };
    let slash = |state: &mut State, text: &str| send(state, text);
    let mut cases: Vec<(&'static str, State, Option<String>)> = Vec::new();

    let mut state = started();
    press(&mut state, "ctrl+p");
    cases.push(("Commands", state, Some("55".into())));

    let mut state = started();
    press(&mut state, "?");
    cases.push(("Keys", state, Some(" or ?".into())));

    let mut state = started();
    press(&mut state, "f2");
    cases.push(("Sessions", state, Some("this directory".into())));

    let mut state = started();
    for id in ["c1", "c2", "c3"] {
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: lott_core::model::SessionUpdate::Subagent(Box::new(SubagentUpdate {
                session: id.into(),
                title: lott_core::model::Field::Value(format!("Child {id}")),
                ..SubagentUpdate::default()
            })),
        })));
    }
    state.update(Event::Run(
        lott_core::action::action("subagent.view").unwrap(),
    ));
    cases.push(("Subagents", state, Some("3".into())));

    let mut state = started();
    slash(&mut state, "/theme");
    let themes = state.theme_picker().expect("the picker").names.len();
    cases.push(("Theme", state, Some(themes.to_string())));

    let mut state = started();
    state.open_agent_picker();
    state.set_registry_entries(
        ["one", "two"]
            .map(|name| RegistryEntry {
                id: format!("{name}-acp"),
                name: name.to_owned(),
                version: "1.0.0".into(),
                description: Some("An agent with a long description".into()),
                quarantine: None,
                license: None,
                plan: None,
                availability: RegistryAvailability::Package,
            })
            .to_vec(),
    );
    cases.push(("Agents", state, Some("2".into())));

    let mut state = started();
    slash(&mut state, "/config");
    cases.push(("Options", state, Some("2".into())));

    let mut state = started();
    press(&mut state, "alt+m");
    cases.push(("Model", state, Some("2".into())));

    let mut state = started();
    for text in ["go", "first", "second"] {
        send(&mut state, text);
    }
    slash(&mut state, "/queue");
    cases.push(("Queue", state, Some("2".into())));

    let mut state = started();
    state.add_history("first prompt");
    state.add_history("second prompt");
    press(&mut state, "ctrl+r");
    cases.push(("History", state, Some("2".into())));

    let mut state = started();
    slash(&mut state, "/status");
    cases.push(("Status", state, None));

    let mut state = started();
    press(&mut state, "f12");
    cases.push(("Protocol log", state, Some("Messages".into())));

    let mut state = started();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: lott_core::model::SessionUpdate::Plan {
            id: "default".into(),
            plan: Plan::Items(vec![PlanEntry {
                content: "Fix the tests".into(),
                priority: Priority::Medium,
                status: EntryStatus::Pending,
            }]),
        },
    })));
    state.update(Event::Run(lott_core::action::action("plan.view").unwrap()));
    cases.push(("Plan", state, None));

    let mut state = started();
    add_diffs(&mut state, &[("t1", "/work/a.rs"), ("t2", "/work/b.rs")]);
    press(&mut state, "f4");
    cases.push((
        "Changes that the agent reported",
        state,
        Some("2 files".into()),
    ));

    let mut state = started();
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities::default(),
        auth_methods: vec![AuthMethod {
            id: "key".into(),
            name: "API key".into(),
            description: Some("Use a key".into()),
            kind: AuthKind::Agent,
        }],
    }));
    state.update(Event::Run(
        lott_core::action::action("agent.login").unwrap(),
    ));
    cases.push(("Log in to Fake Agent", state, None));
    cases
}

// Scenario: app-shell > Overlays > Overlay table
#[test]
fn each_overlay_has_its_title_and_its_fact_and_its_place_on_80_by_24() {
    let full = [
        "Status",
        "Protocol log",
        "Plan",
        "Changes that the agent reported",
    ];
    for (title, mut state, fact) in overlay_cases(false) {
        let rows = screen(&state, 80, 24);
        assert!(
            rows[0].starts_with(&format!("── {title} ")),
            "{title}: {}",
            rows[0]
        );
        match fact {
            Some(fact) => {
                assert!(rows[0].ends_with(" ──"), "{title}: {}", rows[0]);
                assert!(rows[0].contains(&fact), "{title}: {}", rows[0]);
            }
            None => assert!(rows[0].ends_with("──"), "{title}: {}", rows[0]),
        }
        // A full sheet covers the composer. The other sheets stay above it.
        let area = ratatui::layout::Rect::new(0, 0, 80, 24);
        let composer = lott_tui::regions(&state, area).composer;
        let region = |rows: &[String]| {
            rows[usize::from(composer.y)..usize::from(composer.bottom())].to_vec()
        };
        let open = region(&rows);
        press(&mut state, "esc");
        let closed = region(&screen(&state, 80, 24));
        assert_eq!(open == closed, !full.contains(&title), "{title}: {rows:#?}");
    }
}

// Scenario: app-shell > Overlays > Overlay table
#[test]
fn each_overlay_draws_on_80_by_24_and_on_40_by_10() {
    for (columns, height) in [(80, 24), (40, 10)] {
        for (title, mut state, _) in overlay_cases(false) {
            state.update(Event::Resize {
                columns,
                rows: height,
            });
            let rows = screen(&state, columns, height);
            let word = title.split(' ').next().unwrap();
            assert!(
                rows[0].starts_with("── "),
                "{title} at {columns}: {}",
                rows[0]
            );
            assert!(rows[0].contains(word), "{title} at {columns}: {}", rows[0]);
            assert!(
                rows.iter()
                    .all(|row| row.chars().count() == usize::from(columns)),
                "{title} at {columns}"
            );
            // The rows keep the last column empty, as the text column rule says.
            // The rule above the composer is not a text row.
            let last: Vec<String> = rows[1..rows.len() - 1]
                .iter()
                .filter(|row| !row.starts_with(['┌', '│', '└', '─']))
                .map(|row| row.chars().last().unwrap().to_string())
                .collect();
            assert!(
                last.iter().all(|c| c == " "),
                "{title} at {columns}: {rows:#?}"
            );
        }
    }
}

// Scenario: app-shell > Sheets > Title rule in ASCII
#[test]
fn each_overlay_draws_only_ascii_when_ui_ascii_is_true() {
    for (columns, height) in [(80, 24), (40, 10)] {
        for (title, mut state, _) in overlay_cases(true) {
            state.update(Event::Resize {
                columns,
                rows: height,
            });
            for row in screen(&state, columns, height) {
                assert!(row.is_ascii(), "{title} at {columns}: {row}");
            }
        }
    }
}

// Scenario: commands > Help > Two columns of groups
#[test]
fn the_help_shows_the_groups_in_two_columns_and_aligns_the_descriptions() {
    let mut state = state();
    press(&mut state, "?");

    let rows = screen(&state, 80, 24);
    let head = rows
        .iter()
        .position(|row| row.trim_start().starts_with("Prompt") && row.contains("Transcript"))
        .unwrap_or_else(|| panic!("two headings on one row: {rows:#?}"));
    assert!(column_of(&rows[head], "Transcript") >= 40, "{}", rows[head]);
    // The descriptions of the rows of the first group start in one column.
    let description_column = |row: &str| {
        let left: Vec<char> = row.chars().take(40).collect();
        let gap = (4..left.len() - 1)
            .find(|at| left[*at] == ' ' && left[at + 1] == ' ')
            .expect("a gap after the keys");
        gap + left[gap..].iter().take_while(|c| **c == ' ').count()
    };
    let columns: Vec<usize> = rows[head + 1..head + 6]
        .iter()
        .map(|row| description_column(row))
        .collect();
    assert!(columns.iter().all(|c| *c == columns[0]), "{columns:?}");
}

// Scenario: commands > Help > One column on a narrow screen
#[test]
fn the_help_shows_the_groups_in_one_column_on_a_narrow_screen() {
    let mut state = state();
    press(&mut state, "?");

    let rows = screen(&state, 40, 80);
    for heading in ["Prompt", "Transcript", "Sessions"] {
        assert!(
            rows.iter().any(|row| row.trim() == heading),
            "{heading} alone on its row: {rows:#?}"
        );
    }
    assert!(
        !rows
            .iter()
            .any(|row| row.contains("Prompt") && row.contains("Transcript")),
        "{rows:#?}"
    );
}

// Scenario: commands > Action registry > Help shows a changed key
#[test]
fn the_help_shows_the_changed_key_of_an_action_and_not_the_old_one() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings
        .keys
        .entry("global".to_owned())
        .or_default()
        .insert("app.palette".to_owned(), vec!["ctrl+k".to_owned()]);
    let mut state = state_with(settings);
    press(&mut state, "?");

    let description = lott_core::action::action("app.palette")
        .unwrap()
        .description;
    let rows = screen(&state, 200, 80);
    let row = row_with(&rows, description);
    assert!(row.contains("Ctrl+K"), "{row}");
    assert!(!row.contains("Ctrl+P"), "{row}");
}

fn status_state() -> State {
    use lott_core::{Abilities, HandshakeInfo};
    let mut state = state();
    state.update(Event::Agent(AgentEvent::Handshake(HandshakeInfo {
        protocol: 1,
        name: Some("fake".into()),
        title: Some("Fake Agent".into()),
        version: Some("1.2.0".into()),
    })));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities::default(),
        auth_methods: Vec::new(),
    }));
    // A message that has the name of a heading is still a message.
    state.set_footer_message("Agent");
    send(&mut state, "/status");
    state.update(Event::Resize {
        columns: 80,
        rows: 60,
    });
    state
}

// Scenario: diagnostics > Headings of the status view > Headings in order
#[test]
fn the_status_view_has_its_six_headings_in_bold_and_in_order() {
    let state = status_state();
    let buffer = draw(&state, 80, 60);
    let rows = rows(&buffer);
    let mut last = 0;
    for heading in [
        "lott",
        "Agent",
        "Session",
        "Terminal",
        "Capabilities",
        "Messages",
    ] {
        let y = rows
            .iter()
            .position(|row| {
                row.chars().skip(4).collect::<String>().trim_end() == heading
                    && row.starts_with("    ")
            })
            .unwrap_or_else(|| panic!("{heading} in {rows:#?}"));
        assert!(y > last, "{heading}");
        assert!(
            cell(&buffer, 4, u16::try_from(y).unwrap())
                .modifier
                .contains(Modifier::BOLD),
            "{heading}"
        );
        // One empty row is before each heading, except the first.
        if last > 0 {
            assert_eq!(rows[y - 1].trim(), "", "{heading}");
        }
        last = y;
    }
    // The message `Agent` has a time. It is a plain line after the last heading.
    let message = rows
        .iter()
        .rposition(|row| row.trim().contains(':') && row.trim().ends_with(" Agent"))
        .unwrap();
    assert!(message > last, "{rows:#?}");
    assert!(
        !cell(&buffer, 4, u16::try_from(message).unwrap())
            .modifier
            .contains(Modifier::BOLD)
    );
    assert_ne!(rows[message - 1].trim(), "");
}

// Scenario: diagnostics > Status view > Open with the slash name
#[test]
fn the_status_view_shows_the_agent_facts_and_a_dim_label() {
    let state = status_state();
    let buffer = draw(&state, 80, 60);
    let rows = rows(&buffer);
    for line in [
        "Agent: fake",
        "Agent title: Fake Agent",
        "Agent version: 1.2.0",
        "Protocol: ACP 1",
    ] {
        let row = row_with(&rows, line);
        let y = u16::try_from(rows.iter().position(|r| r == row).unwrap()).unwrap();
        let (label, _) = line.split_once(": ").unwrap();
        let label_x = u16::try_from(column_of(row, line)).unwrap();
        let value_x = label_x + u16::try_from(label.chars().count() + 2).unwrap();
        assert!(
            cell(&buffer, label_x, y).modifier.contains(Modifier::DIM),
            "{line}"
        );
        assert!(
            !cell(&buffer, value_x, y).modifier.contains(Modifier::DIM),
            "{line}"
        );
    }
}

// Scenario: accessibility > Colour is never the only signal > Selected row without colour
#[test]
fn a_list_without_colour_marks_only_the_second_selected_row_with_the_bar() {
    use lott_core::settings::Colors;
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.colors = Colors::None;
    let mut state = state_with(settings);
    press(&mut state, "ctrl+p");
    press(&mut state, "down");

    let rows = screen(&state, 80, 24);
    let bars: Vec<usize> = (0..rows.len())
        .filter(|&y| rows[y].starts_with('▌'))
        .collect();
    // Row 1 is a heading, so the second action is the row 3.
    assert_eq!(bars, vec![3], "{rows:#?}");
    assert!(
        rows[3].contains("Send the draft into a busy session"),
        "{}",
        rows[3]
    );
}

// Scenario: accessibility > Use at the smallest screen > Palette at the smallest screen
#[test]
fn the_palette_covers_the_smallest_screen_and_each_row_is_reached_and_run() {
    let mut state = state();
    state.update(Event::Resize {
        columns: 40,
        rows: 10,
    });
    press(&mut state, "ctrl+p");
    let rows = screen(&state, 40, 10);
    assert!(rows[0].starts_with("── Commands "), "{rows:#?}");
    // No row of the composer shows: the sheet uses each row.
    assert!(
        !rows.iter().any(|row| row.starts_with(['┌', '│', '└'])),
        "{rows:#?}"
    );
    // Down reaches the last of the 55 rows, and the cursor stays on the screen.
    let mut deepest = 0;
    for step in 0..60 {
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        terminal
            .draw(|frame| lott_tui::view(&state, frame))
            .unwrap();
        let at = terminal.get_cursor_position().unwrap();
        assert_eq!(at.x, 0, "step {step}");
        assert!((2..=8).contains(&at.y), "step {step}: row {}", at.y);
        deepest = deepest.max(at.y);
        press(&mut state, "down");
    }
    assert_eq!(deepest, 8);
    press(&mut state, "esc");
    press(&mut state, "ctrl+p");
    typed(&mut state, "/status");
    press(&mut state, "enter");
    let rows = screen(&state, 40, 10);
    assert!(rows[0].starts_with("── Status "), "{rows:#?}");
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn a_sheet_in_ascii_has_the_bar_the_rule_and_the_ellipsis_of_the_table() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.ascii = true;
    let mut state = state_with(settings);
    press(&mut state, "ctrl+p");

    let rows = screen(&state, 40, 10);
    assert!(rows[0].starts_with("-- Commands -"), "{}", rows[0]);
    assert!(
        rows[0]
            .chars()
            .all(|c| c == '-' || c.is_ascii_alphanumeric() || c == ' '),
        "{}",
        rows[0]
    );
    assert!(
        rows[2].starts_with('|'),
        "the bar of the selected row: {}",
        rows[2]
    );
    assert!(rows.iter().any(|row| row.contains("...")), "{rows:#?}");
    assert!(
        !rows
            .iter()
            .any(|row| row.contains('…') || row.contains('▌'))
    );
}

// Scenario: status-line > Key names in the hints > Same spelling in the help
#[test]
fn the_help_spells_the_key_of_the_palette_as_ctrl_p() {
    let mut state = state();
    press(&mut state, "?");

    let description = lott_core::action::action("app.palette")
        .unwrap()
        .description;
    let rows = screen(&state, 200, 80);
    let row = row_with(&rows, description);
    assert!(row.contains("Ctrl+P"), "{row}");
    assert!(!row.contains("ctrl+p"), "{row}");
}

// Scenario: app-shell > Marks of notes on each surface > Warning note in the agent picker
#[test]
fn the_agent_picker_shows_a_warning_note_with_its_mark_and_no_prefix() {
    let mut state = State::new(
        Settings::default(),
        vec![lott_core::Note::warning("registry index is 3 days old")],
    );
    state.open_agent_picker();

    let rows = screen(&state, 80, 24);
    let row = row_with(&rows, "registry index is 3 days old");
    assert_eq!(column_of(row, "registry index"), 4, "{row}");
    assert_eq!(row.chars().nth(1), Some('!'), "{row}");
    assert!(
        !rows.iter().any(|row| row.contains("Warning:")),
        "{rows:#?}"
    );
}

// Scenario: icons > ASCII icons > ASCII wins over the icon setting
#[test]
fn the_filter_icon_is_the_ascii_form_when_ascii_wins_over_the_icon_setting() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.ascii = true;
    settings.ui.icons = lott_core::settings::Icons::Nerd;
    let mut state = state_with(settings);
    press(&mut state, "ctrl+p");
    typed(&mut state, "ses");

    let rows = screen(&state, 80, 24);
    let row = filter_row(&rows);
    assert_eq!(row.chars().nth(1), Some('>'), "{row}");
}

// Scenario: icons > Icon setting > Icon setting at a reload
#[test]
fn the_filter_icon_has_its_nerd_form_after_a_reload() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.icons = lott_core::settings::Icons::Unicode;
    let mut state = state_with(settings.clone());
    settings.ui.icons = lott_core::settings::Icons::Nerd;
    state.apply_reload(settings, Vec::new(), None);
    press(&mut state, "ctrl+p");
    typed(&mut state, "ses");

    let rows = screen(&state, 80, 24);
    let row = filter_row(&rows);
    let icon = lott_core::icons::Icon::User.glyph(lott_core::icons::IconForm::Nerd);
    assert_eq!(row.chars().nth(1), icon.chars().next(), "{row}");
}

/// The composer row that shows the filter text `ses` from column 4.
fn filter_row(rows: &[String]) -> &str {
    rows.iter()
        .find(|row| row.chars().skip(4).collect::<String>().starts_with("ses"))
        .unwrap_or_else(|| panic!("the filter row in {rows:#?}"))
}

// Scenario: app-shell > Hints of a sheet > Hints of the palette
#[test]
fn the_footer_of_the_palette_shows_the_hints_of_its_keys() {
    let mut state = state();
    press(&mut state, "ctrl+p");

    let rows = screen(&state, 80, 24);
    let footer = rows.last().unwrap();
    assert!(
        footer
            .trim_start()
            .starts_with("Enter run  Up Down move  Esc close"),
        "{footer}"
    );
}

// Scenario: app-shell > Hints of a sheet > Hints of the status view
#[test]
fn the_footer_of_the_status_view_shows_the_hint_of_its_close_key() {
    let mut state = state();
    send(&mut state, "/status");

    let rows = screen(&state, 80, 24);
    let footer = rows.last().unwrap();
    assert!(footer.trim_start().starts_with("Esc close"), "{footer}");
}

// Scenario: diff-review > Hints of the review > Default hints of the review
#[test]
fn the_footer_of_the_review_shows_the_default_hints() {
    let mut state = state();
    add_diffs(&mut state, &[("t1", "/work/a.rs")]);
    press(&mut state, "f4");

    let rows = screen(&state, 80, 24);
    let footer = rows.last().unwrap();
    assert!(
        footer
            .trim_start()
            .starts_with("Up Down line  [ ] hunk  Enter comment  s submit  Esc close"),
        "{footer}"
    );
}

// ---- Skills in the slash list ----

fn with_skill() -> State {
    let mut state = state_with(Settings::default());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: lott_core::model::SessionUpdate::Commands(vec![
            lott_core::model::AdvertisedCommand {
                name: "review".into(),
                description: "Review".into(),
                hint: None,
                skill: true,
            },
        ]),
    })));
    state
}

fn screen_rows(state: &State) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    (0..24)
        .map(|y| (0..80).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

// Scenario: commands > Slash list > Skill in the slash list
#[test]
fn skill_in_the_slash_list() {
    let mut state = with_skill();
    typed(&mut state, "/");

    let rows = screen_rows(&state);

    let row = rows
        .iter()
        .find(|row| row.contains("/review"))
        .expect("the row of the skill");
    assert!(row.contains("Review"), "{row}");
    assert!(row.trim_end().ends_with("skill"), "{row}");
}

// Scenario: commands > Slash list > Enter on a skill
#[test]
fn enter_on_a_skill() {
    let mut state = with_skill();
    typed(&mut state, "/rev");
    let _ = state.take_commands();

    press(&mut state, "enter");

    let sent: Vec<_> = state
        .take_commands()
        .into_iter()
        .filter_map(|command| match command {
            lott_core::ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 1, "one prompt");
    assert_eq!(
        sent[0],
        vec![lott_core::model::ContentBlock::Text("/review".into())]
    );
}
