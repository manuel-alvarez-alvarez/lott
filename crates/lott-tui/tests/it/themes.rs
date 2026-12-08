//! The `themes` capability, and the theme colours of `tool-calls`, proved on
//! the cells and the bytes of a frame on a backend in memory.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::look::ColourEnvironment;
use lott_core::model::{
    ContentBlock, Diff, Field, MessageKind, ReportedState, SessionEvent, SessionUpdate,
    StateReport, TerminalUpdate, ToolCallId, ToolCallUpdate, ToolContent, ToolStatus,
};
use lott_core::settings::{Colors, Detail, Settings};
use lott_core::theme::{ThemeEntry, ThemeFile, ThemeSource};
use lott_core::{AgentEvent, Event, Key, KeyCode, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

fn update(update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

fn state_with(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.transcript.detail = Detail::Full;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Resize {
        columns: 60,
        rows: 20,
    });
    state
}

fn themed(theme: &str, colors: Colors) -> State {
    state_with(|settings| {
        settings.ui.theme = Some(theme.into());
        settings.ui.colors = colors;
    })
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn send(state: &mut State, text: &str) {
    for c in text.chars() {
        let code = if c == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(c)
        };
        state.update(Event::Key(Key::plain(code)));
    }
    press(state, "enter");
}

fn agent(state: &mut State, text: &str) {
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: Some("a1".into()),
        block: ContentBlock::Text(text.into()),
    }));
}

fn call(state: &mut State, id: &str, title: &str, status: ToolStatus, content: Vec<ToolContent>) {
    state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        status: Field::Value(status),
        content: Field::Value(content),
        ..ToolCallUpdate::default()
    }))));
}

fn diff(path: &str, old: &str, new: &str) -> ToolContent {
    ToolContent::Diff(Diff {
        path: PathBuf::from(path),
        old_text: Some(old.to_owned()),
        new_text: new.to_owned(),
    })
}

fn draw(state: &State) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// The first cell of `needle` on the screen.
fn find(buffer: &Buffer, needle: &str) -> (u16, u16) {
    for (y, row) in rows(buffer).iter().enumerate() {
        if let Some(byte) = row.find(needle) {
            let x = row[..byte].chars().count();
            return (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
        }
    }
    panic!("no {needle:?} on the screen: {:#?}", rows(buffer));
}

/// The parameters of each `CSI … m` sequence of `bytes`.
fn sgr_parameters(bytes: &[u8]) -> Vec<Vec<u32>> {
    let text = String::from_utf8_lossy(bytes);
    let mut found = Vec::new();
    let mut rest = text.as_ref();
    while let Some(at) = rest.find("\x1b[") {
        rest = &rest[at + 2..];
        let end = rest
            .find(|c: char| c.is_ascii_alphabetic())
            .expect("a final byte");
        if rest.as_bytes()[end] == b'm' {
            found.push(
                rest[..end]
                    .split(';')
                    .map(|part| part.parse().unwrap_or(0))
                    .collect(),
            );
        }
        rest = &rest[end + 1..];
    }
    found
}

fn custom(name: &str, base: &str, colours: &[(&str, &str)]) -> ThemeFile {
    ThemeFile {
        name: name.to_owned(),
        source: Ok(ThemeSource {
            base: Some(base.to_owned()),
            colours: colours
                .iter()
                .map(|(role, value)| ((*role).to_owned(), ThemeEntry::Text((*value).to_owned())))
                .collect(),
        }),
    }
}

const WORK_DIFF: &str = "let port = 80;\n";
const WORK_DIFF_NEW: &str = "let port = 8080;\n";

// Scenario: themes > Colour roles > Custom colour reaches the screen
#[test]
fn a_custom_colour_reaches_the_status_mark_of_a_failed_tool_call() {
    let mut state = state_with(|settings| {
        settings.ui.theme = Some("sea".into());
        settings.ui.colors = Colors::TrueColor;
    });
    state.set_theme_files(vec![custom("sea", "dark", &[("error", "#ff00ff")])]);
    call(&mut state, "t1", "Run it", ToolStatus::Failed, Vec::new());

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "✗");
    assert_eq!(buffer[(x, y)].fg, Color::Rgb(255, 0, 255));
}

