//! The shared primitives of the visual identity: the gutter row, the fact at
//! the right edge, the selected row, the list columns, the title rule of a
//! sheet, the band, the note mark, the canvas, the fade and the one spinner
//! clock. Each test draws a primitive on a buffer in memory.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::icons::{Icon, IconEnvironment};
use lott_core::model::{
    CompactionStatus, ContentBlock, Field, MessageKind, NoteKind, ReportedState, SessionEvent,
    SessionUpdate, StateReport, ToolCallId, ToolCallUpdate, ToolStatus,
};
use lott_core::settings::{Colors, Icons, Settings};
use lott_core::{AgentEvent, Event, State};
use lott_tui::{Band, BandKind, GutterRow, band_lines, gutter_line, list_columns, note_lines};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

fn state_with(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(Vec::new());
    state
}

/// The theme `duet` at the depth `truecolor` on a dark background.
fn duet() -> State {
    state_with(|settings| {
        settings.ui.theme = Some("duet".into());
        settings.ui.colors = Colors::TrueColor;
    })
}

fn ascii() -> State {
    state_with(|settings| settings.ui.ascii = true)
}

/// `lines` drawn on a buffer of `width` columns.
fn buffer(lines: &[Line<'static>], width: u16) -> Buffer {
    let height = u16::try_from(lines.len()).unwrap();
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height.max(1)));
    for (y, line) in lines.iter().enumerate() {
        buffer.set_line(0, u16::try_from(y).unwrap(), line, width);
    }
    buffer
}

fn cells(buffer: &Buffer, y: u16) -> Vec<String> {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol().to_owned())
        .collect()
}

fn text(buffer: &Buffer, y: u16) -> String {
    cells(buffer, y).concat()
}

/// The column of the first cell of `needle` in row `y`.
fn column_of(buffer: &Buffer, y: u16, needle: &str) -> usize {
    let row = text(buffer, y);
    let byte = row
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} in {row:?}"));
    row[..byte].chars().count()
}

fn plain(text: &str) -> Vec<Span<'static>> {
    vec![Span::raw(text.to_owned())]
}

// Scenario: app-shell > Gutter and text column > Text column at 80 columns
#[test]
fn the_text_of_a_row_is_in_columns_4_to_78_and_column_79_is_empty() {
    let state = state_with(|_| {});
    let message = "x".repeat(200);
    let lines: Vec<Line<'static>> = message
        .as_bytes()
        .chunks(75)
        .map(|chunk| {
            gutter_line(
                &state,
                GutterRow {
                    text: plain(std::str::from_utf8(chunk).unwrap()),
                    ..GutterRow::default()
                },
                80,
            )
        })
        .collect();
    let drawn = buffer(&lines, 80);
    for y in 0..3 {
        let row = cells(&drawn, y);
        assert!(row[..4].iter().all(|cell| cell == " "), "gutter of row {y}");
        assert_eq!(row[4], "x", "row {y} starts in column 4");
        assert_eq!(row[79], " ", "column 79 of row {y} is empty");
    }
    assert!(cells(&drawn, 0)[4..79].iter().all(|cell| cell == "x"));
}

// Scenario: app-shell > Gutter and text column > Gutter of a user message
#[test]
fn the_icon_is_in_column_1_and_the_text_starts_in_column_4() {
    let state = state_with(|_| {});
    let line = gutter_line(
        &state,
        GutterRow {
            icon: Some(Span::raw(Icon::User.glyph(state.icon_form()))),
            text: plain("hi"),
            ..GutterRow::default()
        },
        80,
    );
    let row = cells(&buffer(&[line], 80), 0);
    assert_eq!(row[0], " ");
    assert_eq!(row[1], "»");
    assert_eq!(row[2..4], [" ", " "]);
    assert_eq!(row[4..6], ["h", "i"]);
}

// Scenario: icons > Width of an icon > Space after a gutter icon
#[test]
fn the_cell_after_a_nerd_font_icon_is_a_space() {
    let mut state = state_with(|settings| settings.ui.icons = Icons::Nerd);
    state.set_icon_environment(IconEnvironment::default());
    let line = gutter_line(
        &state,
        GutterRow {
            icon: Some(Span::raw(Icon::Agent.glyph(state.icon_form()))),
            text: plain("ok"),
            ..GutterRow::default()
        },
        80,
    );
    let row = cells(&buffer(&[line], 80), 0);
    assert_eq!(row[1], "\u{F167A}");
    assert_eq!(row[2], " ");
    assert_eq!(row[4], "o", "the text starts in column 4");
}

