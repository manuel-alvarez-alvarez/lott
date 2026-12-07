//! View tests of the `diff-review` capability on a backend in memory.

use std::path::PathBuf;
use std::time::SystemTime;

use insta::assert_snapshot;
use lott_core::model::{
    Diff, Field, SessionEvent, SessionUpdate, ToolCallId, ToolCallUpdate, ToolContent, ToolStatus,
};
use lott_core::{AgentEvent, Event, Key, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;

fn key(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
}

fn done(state: &mut State, id: &str, path: &str, old: Option<&str>, new: &str) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![ToolContent::Diff(Diff {
                path: PathBuf::from(path),
                old_text: old.map(str::to_owned),
                new_text: new.to_owned(),
            })]),
            ..ToolCallUpdate::default()
        })),
    })));
}

fn state(columns: u16, rows: u16) -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Resize { columns, rows });
    state
}

fn draw(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn row_text(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn overlay_text(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let terminal = draw(state, columns, rows);
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| row_text(buffer, y))
        .collect()
}

fn three_files() -> State {
    let mut state = state(60, 16);
    done(&mut state, "t1", "/work/app/new.rs", None, "a\nb\nc");
    done(
        &mut state,
        "t2",
        "/work/app/src/old.rs",
        Some("a\nb\nc"),
        "a\nx\nc",
    );
    done(&mut state, "t3", "/etc/hosts", Some("h"), "g");
    key(&mut state, "f4");
    state
}

// Scenario: diff-review > Review header > Header for three files
// Scenario: diff-review > File list > New file and changed file
#[test]
fn the_review_shows_its_header_its_list_and_the_diff() {
    let state = three_files();
    let text = overlay_text(&state, 60, 16).join("\n");
    assert_snapshot!(text, @r#"
        Changes that the agent reported (3 files)
        lott does not read your files
        > A new.rs +3 -0
          M src/old.rs +1 -1
          M /etc/hosts +1 -1
        >  1 +a
           2 +b
           3 +c




        ┌──────────────────────────────────────────────────────────┐
        │Connecting                                                │
        └──────────────────────────────────────────────────────────┘
    "#);
}

// Scenario: diff-review > Paths in the review > Long path on a narrow screen
#[test]
fn a_long_path_shows_cut_at_its_start_on_40_columns() {
    let mut state = state(40, 14);
    let path = format!("/elsewhere/{}/config.toml", "d".repeat(80));
    done(&mut state, "t1", &path, Some("a"), "b");
    key(&mut state, "f4");
    let text = overlay_text(&state, 40, 14).join("\n");
    assert_snapshot!(text, @r#"
        Changes that the agent reported (1 file)
        lott does not read your files
        > M …ddddddddddddddddd/config.toml +1 -1
        >  1 -a
           1 +b





        ┌──────────────────────────────────────┐
        │Connecting                            │
        └──────────────────────────────────────┘
    "#);
}

#[test]
fn the_selected_row_is_reversed() {
    let state = three_files();
    let terminal = draw(&state, 60, 16);
    let buffer = terminal.backend().buffer();
    let selected = (0..buffer.area.height)
        .find(|&y| row_text(buffer, y).starts_with("> A new.rs"))
        .expect("the selected row");
    assert!(buffer[(0, selected)].modifier.contains(Modifier::REVERSED));
    let other = (0..buffer.area.height)
        .find(|&y| row_text(buffer, y).starts_with("  M src/old.rs"))
        .expect("another row");
    assert!(!buffer[(0, other)].modifier.contains(Modifier::REVERSED));
}

// Scenario: diff-review > Comment on a line > Comment shows below its line
#[test]
fn a_comment_shows_below_its_line_with_the_cursor_mark() {
    let mut state = state(50, 14);
    done(
        &mut state,
        "t1",
        "/work/app/a.rs",
        Some("a\nb\nc"),
        "a\nx\nc",
    );
    key(&mut state, "f4");
    key(&mut state, "j");
    key(&mut state, "c");
    typed(&mut state, "Read it from the config");
    key(&mut state, "enter");
    let text = overlay_text(&state, 50, 14).join("\n");
    assert_snapshot!(text, @r#"
        Changes that the agent reported (1 file)
        lott does not read your files
        > M a.rs +1 -1
           1  a
           2 -b
        >▎ 2 +x
             Read it from the config
           3  c


        ┌────────────────────────────────────────────────┐
        │Connecting                                      │
        └────────────────────────────────────────────────┘
    "#);
}

#[test]
fn the_input_shows_below_the_cursor_line_and_takes_the_cursor() {
    let mut state = state(50, 14);
    done(
        &mut state,
        "t1",
        "/work/app/a.rs",
        Some("a\nb\nc"),
        "a\nx\nc",
    );
    key(&mut state, "f4");
    key(&mut state, "j");
    key(&mut state, "c");
    typed(&mut state, "half");
    let mut terminal = draw(&state, 50, 14);
    let text = overlay_text(&state, 50, 14).join("\n");
    assert_snapshot!(text, @r#"
        Changes that the agent reported (1 file)
        lott does not read your files
        > M a.rs +1 -1
           1  a
           2 -b
        >  2 +x
           ▎ half
           3  c


        ┌────────────────────────────────────────────────┐
        │Connecting                                      │
        └────────────────────────────────────────────────┘
    "#);
    let position = terminal.get_cursor_position().unwrap();
    assert_eq!(position.x, 3 + 2 + 4);
}

// Scenario: diff-review > Review with no change > Session with no diff
#[test]
fn a_review_with_no_change_shows_one_line() {
    let mut state = state(50, 10);
    key(&mut state, "f4");
    let text = overlay_text(&state, 50, 10).join("\n");
    assert_snapshot!(text, @r#"
        Changes that the agent reported (0 files)
        lott does not read your files
        The agent reported no file change



        ┌────────────────────────────────────────────────┐
        │Connecting                                      │
        └────────────────────────────────────────────────┘
    "#);
}

fn selected_style(theme: &str, colors: lott_core::settings::Colors) -> ratatui::style::Style {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.theme = Some(theme.to_owned());
    settings.ui.colors = colors;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Resize {
        columns: 40,
        rows: 12,
    });
    done(&mut state, "t1", "/work/app/a.rs", Some("a"), "b");
    key(&mut state, "f4");
    let terminal = draw(&state, 40, 12);
    let buffer = terminal.backend().buffer();
    let y = (0..12)
        .find(|&y| row_text(buffer, y).starts_with("> M a.rs"))
        .expect("the selected row");
    buffer[(0, y)].style()
}

// The roles `selection_background` and `selection_text` of each theme.
#[test]
fn the_selected_row_has_the_selection_roles_of_the_theme() {
    use lott_core::settings::Colors;
    use ratatui::style::Color;
    let terminal = selected_style("terminal", Colors::TrueColor);
    assert!(terminal.add_modifier.contains(Modifier::REVERSED));
    assert_eq!(terminal.bg, Some(Color::Reset));
    let dark = selected_style("dark", Colors::TrueColor);
    assert_eq!(dark.bg, Some(Color::Rgb(68, 68, 68)));
    assert_eq!(dark.fg, Some(Color::Rgb(255, 255, 255)));
    let light = selected_style("light", Colors::TrueColor);
    assert_eq!(light.bg, Some(Color::Rgb(208, 208, 208)));
    let low = selected_style("dark", Colors::Ansi256);
    assert_eq!(low.bg, Some(Color::Indexed(238)));
    let low = selected_style("light", Colors::Ansi16);
    assert_eq!(low.bg, Some(Color::Gray));
    assert_eq!(low.fg, Some(Color::Black));
    let none = selected_style("dark", Colors::None);
    assert!(none.add_modifier.contains(Modifier::REVERSED));
    assert_eq!(none.bg, Some(Color::Reset));
}