// Scenario: tool-calls > Status marks > Status table
#[test]
fn each_status_mark_has_the_colour_of_its_role() {
    let mut state = themed("terminal", Colors::TrueColor);
    call(
        &mut state,
        "t1",
        "Read a",
        ToolStatus::Completed,
        Vec::new(),
    );
    call(&mut state, "t2", "Read b", ToolStatus::Failed, Vec::new());
    call(&mut state, "t3", "Read c", ToolStatus::Pending, Vec::new());

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "✓");
    assert_eq!(buffer[(x, y)].fg, Color::Green, "success");
    let (x, y) = find(buffer, "✗");
    assert_eq!(buffer[(x, y)].fg, Color::Red, "error");
    let (x, y) = find(buffer, "○");
    assert!(buffer[(x, y)].modifier.contains(Modifier::DIM), "text_dim");
}

// Scenario: tool-calls > Colours of a diff > Changed word
#[test]
fn a_diff_has_the_background_roles_and_the_word_roles() {
    let mut state = themed("dark", Colors::TrueColor);
    call(
        &mut state,
        "t1",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/a.txt", WORK_DIFF, WORK_DIFF_NEW)],
    );

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "let port = 80;");
    // The removed line has the role `diff_removed_background`, and its
    // changed words have `diff_removed_word_background`.
    assert_eq!(buffer[(x + 14, y)].bg, Color::Rgb(0x48, 0x18, 0x20));
    let removed = find(buffer, "80;");
    assert_eq!(buffer[removed].bg, Color::Rgb(0x7a, 0x26, 0x30), "80");
    assert_eq!(buffer[(x, y)].bg, Color::Rgb(0x48, 0x18, 0x20), "let");
    let (x, y) = find(buffer, "let port = 8080;");
    let added = find(buffer, "8080;");
    assert_eq!(buffer[added].bg, Color::Rgb(0x24, 0x64, 0x2f), "8080");
    assert_eq!(buffer[(x, y)].bg, Color::Rgb(0x14, 0x38, 0x1c), "let");
}

// Scenario: themes > Role values of the terminal theme > Added line in the terminal theme
#[test]
fn an_added_line_is_green_on_the_default_background_in_the_terminal_theme() {
    let mut state = themed("terminal", Colors::TrueColor);
    call(
        &mut state,
        "t1",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/a.txt", "a\n", "b\n")],
    );

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "+ b");
    assert_eq!(buffer[(x, y)].fg, Color::Green);
    assert_eq!(buffer[(x, y)].bg, Color::Reset);
}

// Scenario: tool-calls > Syntax colour of a diff > Rust file
#[test]
fn the_extension_of_a_diff_path_gives_its_syntax_colours() {
    let mut state = themed("terminal", Colors::TrueColor);
    state.update(Event::Resize {
        columns: 60,
        rows: 20,
    });
    call(
        &mut state,
        "t1",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/a.rs", "", "let x = \"a\";\n")],
    );

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "let x");
    let keyword = buffer[(x, y)].fg;
    let string = buffer[find(buffer, "\"a\"")].fg;
    assert_ne!(keyword, string);
    assert_eq!(keyword, Color::LightMagenta, "syntax_keyword");
    assert_eq!(string, Color::LightGreen, "syntax_string");
}

// Scenario: tool-calls > Syntax colour of a diff > Unknown extension
#[test]
fn a_diff_with_an_unknown_extension_has_no_syntax_colour() {
    let mut state = themed("terminal", Colors::TrueColor);
    call(
        &mut state,
        "t1",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/data.xyz", "", "let x = \"a\";\n")],
    );

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "let x");
    for dx in 0..12 {
        assert_eq!(buffer[(x + dx, y)].fg, Color::Green, "column {dx}");
    }
}

// Scenario: themes > Syntax highlight > Keyword and string
#[test]
fn a_rust_block_colours_a_keyword_and_a_string() {
    let mut state = themed("dark", Colors::TrueColor);
    agent(&mut state, "```rust\nlet s = \"a\";\n```");

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "let s");
    assert_eq!(
        buffer[(x, y)].fg,
        Color::Rgb(0xd6, 0x8c, 0xf0),
        "syntax_keyword"
    );
    assert_eq!(
        buffer[find(buffer, "\"a\"")].fg,
        Color::Rgb(0x8c, 0xef, 0x96),
        "syntax_string"
    );
}