// Scenario: app-shell > Facts at the right edge > Time of a user message
#[test]
fn a_fact_ends_in_the_column_before_the_last() {
    let state = state_with(|_| {});
    let line = gutter_line(
        &state,
        GutterRow {
            text: plain("fix the failing parser test"),
            fact: Some(Span::raw("14:02")),
            ..GutterRow::default()
        },
        80,
    );
    let drawn = buffer(&[line], 80);
    assert_eq!(column_of(&drawn, 0, "14:02"), 74);
    assert_eq!(cells(&drawn, 0)[79], " ");
}

// Scenario: app-shell > Facts at the right edge > Long text and a fact
#[test]
fn a_long_text_ends_with_an_ellipsis_and_the_fact_stays() {
    let state = state_with(|_| {});
    let line = gutter_line(
        &state,
        GutterRow {
            text: plain(&"w".repeat(100)),
            fact: Some(Span::raw("✓ 4.3s")),
            ..GutterRow::default()
        },
        40,
    );
    let drawn = buffer(&[line], 40);
    let row = cells(&drawn, 0);
    assert_eq!(row[33..39].concat(), "✓ 4.3s");
    assert_eq!(row[39], " ");
    let words = row[4..33].concat();
    assert!(words.trim_end().ends_with('…'), "{words:?}");
    assert!(
        words.ends_with("  "),
        "2 columns before the fact: {words:?}"
    );
}

/// The palette rows as a list: the first row is selected after one `Down`.
fn palette_rows(state: &State, selected: usize, width: u16) -> Vec<Line<'static>> {
    let rows = [
        vec![
            "New session".to_owned(),
            "/new".to_owned(),
            "Ctrl+N".to_owned(),
        ],
        vec![
            "List sessions".to_owned(),
            "/sessions".to_owned(),
            "Alt+L".to_owned(),
        ],
        vec!["Quit".to_owned(), "/quit".to_owned(), "Ctrl+Q".to_owned()],
    ];
    list_columns(state, &rows, width)
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            if index == selected {
                lott_tui::selected_line(state, row, width)
            } else {
                gutter_line(state, row, width)
            }
        })
        .collect()
}

// Scenario: app-shell > Selected row > Selected row of the palette
#[test]
fn only_the_selected_row_has_the_selection_bar() {
    let state = duet();
    let drawn = buffer(&palette_rows(&state, 1, 60), 60);
    let bars: Vec<u16> = (0..3).filter(|y| cells(&drawn, *y)[0] == "▌").collect();
    assert_eq!(bars, [1]);
    // The bar has the role `accent`, and the row the selection roles.
    assert_eq!(drawn[(0, 1)].fg, Color::Rgb(0x3f, 0xd6, 0xa0));
    assert_eq!(drawn[(1, 1)].bg, Color::Rgb(0x24, 0x27, 0x2c));
    assert_eq!(drawn[(58, 1)].bg, Color::Rgb(0x24, 0x27, 0x2c));
    assert_eq!(
        drawn[(59, 1)].bg,
        Color::Reset,
        "the last column stays empty"
    );
}

// Scenario: accessibility > Colour is never the only signal > Selected row without colour
#[test]
fn the_selection_bar_shows_with_no_colour() {
    let state = state_with(|settings| settings.ui.colors = Colors::None);
    let drawn = buffer(&palette_rows(&state, 1, 60), 60);
    assert_eq!(cells(&drawn, 1)[0], "▌");
    assert_eq!(cells(&drawn, 0)[0], " ");
    assert_eq!(cells(&drawn, 2)[0], " ");
}

// Scenario: app-shell > Columns of a list > Columns of the palette
#[test]
fn the_parts_of_the_rows_of_a_list_are_in_aligned_columns() {
    let state = state_with(|_| {});
    let drawn = buffer(&palette_rows(&state, 9, 60), 60);
    assert_eq!(
        column_of(&drawn, 0, "/new"),
        column_of(&drawn, 1, "/sessions")
    );
    let end = |y: u16, key: &str| column_of(&drawn, y, key) + key.chars().count();
    assert_eq!(
        end(0, "Ctrl+N"),
        59,
        "the key ends in the column before the last"
    );
    assert_eq!(end(0, "Ctrl+N"), end(1, "Alt+L"));
    // Two spaces at least between two columns.
    assert_eq!(column_of(&drawn, 0, "/new"), 4 + "List sessions".len() + 2);
}