// Scenario: themes > Syntax highlight > Unknown language
#[test]
fn a_block_with_an_unknown_language_has_the_colour_of_text() {
    let mut state = themed("dark", Colors::TrueColor);
    agent(&mut state, "```brainfuck\nlet s = \"a\";\n```");

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "let s");
    for dx in 0.."let s = \"a\";".len() as u16 {
        assert_eq!(
            buffer[(x + dx, y)].fg,
            Color::Rgb(0xd4, 0xd4, 0xd4),
            "column {dx}"
        );
    }
}

fn terminal_call(state: &mut State, output: &[u8]) {
    call(
        state,
        "t1",
        "Run",
        ToolStatus::Completed,
        vec![ToolContent::Terminal("term1".into())],
    );
    state.update(update(SessionUpdate::Terminal(TerminalUpdate {
        id: "term1".into(),
        ..TerminalUpdate::default()
    })));
    state.update(update(SessionUpdate::TerminalOutput {
        id: "term1".into(),
        data: output.to_vec(),
    }));
}

// Scenario: content-safety > Colour and style in terminal output > Red text
#[test]
fn terminal_output_draws_ansi_red_then_the_default_colour() {
    let mut state = themed("terminal", Colors::TrueColor);
    terminal_call(&mut state, b"\x1b[31mFAIL\x1b[0m ok\n");

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "FAIL ok");
    assert_eq!(buffer[(x, y)].fg, Color::Red);
    assert_eq!(buffer[(x + 3, y)].fg, Color::Red);
    assert_eq!(buffer[(x + 5, y)].fg, Color::Reset);
}

// Scenario: content-safety > Colour and style in terminal output > Style table
#[test]
fn terminal_output_follows_the_depth_of_the_colours() {
    let truecolor = |theme: &str, colors: Colors| {
        let mut state = themed(theme, colors);
        terminal_call(&mut state, b"\x1b[38;2;255;0;0mX\x1b[0m\n");
        let terminal = draw(&state);
        let buffer = terminal.backend().buffer();
        let (_, y) = find(buffer, "X");
        let x = (0..60)
            .find(|x| buffer[(*x, y)].symbol() == "X")
            .expect("the X");
        (buffer[(x, y)].fg, buffer[(x, y)].modifier)
    };
    assert_eq!(
        truecolor("dark", Colors::TrueColor).0,
        Color::Rgb(255, 0, 0)
    );
    assert_eq!(truecolor("dark", Colors::Ansi256).0, Color::Indexed(196));
    assert_eq!(truecolor("dark", Colors::Ansi16).0, Color::LightRed);
    assert_eq!(truecolor("dark", Colors::None).0, Color::Reset);
    // The theme `terminal` writes no RGB colour at any depth.
    assert_eq!(truecolor("terminal", Colors::TrueColor).0, Color::LightRed);
}

// Scenario: themes > Colours of the terminal theme > No RGB with true colour
#[test]
fn the_terminal_theme_writes_no_rgb_and_no_palette_sequence() {
    let mut state = themed("terminal", Colors::TrueColor);
    agent(&mut state, "```rust\nlet s = \"a\";\n```");
    call(
        &mut state,
        "t1",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/a.rs", "let a = 1;\n", "let a = 2;\n")],
    );
    terminal_call(&mut state, b"\x1b[38;2;1;2;3mX\x1b[38;5;99mY\n");
    let mut frames = vec![lott_tui::encode_buffer(draw(&state).backend().buffer())];
    send(&mut state, "/theme");
    frames.push(lott_tui::encode_buffer(draw(&state).backend().buffer()));

    let mut colour_sequences = 0;
    for bytes in frames {
        for parameters in sgr_parameters(&bytes) {
            for pair in parameters.windows(2) {
                assert!(
                    !(matches!(pair[0], 38 | 48) && matches!(pair[1], 2 | 5)),
                    "no RGB or palette sequence: {parameters:?}"
                );
            }
            colour_sequences += parameters
                .iter()
                .filter(|p| matches!(**p, 30..=37 | 40..=47 | 90..=97 | 100..=107))
                .count();
        }
    }
    assert!(colour_sequences > 0, "the frames have ANSI colours");
}

// Scenario: themes > Built-in themes > Default theme on a truecolor terminal
#[test]
fn with_no_theme_setting_a_truecolor_terminal_gets_no_rgb_and_no_canvas() {
    let mut state = state_with(|_| {});
    state.set_colour_environment(ColourEnvironment {
        colorterm: Some("truecolor".into()),
        ..ColourEnvironment::default()
    });
    agent(&mut state, "A reply with no colour of its own.");
    terminal_call(&mut state, b"\x1b[38;2;255;0;0mX\x1b[0m\n");
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();

    assert_eq!(state.theme().name(), "terminal");
    for cell in buffer.content() {
        assert!(
            !matches!(cell.fg, Color::Rgb(..) | Color::Indexed(_)),
            "no RGB or palette foreground: {:?}",
            cell.fg
        );
        assert!(
            !matches!(cell.bg, Color::Rgb(..) | Color::Indexed(_)),
            "no RGB or palette background: {:?}",
            cell.bg
        );
    }
    // The terminal output of 24-bit red is drawn in the ANSI red.
    let (x, y) = find(buffer, "X");
    assert_eq!(buffer[(x, y)].fg, Color::LightRed);
}

// Scenario: themes > No colour > No colour sequence
#[test]
fn no_colour_writes_no_colour_parameter_and_keeps_reverse_video() {
    let mut state = themed("dark", Colors::None);
    agent(&mut state, "```rust\nlet s = \"a\";\n```");
    call(&mut state, "t1", "Run", ToolStatus::Failed, Vec::new());
    call(
        &mut state,
        "t2",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/a.rs", "let a = 1;\n", "let a = 2;\n")],
    );
    let frame = draw(&state);
    let mut bytes = lott_tui::encode_buffer(frame.backend().buffer());
    send(&mut state, "/theme");
    let picker = draw(&state);
    bytes.extend(lott_tui::encode_buffer(picker.backend().buffer()));

    for parameters in sgr_parameters(&bytes) {
        for parameter in &parameters {
            assert!(
                !matches!(parameter, 30..=49 | 90..=107),
                "no colour parameter: {parameters:?}"
            );
        }
    }
    let buffer = picker.backend().buffer();
    // The picker selects the theme in effect.
    let (x, y) = find(buffer, "dark");
    assert!(buffer[(x, y)].modifier.contains(Modifier::REVERSED));
    assert!(
        !buffer[find(buffer, "light")]
            .modifier
            .contains(Modifier::REVERSED)
    );
}

fn viewer_with_match(theme: &str) -> Buffer {
    let mut state = themed(theme, Colors::TrueColor);
    agent(&mut state, "alpha port beta port");
    press(&mut state, "f3");
    press(&mut state, "/");
    for c in "port".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    press(&mut state, "enter");
    draw(&state).backend().buffer().clone()
}

// Scenario: themes > Role values of the terminal theme > Search match in the terminal theme
#[test]
fn a_match_is_black_on_yellow_in_the_terminal_theme() {
    let buffer = viewer_with_match("terminal");
    let (x, y) = find(&buffer, "port");
    let current = &buffer[(x, y)];
    let other = &buffer[(x + 10, y)];
    assert_eq!(buffer[(x + 10, y)].symbol(), "p");
    assert_eq!(
        other.bg,
        Color::Yellow,
        "a match that is not the current one"
    );
    assert_eq!(other.fg, Color::Black);
    assert_eq!(current.bg, Color::Cyan, "the current match");
    assert_eq!(current.fg, Color::Black);
}

/// The colour of the selection bar of the sheet: the role `accent`.
fn border_colour(state: &State) -> Color {
    let terminal = draw(state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "▌");
    buffer[(x, y)].fg
}