// Requirement: app-shell > Columns of a list (a first column that does not fit)
#[test]
fn the_first_column_ends_with_an_ellipsis_when_the_columns_do_not_fit() {
    let state = state_with(|_| {});
    let drawn = buffer(&palette_rows(&state, 9, 30), 30);
    let row = text(&drawn, 1);
    assert!(row.contains("…  /sessions"), "{row:?}");
    assert!(row.trim_end().ends_with("Alt+L"), "{row:?}");
}

// Scenario: app-shell > Sheets > Title rule of the palette
#[test]
fn the_title_rule_has_the_title_and_the_fact() {
    let state = state_with(|_| {});
    let drawn = buffer(
        &[lott_tui::title_rule(
            &state,
            "Commands",
            Some("9 of 54"),
            80,
        )],
        80,
    );
    let row = text(&drawn, 0);
    assert!(row.starts_with("── Commands "), "{row:?}");
    assert!(row.ends_with(" 9 of 54 ──"), "{row:?}");
    assert_eq!(row.chars().count(), 80);
    assert!(!row.contains("   "), "the rule fills the row: {row:?}");
}

// Scenario: app-shell > Sheets > Title rule with no fact
#[test]
fn the_title_rule_with_no_fact_fills_the_row_with_the_line() {
    let state = state_with(|_| {});
    let drawn = buffer(&[lott_tui::title_rule(&state, "Status", None, 80)], 80);
    let row = cells(&drawn, 0);
    assert_eq!(row[..10].concat(), "── Status ");
    assert!(
        row[10..].iter().all(|cell| cell == "─"),
        "{:?}",
        row[10..].concat()
    );
}

// Scenario: app-shell > Sheets > Title rule in ASCII
#[test]
fn the_title_rule_in_ascii_draws_hyphens() {
    let state = ascii();
    let drawn = buffer(&[lott_tui::title_rule(&state, "Commands", None, 40)], 40);
    let row = text(&drawn, 0);
    assert!(row.starts_with("-- Commands "), "{row:?}");
    assert!(row.is_ascii());
}

fn permission_band() -> Band {
    Band {
        kind: BandKind::Request(Icon::Permission),
        title: "Permission · Edit src/parser.rs".into(),
        fact: Some("1 of 1".into()),
        rows: vec![Line::from("The agent asks to change a file.")],
    }
}

// Scenario: app-shell > Dialog bands > Band of a permission request
#[test]
fn the_title_row_of_a_band_has_the_bar_the_icon_the_title_and_the_position() {
    let state = state_with(|_| {});
    let lines = band_lines(&state, &permission_band(), 80);
    let drawn = buffer(&lines, 80);
    let title = cells(&drawn, 0);
    assert_eq!(title[0], "▌");
    assert_eq!(title[1], "⚑");
    assert_eq!(column_of(&drawn, 0, "Permission · Edit src/parser.rs"), 4);
    assert!(text(&drawn, 0).trim_end().ends_with("1 of 1"));
    assert_eq!(title[78], "1");
    // Each row has the bar, and the last row is empty.
    let last = u16::try_from(lines.len() - 1).unwrap();
    for y in 0..=last {
        assert_eq!(cells(&drawn, y)[0], "▌", "row {y}");
    }
    assert_eq!(text(&drawn, last).trim(), "▌");
}

// Scenario: app-shell > Dialog bands > Band of a confirmation
#[test]
fn a_confirmation_band_has_a_bar_in_the_role_border_focus_and_no_icon() {
    let state = duet();
    let band = Band {
        kind: BandKind::Other,
        title: "Close session".into(),
        fact: None,
        rows: vec![Line::from("Close this session? It still works.")],
    };
    let drawn = buffer(&band_lines(&state, &band, 60), 60);
    assert_eq!(column_of(&drawn, 0, "Close session"), 4);
    assert_eq!(
        column_of(&drawn, 1, "Close this session? It still works."),
        4
    );
    assert_eq!(cells(&drawn, 0)[1], " ", "no icon");
    // The role `border_focus` of duet is jade, on the canvas.
    assert_eq!(drawn[(0, 0)].fg, Color::Rgb(0x3f, 0xd6, 0xa0));
    assert_eq!(drawn[(0, 0)].bg, Color::Rgb(0x11, 0x12, 0x14));
}