// Scenario: themes > Theme picker > Live preview
#[test]
fn the_screen_shows_the_selected_theme_at_once() {
    let mut state = themed("terminal", Colors::TrueColor);
    send(&mut state, "/theme");
    assert_eq!(border_colour(&state), Color::Cyan, "accent of terminal");
    press(&mut state, "down");
    press(&mut state, "down");
    assert_eq!(
        border_colour(&state),
        Color::Rgb(0x00, 0x66, 0xb8),
        "accent of light"
    );
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    assert!(
        rows(buffer).iter().any(|row| row.contains("light")),
        "the picker stays open"
    );
}

// Scenario: themes > Theme picker > Cancel the picker
#[test]
fn escape_shows_the_theme_from_before_the_picker() {
    let mut state = themed("terminal", Colors::TrueColor);
    send(&mut state, "/theme");
    press(&mut state, "down");
    press(&mut state, "down");
    press(&mut state, "esc");
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    assert!(
        !rows(buffer)
            .iter()
            .any(|row| row.contains("light-colorblind"))
    );
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Theme picker > Keep a theme
#[test]
fn enter_closes_the_picker_and_the_footer_tells_how_to_keep_the_theme() {
    let mut state = themed("terminal", Colors::TrueColor);
    send(&mut state, "/theme");
    press(&mut state, "down");
    press(&mut state, "down");
    press(&mut state, "enter");
    let terminal = draw(&state);
    let screen = rows(terminal.backend().buffer());
    assert!(
        screen
            .last()
            .unwrap()
            .contains("Set ui.theme = \"light\" in the configuration to keep it"),
        "{screen:?}"
    );
}

// Scenario: themes > Theme by name > Theme from the slash command
#[test]
fn the_slash_command_shows_the_theme_on_the_screen() {
    let mut state = themed("terminal", Colors::TrueColor);
    agent(&mut state, "hello");
    call(&mut state, "t1", "Run it", ToolStatus::Failed, Vec::new());
    send(&mut state, "/theme dark-colorblind");
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "✗");
    // The role `error` of the theme `dark-colorblind` is orange.
    assert_eq!(buffer[(x, y)].fg, Color::Rgb(0xff, 0xa0, 0x5a));
}

// Scenario: themes > Redraw after a theme change > Theme from a reload
#[test]
fn a_reload_with_a_new_theme_draws_each_cell_again_with_its_colours() {
    let mut state = themed("terminal", Colors::TrueColor);
    agent(&mut state, "hello");
    call(&mut state, "t1", "Run it", ToolStatus::Failed, Vec::new());
    let before = state.redraws();
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.ui.colors = Colors::TrueColor;
    settings.ui.theme = Some("light".into());
    state.apply_reload(settings, Vec::new(), None);

    assert!(state.redraws() > before, "the loop draws every cell again");
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let light: Vec<Color> = [
        (0x1f, 0x1f, 0x1f),
        (0x59, 0x59, 0x59),
        (0x00, 0x66, 0xb8),
        (0xc4, 0x24, 0x1c),
        (0x6b, 0x6b, 0x6b),
        (0x1a, 0x7f, 0x37),
        // The role `user` of the keys in the hints of the footer.
        (0x00, 0x00, 0x00),
    ]
    .into_iter()
    .map(|(r, g, b)| Color::Rgb(r, g, b))
    .chain([Color::Reset])
    .collect();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            assert!(
                light.contains(&cell.fg),
                "fg of ({x},{y}) {:?}: {:?}",
                cell.symbol(),
                cell.fg
            );
            assert!(light.contains(&cell.bg), "bg of ({x},{y}): {:?}", cell.bg);
        }
    }
}

// Requirement: themes > Colour depth (the environment of the terminal)
#[test]
fn the_environment_of_the_terminal_gives_the_depth_and_the_background() {
    let mut state = state_with(|settings| settings.ui.theme = Some("terminal".into()));
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some((255, 255, 255)),
        colorfgbg: None,
        colorterm: Some("truecolor".into()),
        term: Some("xterm-256color".into()),
    });
    assert_eq!(
        state.colour_depth(),
        lott_core::theme::Depth::Ansi16,
        "the terminal theme"
    );
    assert_eq!(
        state
            .theme()
            .value(lott_core::theme::Role::UserBackground)
            .colour,
        lott_core::theme::Colour::Ansi(7)
    );
}

// Requirement: themes > Role values of the terminal theme (the black text is for the theme terminal only)
#[test]
fn a_custom_theme_with_an_ansi_match_colour_keeps_the_text_role() {
    let mut state = state_with(|settings| {
        settings.ui.theme = Some("sea".into());
        settings.ui.colors = Colors::TrueColor;
    });
    state.set_theme_files(vec![custom(
        "sea",
        "dark",
        &[("match_background", "yellow"), ("text", "#eeeeee")],
    )]);
    agent(&mut state, "alpha port beta");
    press(&mut state, "f3");
    press(&mut state, "/");
    for c in "port".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    press(&mut state, "enter");
    press(&mut state, "n");
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let cell = &buffer[find(buffer, "port")];
    assert_ne!(cell.fg, Color::Black);
    assert_eq!(cell.fg, Color::Rgb(0xee, 0xee, 0xee));
}

// Scenario: themes > Syntax highlight > Language table
#[test]
fn each_language_of_the_table_colours_a_token_with_its_syntax_role() {
    let keyword = Color::LightMagenta;
    let string = Color::LightGreen;
    let number = Color::LightCyan;
    // The label, the code, the token and the colour of its role in the theme
    // `terminal` on a dark background.
    let samples: [(&str, &str, &str, Color); 17] = [
        ("rust", "fn main() { let s = \"a\"; }", "let", keyword),
        ("python", "def f(): return \"a\"", "def", keyword),
        ("js", "const s = \"a\"; function f() {}", "const", keyword),
        ("ts", "const s: string = \"a\";", "const", keyword),
        ("go", "func main() { s := \"a\" }", "func", keyword),
        ("c", "int main() { return 0; }", "return", keyword),
        ("cpp", "int main() { return 0; }", "return", keyword),
        (
            "java",
            "public class A { String s = \"a\"; }",
            "class",
            keyword,
        ),
        ("json", "{\"a\": 1, \"b\": true}", "1", number),
        ("toml", "[t]\na = \"b\"\nn = 1", "\"b\"", string),
        ("yaml", "a: \"b\"\nn: 1", "\"b\"", string),
        ("md", "# Title\n**bold** `code`", "Title", keyword),
        ("bash", "if true; then echo \"a\"; fi", "then", keyword),
        ("html", "<a href=\"x\">t</a>", "\"x\"", string),
        (
            "css",
            "@media screen { a { margin: 0; } }",
            "media",
            keyword,
        ),
        ("sql", "SELECT a FROM t WHERE b = 'x';", "SELECT", keyword),
        ("diff", "@@ -1 +1 @@\n-a\n+b", "@@", number),
    ];
    for (label, code, token, expected) in samples {
        let mut state = themed("terminal", Colors::TrueColor);
        agent(&mut state, &format!("```{label}\n{code}\n```"));
        let terminal = draw(&state);
        let buffer = terminal.backend().buffer();
        let first = code
            .lines()
            .find(|line| line.contains(token))
            .expect("a line with the token");
        let (x, y) = find(buffer, first);
        let at = first.find(token).expect("the token");
        let column = u16::try_from(first[..at].chars().count()).unwrap();
        assert_eq!(
            buffer[(x + column, y)].fg,
            expected,
            "the token {token:?} of {label}"
        );
    }
}

// ---- The Block look of a user message and the rows of the live area ----

/// A state at 16 colours with the theme `terminal` on a `dark` or `light` terminal.
fn ansi16_on(background: (u8, u8, u8)) -> State {
    let mut state = themed("terminal", Colors::Ansi16);
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some(background),
        ..ColourEnvironment::default()
    });
    state
}

/// The bytes of the frame, and the check that they have no RGB and no palette colour.
fn ansi_only_bytes(state: &State) -> Vec<u8> {
    let bytes = lott_tui::encode_buffer(draw(state).backend().buffer());
    for parameters in sgr_parameters(&bytes) {
        for pair in parameters.windows(2) {
            assert!(
                !(matches!(pair[0], 38 | 48) && matches!(pair[1], 2 | 5)),
                "no RGB or palette sequence: {parameters:?}"
            );
        }
    }
    bytes
}