// Scenario: app-shell > Colours of a band > Colours of a request band
#[test]
fn a_request_band_is_amber_on_its_background() {
    let state = duet();
    let band = Band {
        kind: BandKind::Request(Icon::Question),
        title: "Question".into(),
        fact: Some("1 of 1".into()),
        rows: vec![Line::from("Which file?")],
    };
    let lines = band_lines(&state, &band, 60);
    let drawn = buffer(&lines, 60);
    assert_eq!(drawn[(0, 0)].fg, Color::Rgb(0xff, 0xb0, 0x2e));
    assert_eq!(drawn[(1, 0)].fg, Color::Rgb(0xff, 0xb0, 0x2e), "the icon");
    for y in 0..u16::try_from(lines.len()).unwrap() {
        for x in 0..59 {
            assert_eq!(drawn[(x, y)].bg, Color::Rgb(0x20, 0x1a, 0x10), "({x},{y})");
        }
    }
}

// Scenario: accessibility > ASCII symbols > Permission band in ASCII
#[test]
fn a_permission_band_in_ascii_has_a_bar_and_an_icon_in_ascii() {
    let state = ascii();
    let lines = band_lines(&state, &permission_band(), 60);
    let drawn = buffer(&lines, 60);
    for y in 0..u16::try_from(lines.len()).unwrap() {
        assert_eq!(cells(&drawn, y)[0], "|", "row {y}");
    }
    assert_eq!(cells(&drawn, 0)[1], "!");
    // The title of the caller keeps its text; the band adds only ASCII.
    let added: String = (0..u16::try_from(lines.len()).unwrap())
        .map(|y| text(&drawn, y).replace("Permission · Edit src/parser.rs", ""))
        .collect();
    assert!(added.is_ascii(), "{added:?}");
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn the_new_marks_have_their_ascii_forms() {
    let table = [
        ("─", "-"),
        ("▌", "|"),
        ("│", "|"),
        ("−", "-"),
        ("❯", ">"),
        ("…", "..."),
        ("·", "-"),
        ("—", "-"),
    ];
    for (symbol, form) in table {
        assert_eq!(
            lott_core::safety::ascii_form(symbol, true),
            form,
            "{symbol}"
        );
    }
}

// Scenario: app-shell > Marks of notes on each surface > Warning note in the agent picker
#[test]
fn a_note_has_the_mark_of_its_kind_in_column_1_and_its_text_from_column_4() {
    let state = state_with(|_| {});
    let lines = note_lines(
        &state,
        NoteKind::Warning,
        "registry index is 3 days old",
        60,
    );
    let drawn = buffer(&lines, 60);
    assert_eq!(cells(&drawn, 0)[1], "!");
    assert_eq!(column_of(&drawn, 0, "registry index is 3 days old"), 4);
    assert!(!text(&drawn, 0).contains("Warning:"));
    for (kind, mark) in [(NoteKind::Information, "·"), (NoteKind::Error, "✗")] {
        let drawn = buffer(&note_lines(&state, kind, "Port 8080 is busy", 60), 60);
        assert_eq!(cells(&drawn, 0)[1], mark, "{kind:?}");
    }
}

// Scenario: app-shell > Fade in > Fade of an agent message
#[test]
fn a_fade_reaches_the_final_colour_after_150_ms_and_not_before() {
    let state = duet();
    let final_style = Style::new().fg(Color::Rgb(0xe4, 0xe6, 0xe9));
    let mut seen = Vec::new();
    for ms in [0, 49, 50, 100, 149] {
        let style = lott_tui::fade(&state, final_style, Duration::from_millis(ms));
        assert_ne!(style, final_style, "at {ms} ms");
        seen.push(style.fg);
    }
    assert_eq!(seen[0], seen[1], "one step lasts 50 ms");
    assert_ne!(seen[1], seen[2]);
    assert_ne!(seen[2], seen[3]);
    assert_eq!(lott_tui::FADE_TIME, Duration::from_millis(150));
    assert_eq!(
        lott_tui::fade(&state, final_style, Duration::from_millis(150)),
        final_style
    );
}

// Scenario: app-shell > Fade in > No fade without motion
#[test]
fn no_fade_without_motion_or_below_truecolor() {
    let final_style = Style::new().fg(Color::Rgb(0xe4, 0xe6, 0xe9));
    let still = state_with(|settings| {
        settings.ui.theme = Some("duet".into());
        settings.ui.colors = Colors::TrueColor;
        settings.ui.animations = false;
    });
    assert_eq!(
        lott_tui::fade(&still, final_style, Duration::ZERO),
        final_style
    );
    let sixteen = state_with(|settings| {
        settings.ui.theme = Some("duet".into());
        settings.ui.colors = Colors::Ansi16;
    });
    assert_eq!(
        lott_tui::fade(&sixteen, final_style, Duration::ZERO),
        final_style
    );
}

fn session_update(update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

fn opened(state: &mut State, now: Instant) {
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        now,
    );
    state.update_at(
        Event::Resize {
            columns: 60,
            rows: 20,
        },
        now,
    );
}

fn screen(state: &State, columns: u16, rows: u16, now: Instant) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    terminal.backend().buffer().clone()
}