/// Make the session busy, so that a prompt waits in the queue.
fn run(state: &mut State) {
    state.update(update(SessionUpdate::State(StateReport {
        state: ReportedState::Running,
        stop_reason: None,
        background: None,
    })));
}

// Scenario: transcript > Look of a user message > Block at 16 colours
#[test]
fn the_block_uses_only_ansi_colours_at_16_colours() {
    let mut state = ansi16_on((0, 0, 0));
    send(&mut state, "hi");

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (_, y) = find(buffer, "hi");
    for x in 0..=59 {
        assert_eq!(buffer[(x, y)].bg, Color::DarkGray, "column {x}");
    }
    ansi_only_bytes(&state);
}

// Scenario: transcript > Look of a user message > Block with no colour
#[test]
fn the_block_has_no_plane_and_bold_text_with_no_colour() {
    let mut state = themed("dark", Colors::None);
    send(&mut state, "hi");

    let bytes = lott_tui::encode_buffer(draw(&state).backend().buffer());
    for parameters in sgr_parameters(&bytes) {
        for parameter in &parameters {
            assert!(
                !matches!(parameter, 40..=49 | 100..=107),
                "no background parameter: {parameters:?}"
            );
        }
    }
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "hi");
    assert!(buffer[(x, y)].modifier.contains(Modifier::BOLD));
    assert!(buffer[(x + 1, y)].modifier.contains(Modifier::BOLD));
}

// Scenario: transcript > Half rows of a user message > Half rows at 16 colours
#[test]
fn the_half_rows_use_the_ansi_plane_colour() {
    let mut state = ansi16_on((0, 0, 0));
    send(&mut state, "hi");

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (_, y) = find(buffer, "hi");
    for (row, glyph) in [(y - 1, "▄"), (y + 1, "▀")] {
        for x in 0..=59 {
            assert_eq!(buffer[(x, row)].symbol(), glyph, "({x}, {row})");
            assert_eq!(buffer[(x, row)].fg, Color::DarkGray, "({x}, {row})");
        }
    }
    ansi_only_bytes(&state);
}

/// A user message `b` between the agent messages `a` and `c`.
fn between_agent_messages(state: &mut State) {
    agent(state, "a");
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::User,
        id: Some("u1".into()),
        block: ContentBlock::Text("b".into()),
    }));
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: Some("a2".into()),
        block: ContentBlock::Text("c".into()),
    }));
}

// Scenario: transcript > Half rows of a user message > Half rows with no colour
#[test]
fn the_half_rows_are_empty_rows_with_no_colour() {
    let mut state = themed("dark", Colors::None);
    between_agent_messages(&mut state);

    let rows = rows(draw(&state).backend().buffer());
    assert_eq!(rows[0], " ◇  a");
    assert_eq!(rows[1], "");
    assert_eq!(rows[2], " »  b");
    assert_eq!(rows[3], "");
    assert_eq!(rows[4], " ◇  c");
    assert!(
        rows.iter()
            .all(|row| !row.contains('▄') && !row.contains('▀')),
        "{rows:#?}"
    );
}

/// The queue of one prompt `a` while the session is busy.
fn queue_one(state: &mut State) {
    run(state);
    send(state, "a");
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Queue rows at 16 colours
#[test]
fn the_queue_rows_use_only_ansi_colours_at_16_colours() {
    let mut state = ansi16_on((255, 255, 255));
    queue_one(&mut state);

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let y = rows(buffer)
        .iter()
        .position(|row| row.contains("queued"))
        .expect("a queue row") as u16;
    for x in 0..=59 {
        assert_eq!(buffer[(x, y)].bg, Color::Gray, "column {x}");
    }
    ansi_only_bytes(&state);
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Queue rows with no colour
#[test]
fn the_queue_rows_have_no_plane_with_no_colour() {
    let mut state = themed("dark", Colors::None);
    queue_one(&mut state);

    let bytes = lott_tui::encode_buffer(draw(&state).backend().buffer());
    for parameters in sgr_parameters(&bytes) {
        for parameter in &parameters {
            assert!(
                !matches!(parameter, 40..=49 | 100..=107),
                "no background parameter: {parameters:?}"
            );
        }
    }
    let rows = rows(draw(&state).backend().buffer());
    assert!(
        rows.iter()
            .any(|row| row.starts_with(" »  a") && row.ends_with("queued · Alt+Up edit")),
        "{rows:#?}"
    );
}

// Scenario: transcript > Look of a user message > Block at 16 colours
// Requirement: themes > Contrast: the icon of a user message is on its plane.
#[test]
fn the_user_icon_has_the_contrast_of_the_text_on_the_plane() {
    let mut state = state_with(|settings| {
        settings.ui.theme = Some("sea".into());
        settings.ui.colors = Colors::TrueColor;
    });
    state.set_theme_files(vec![custom(
        "sea",
        "dark",
        &[("user", "#aaaaaa"), ("user_background", "#888888")],
    )]);
    send(&mut state, "hi");

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let (x, y) = find(buffer, "hi");
    assert_ne!(buffer[(x, y)].fg, Color::Rgb(0xaa, 0xaa, 0xaa));
    assert_eq!(buffer[(1, y)].fg, buffer[(x, y)].fg);
    assert_eq!(buffer[(1, y)].bg, Color::Rgb(0x88, 0x88, 0x88));
}

// Scenario: tool-calls > Body of a tool row > Body at 16 colours
#[test]
fn body_at_16_colours() {
    let mut state = ansi16_on((0, 0, 0));
    call(
        &mut state,
        "t1",
        "Edit a.txt",
        ToolStatus::Completed,
        vec![diff("/work/a.txt", "a\nb\nc", "a\nB\nc\nd")],
    );
    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();
    let all = rows(buffer);
    let tool_row = all
        .iter()
        .position(|row| row.contains("Edit a.txt"))
        .unwrap_or_else(|| panic!("no tool row in {all:?}"));
    let body: Vec<&String> = all[tool_row + 1..]
        .iter()
        .take_while(|row| row.is_empty() || row.starts_with(' '))
        .filter(|row| !row.is_empty())
        .collect();
    assert!(body.len() >= 4, "{body:?}");
    for row in body {
        assert!(row.starts_with("      "), "column 6 or deeper: {row:?}");
    }
    ansi_only_bytes(&state);
}

// Scenario: themes > Planes of the fixed themes > Band of a request in a fixed theme
#[test]
fn band_of_a_request_in_a_fixed_theme() {
    use lott_core::model::{OptionKind, PendingRequest, PermissionOption, RequestKind};
    let mut state = themed("dark", Colors::TrueColor);
    call(
        &mut state,
        "t1",
        "Edit a.rs",
        ToolStatus::Pending,
        Vec::new(),
    );
    state.update(update(SessionUpdate::RequestWaiting(PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            details: None,
            tool_call: Some("t1".into()),
            options: vec![PermissionOption {
                id: "y".into(),
                name: "Yes".into(),
                kind: OptionKind::AllowOnce,
            }],
        },
    })));

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();

    let (_, title) = find(buffer, "Permission");
    let plane = Color::Rgb(0x2a, 0x24, 0x16);
    // The plane starts in column 3 and the last column stays empty.
    for x in 3..buffer.area.width - 1 {
        assert_eq!(buffer[(x, title)].bg, plane, "column {x} of the title row");
    }
    let (x, text) = find(buffer, "asks to use");
    assert_eq!(buffer[(x, text)].bg, plane, "the text row");
}

// Scenario: themes > No plane for code and diffs in the terminal theme > Code block in the terminal theme
#[test]
fn code_block_in_the_terminal_theme() {
    let mut state = themed("terminal", Colors::TrueColor);
    agent(&mut state, "```rust\nfn main() {}\n```");
    call(
        &mut state,
        "t1",
        "Edit a",
        ToolStatus::Completed,
        vec![diff("/work/a.txt", "a\n", "b\n")],
    );

    let terminal = draw(&state);
    let buffer = terminal.backend().buffer();

    let (x, y) = find(buffer, "fn main");
    assert_eq!(buffer[(x, y)].bg, Color::Reset, "the code block");
    let (x, y) = find(buffer, "+ b");
    assert_eq!(buffer[(x, y)].bg, Color::Reset, "the added line");
    let (x, y) = find(buffer, "- a");
    assert_eq!(buffer[(x, y)].bg, Color::Reset, "the removed line");
}