// Scenario: themes > Canvas > Empty rows on the canvas
#[test]
fn each_cell_of_the_empty_rows_has_the_canvas_background() {
    let base = Instant::now();
    let mut state = duet();
    opened(&mut state, base);
    let drawn = screen(&state, 60, 20, base);
    let canvas = Color::Rgb(0x11, 0x12, 0x14);
    for x in 0..60 {
        assert_eq!(drawn[(x, 0)].bg, canvas, "cell ({x},0)");
    }
    let painted = drawn
        .content
        .iter()
        .filter(|cell| cell.bg == canvas)
        .count();
    assert!(painted > 60 * 10, "most cells are on the canvas: {painted}");
    assert!(drawn.content.iter().all(|cell| cell.bg != Color::Reset));
}

// Scenario: themes > Canvas > Terminal theme paints no canvas
#[test]
fn the_terminal_theme_sets_no_background_on_an_empty_cell() {
    let base = Instant::now();
    let mut state = state_with(|settings| {
        settings.ui.theme = Some("terminal".into());
        settings.ui.colors = Colors::TrueColor;
    });
    opened(&mut state, base);
    let drawn = screen(&state, 60, 20, base);
    for cell in drawn.content.iter().filter(|cell| cell.symbol() == " ") {
        assert!(
            matches!(cell.bg, Color::Reset)
                || cell.modifier.contains(ratatui::style::Modifier::REVERSED),
            "{cell:?}"
        );
    }
    let bytes = lott_tui::encode_buffer(&drawn);
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("[48;"), "no SGR background: {text:?}");
}

// Scenario: themes > Duet at 16 colours > No RGB at 16 colours
#[test]
fn duet_at_16_colours_writes_no_rgb_and_keeps_the_marks() {
    let base = Instant::now();
    let mut state = state_with(|settings| {
        settings.ui.theme = Some("duet".into());
        settings.ui.colors = Colors::Ansi16;
    });
    opened(&mut state, base);
    state.update_at(
        session_update(SessionUpdate::MessageChunk {
            kind: MessageKind::Thought,
            id: None,
            block: ContentBlock::Text("check the port".into()),
        }),
        base,
    );
    let drawn = screen(&state, 60, 20, base);
    let band = buffer(&band_lines(&state, &permission_band(), 60), 60);
    let marks = [
        Icon::User.glyph(state.icon_form()),
        Icon::Thought.glyph(state.icon_form()),
    ];
    assert_eq!(marks, ["»", "∴"]);
    assert_eq!(cells(&band, 0)[0], "▌", "the bar of the band");
    for buffer in [&drawn, &band] {
        for cell in &buffer.content {
            for colour in [cell.fg, cell.bg] {
                assert!(
                    !matches!(colour, Color::Rgb(..) | Color::Indexed(_)),
                    "{cell:?}"
                );
            }
        }
    }
}

fn running(state: &mut State, now: Instant) {
    state.update_at(
        session_update(SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        })),
        now,
    );
}

const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

// Scenario: prompt-turn > Spinner > Spinners in phase
#[test]
fn each_spinner_of_the_screen_shows_the_same_frame() {
    let base = Instant::now();
    let mut state = state_with(|_| {});
    opened(&mut state, base);
    // The status row starts later than the clock of the spinners.
    let later = base + Duration::from_millis(230);
    running(&mut state, later);
    state.update_at(
        session_update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("Run tests".into()),
            status: Field::Value(ToolStatus::InProgress),
            ..ToolCallUpdate::default()
        }))),
        later,
    );
    state.update_at(
        session_update(SessionUpdate::Compaction(
            lott_core::model::CompactionUpdate {
                id: "c1".into(),
                status: Field::Value(CompactionStatus::InProgress),
                summary: Field::Keep,
                error: Field::Keep,
            },
        )),
        later,
    );
    for step in 0..12 {
        let now = later + Duration::from_millis(37 * step);
        let drawn = screen(&state, 60, 20, now);
        let found: Vec<&str> = drawn
            .content
            .iter()
            .map(|cell| cell.symbol())
            .filter(|symbol| FRAMES.contains(symbol))
            .collect();
        assert!(found.len() >= 3, "three spinners at step {step}: {found:?}");
        assert!(
            found.iter().all(|frame| *frame == found[0]),
            "one frame at step {step}: {found:?}"
        );
    }
}
