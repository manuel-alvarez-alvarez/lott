//! Ratatui rendering of the transcript region from [`lott_core::transcript`].

use std::sync::OnceLock;
use std::time::Instant;

use lott_core::State;
use lott_core::mouse::SelectView;
use lott_core::safety::{AnsiColor, TerminalColor};
use lott_core::settings::{Background, Colors};
use lott_core::transcript::{
    Highlight, RowBg, SpanRole, SpanStyle, TranscriptRow, ViewerFrame, WordBg,
};
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear};

/// Render the visible session's transcript into `area`.
pub(crate) fn draw_transcript(state: &State, area: Rect, frame: &mut Frame, now: Instant) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let tf = state.transcript_frame_at(area.width, area.height, now);
    let settings = state.settings();
    let colors_enabled = settings.ui.colors != Colors::None;
    let theme = ThemePalette::from_settings(settings);
    let fill_width =
        u16::try_from(tf.text_width.min(usize::from(area.width))).unwrap_or(area.width);
    let hyperlinks = state.hyperlinks_on();

    for (idx, row) in tf.rows.into_iter().enumerate() {
        let Ok(rel_y) = u16::try_from(idx) else {
            break;
        };
        if rel_y >= area.height {
            break;
        }
        let row_rect = Rect::new(area.x, area.y + rel_y, fill_width, 1);
        let row_bg = if colors_enabled {
            theme.row_bg(row.bg)
        } else {
            None
        };
        if let Some(bg) = row_bg {
            let mut bg_style = Style::new().bg(bg);
            if row.dimmed {
                bg_style = bg_style.add_modifier(Modifier::DIM);
            }
            frame.buffer_mut().set_style(row_rect, bg_style);
        }
        if hyperlinks {
            let mut x = area.x;
            let end = area.x.saturating_add(fill_width);
            for span in &row.spans {
                let width =
                    u16::try_from(lott_core::safety::display_width(&span.text)).unwrap_or(u16::MAX);
                if let Some(link) = span.style.link {
                    crate::links::record(row_rect.y, x, x.saturating_add(width).min(end), link);
                }
                x = x.saturating_add(width);
            }
        }
        let line = to_ratatui_line(
            row,
            row_bg,
            colors_enabled,
            &theme,
            spinner_frame(state, now),
        );
        frame.render_widget(line, row_rect);
    }
    show_selection(state, SelectView::Transcript, area, fill_width, frame);
}

/// Show the selected cells of `view` with the roles `selection_background`
/// and `selection_text`. `origin` is the first cell of the rows, and the rows
/// are `width` cells wide.
fn show_selection(state: &State, view: SelectView, origin: Rect, width: u16, frame: &mut Frame) {
    let Some(cells) = state.selection().filter(|cells| cells.view == view) else {
        return;
    };
    let style = selection_style(state.settings());
    for row in cells.start.1..=cells.end.1 {
        if row >= origin.height {
            break;
        }
        let from = if row == cells.start.1 {
            cells.start.0
        } else {
            0
        };
        let to = if row == cells.end.1 {
            cells.end.0.saturating_add(1).min(width)
        } else {
            width
        };
        if from < to {
            let rect = Rect::new(origin.x + from, origin.y + row, to - from, 1);
            frame.buffer_mut().set_style(rect, style);
        }
    }
}

/// The style of the selected row: the roles `selection_background` and
/// `selection_text` of the theme. The theme `terminal` and the depth `none`
/// give `reverse` and the default text colour.
pub(crate) fn selection_style(settings: &lott_core::Settings) -> Style {
    if settings.ui.colors == Colors::None {
        return Style::new().add_modifier(Modifier::REVERSED);
    }
    let pick = |truecolor: (Color, Color), ansi256: (Color, Color), ansi16: (Color, Color)| {
        let (bg, fg) = match settings.ui.colors {
            Colors::Ansi256 => ansi256,
            Colors::Ansi16 => ansi16,
            _ => truecolor,
        };
        Style::new().bg(bg).fg(fg)
    };
    match settings.ui.theme.as_str() {
        "dark" | "dark-colorblind" => pick(
            (Color::Rgb(68, 68, 68), Color::Rgb(255, 255, 255)),
            (Color::Indexed(238), Color::Indexed(231)),
            (Color::DarkGray, Color::White),
        ),
        "light" | "light-colorblind" => pick(
            (Color::Rgb(208, 208, 208), Color::Rgb(0, 0, 0)),
            (Color::Indexed(252), Color::Indexed(16)),
            (Color::Gray, Color::Black),
        ),
        _ => Style::new().add_modifier(Modifier::REVERSED),
    }
}

/// Split `line` at the highlights, and style each highlighted run.
fn highlighted(
    line: Line<'static>,
    highlights: &[Highlight],
    colors_enabled: bool,
    theme: &ThemePalette,
) -> Line<'static> {
    if highlights.is_empty() {
        return line;
    }
    let style_of = |current: bool| {
        if colors_enabled && theme.match_colors {
            let bg = match (current, theme.light_bg) {
                (true, false) => Color::Rgb(176, 112, 0),
                (false, false) => Color::Rgb(84, 76, 0),
                (true, true) => Color::Rgb(255, 170, 60),
                (false, true) => Color::Rgb(255, 235, 150),
            };
            Style::new().bg(bg)
        } else if current {
            Style::new().add_modifier(Modifier::REVERSED)
        } else {
            Style::new().add_modifier(Modifier::UNDERLINED)
        }
    };
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut at = 0usize;
    for span in line.spans {
        let chars: Vec<char> = span.content.chars().collect();
        let end = at + chars.len();
        let mut cut = 0usize;
        let mut push = |from: usize, to: usize, extra: Option<Style>| {
            if from < to {
                let text: String = chars[from..to].iter().collect();
                let style = extra.map_or(span.style, |extra| span.style.patch(extra));
                out.push(Span::styled(text, style));
            }
        };
        for light in highlights {
            let from = light.start.max(at).saturating_sub(at);
            let to = light.end.min(end).saturating_sub(at);
            if light.end <= at || light.start >= end || from >= to || from < cut {
                continue;
            }
            push(cut, from, None);
            push(from, to, Some(style_of(light.current)));
            cut = to;
        }
        push(cut, chars.len(), None);
        at = end;
    }
    Line::from(out)
}

/// Draw the viewer of the transcript over `area`: the rows with the mark of
/// the cursor, the status row and the list of code blocks.
pub(crate) fn draw_viewer(state: &State, area: Rect, frame: &mut Frame) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(view) = state.viewer_frame(area.width, area.height) else {
        return;
    };
    let ViewerFrame {
        rows,
        text_width,
        status,
        empty,
        input,
        list,
    } = view;
    let settings = state.settings();
    let colors_enabled = settings.ui.colors != Colors::None;
    let theme = ThemePalette::from_settings(settings);
    let mark = if settings.ui.ascii { "|" } else { "\u{258c}" };
    let body = area.height.saturating_sub(1);
    let fill = u16::try_from(text_width.min(usize::from(area.width.saturating_sub(1))))
        .unwrap_or(area.width);
    if empty {
        frame.render_widget(
            Line::from("No items").dim(),
            Rect::new(area.x, area.y, area.width, 1.min(body)),
        );
    }
    for (idx, viewer_row) in rows.into_iter().enumerate() {
        let Ok(rel_y) = u16::try_from(idx) else {
            break;
        };
        if rel_y >= body {
            break;
        }
        let y = area.y + rel_y;
        if viewer_row.marked {
            let mut style = Style::new();
            if colors_enabled {
                style = style.fg(Color::Cyan);
            }
            frame.render_widget(Span::styled(mark, style), Rect::new(area.x, y, 1, 1));
        }
        let row = viewer_row.row;
        let row_rect = Rect::new(area.x + 1, y, fill, 1);
        let row_bg = if colors_enabled {
            theme.row_bg(row.bg)
        } else {
            None
        };
        if let Some(bg) = row_bg {
            frame.buffer_mut().set_style(row_rect, Style::new().bg(bg));
        }
        let line = to_ratatui_line(row, row_bg, colors_enabled, &theme, " ");
        let line = highlighted(line, &viewer_row.highlights, colors_enabled, &theme);
        frame.render_widget(line, row_rect);
    }
    let rows_area = Rect::new(area.x + 1, area.y, fill, body);
    crate::hits::set_viewer(crate::hits::ViewerHit {
        rows: rows_area,
        width: area.width,
        height: area.height,
    });
    show_selection(state, SelectView::Viewer, rows_area, fill, frame);
    if let Some(list) = list {
        let height = u16::try_from(list.rows.len() + 2)
            .unwrap_or(u16::MAX)
            .min(body);
        let top = area.y + body - height;
        let rect = Rect::new(area.x, top, area.width, height);
        frame.render_widget(Clear, rect);
        let block = Block::bordered().title("Code blocks");
        let inner = block.inner(rect);
        frame.render_widget(block, rect);
        for (idx, text) in list.rows.iter().enumerate() {
            let Ok(rel_y) = u16::try_from(idx) else {
                break;
            };
            if rel_y >= inner.height {
                break;
            }
            let line = Line::from(text.clone());
            let line = if idx == list.selected {
                line.style(Style::new().add_modifier(Modifier::REVERSED))
            } else {
                line
            };
            frame.render_widget(line, Rect::new(inner.x, inner.y + rel_y, inner.width, 1));
        }
    }
    let status_rect = Rect::new(area.x, area.y + body, area.width, 1);
    frame.render_widget(Clear, status_rect);
    if let Some(input) = input {
        let text = format!("/{input}");
        let width = lott_core::safety::display_width(&text);
        frame.render_widget(Line::from(text), status_rect);
        let x = area.x
            + u16::try_from(width)
                .unwrap_or(0)
                .min(area.width.saturating_sub(1));
        frame.set_cursor_position(Position::new(x, status_rect.y));
    } else {
        frame.render_widget(Line::from(status).bold(), status_rect);
    }
}

/// The lines of `rows`, styled as the transcript styles its rows.
pub(crate) fn styled_lines(state: &State, rows: Vec<TranscriptRow>) -> Vec<Line<'static>> {
    let colors_enabled = state.settings().ui.colors != Colors::None;
    let theme = ThemePalette::from_settings(state.settings());
    rows.into_iter()
        .map(|row| {
            let row_bg = if colors_enabled {
                theme.row_bg(row.bg)
            } else {
                None
            };
            to_ratatui_line(row, row_bg, colors_enabled, &theme, " ")
        })
        .collect()
}

fn to_ratatui_line(
    row: TranscriptRow,
    row_bg: Option<Color>,
    colors_enabled: bool,
    theme: &ThemePalette,
    spinner: &str,
) -> Line<'static> {
    let dimmed = row.dimmed;
    let spans: Vec<Span<'static>> = row
        .spans
        .into_iter()
        .map(|s| {
            let style = span_style(s.style, dimmed, row_bg, colors_enabled, theme);
            let text = if s.style.spinner {
                spinner.to_owned()
            } else {
                s.text
            };
            Span::styled(text, style)
        })
        .collect();
    Line::from(spans)
}

fn span_style(
    s: SpanStyle,
    row_dimmed: bool,
    row_bg: Option<Color>,
    colors_enabled: bool,
    theme: &ThemePalette,
) -> Style {
    let mut style = Style::new();
    if colors_enabled {
        if let Some(fg) = s.fg.and_then(terminal_colour).or_else(|| theme.fg(s.role)) {
            style = style.fg(fg);
        }
        let bg = if s.code_bg {
            theme.code_bg.or(row_bg)
        } else {
            s.bg.and_then(terminal_colour).or(row_bg)
        };
        if let Some(bg) = bg {
            style = style.bg(bg);
        }
    }
    let mut mods = Modifier::empty();
    if s.bold {
        mods |= Modifier::BOLD;
    }
    if s.dim || row_dimmed {
        mods |= Modifier::DIM;
    }
    if s.italic {
        mods |= Modifier::ITALIC;
    }
    if s.underline {
        mods |= Modifier::UNDERLINED;
    }
    if s.strike {
        mods |= Modifier::CROSSED_OUT;
    }
    // The theme `terminal` shows a changed word with reverse video.
    if s.reverse || (colors_enabled && s.word_bg != WordBg::None) {
        mods |= Modifier::REVERSED;
    }
    if !mods.is_empty() {
        style = style.add_modifier(mods);
    }
    style
}

struct ThemePalette {
    light_bg: bool,
    /// The theme has colours for the matches of a search.
    match_colors: bool,
    user_bg: Option<Color>,
    code_bg: Option<Color>,
    diff_added_bg: Option<Color>,
    diff_removed_bg: Option<Color>,
}

impl ThemePalette {
    fn from_settings(settings: &lott_core::Settings) -> Self {
        let name = settings.ui.theme.as_str();
        let light_bg = matches!(name, "light" | "light-colorblind")
            || (name == "terminal" && settings.ui.background == Background::Light);
        let (user_bg, code_bg) = match name {
            "dark" | "dark-colorblind" => {
                (Some(Color::Rgb(48, 48, 48)), Some(Color::Rgb(42, 42, 42)))
            }
            "light" | "light-colorblind" => (
                Some(Color::Rgb(235, 235, 235)),
                Some(Color::Rgb(242, 242, 242)),
            ),
            _ => {
                // `terminal` theme: only ANSI 16 colours and default background for code.
                let ubg = if light_bg {
                    Color::Gray
                } else {
                    Color::DarkGray
                };
                (Some(ubg), None)
            }
        };
        let (diff_added_bg, diff_removed_bg) = match name {
            "dark" | "dark-colorblind" => {
                (Some(Color::Rgb(20, 56, 28)), Some(Color::Rgb(72, 24, 28)))
            }
            "light" | "light-colorblind" => (
                Some(Color::Rgb(218, 244, 222)),
                Some(Color::Rgb(250, 222, 224)),
            ),
            _ => (None, None),
        };
        ThemePalette {
            light_bg,
            match_colors: name != "terminal",
            user_bg,
            code_bg,
            diff_added_bg,
            diff_removed_bg,
        }
    }

    fn row_bg(&self, bg: RowBg) -> Option<Color> {
        match bg {
            RowBg::None => None,
            RowBg::User => self.user_bg,
            RowBg::Code => self.code_bg,
            RowBg::DiffAdded => self.diff_added_bg,
            RowBg::DiffRemoved => self.diff_removed_bg,
        }
    }

    fn fg(&self, role: SpanRole) -> Option<Color> {
        match role {
            SpanRole::Text
            | SpanRole::TextDim
            | SpanRole::User
            | SpanRole::Agent
            | SpanRole::Thought
            | SpanRole::DiffContext
            | SpanRole::Border
            | SpanRole::SyntaxComment
            | SpanRole::SyntaxOperator
            | SpanRole::SyntaxPunctuation => None,
            SpanRole::Accent | SpanRole::Link => Some(Color::Cyan),
            SpanRole::Shell => Some(Color::Magenta),
            SpanRole::Success | SpanRole::DiffAdded => Some(Color::Green),
            SpanRole::DiffRemoved => Some(Color::Red),
            SpanRole::Warning => Some(Color::Yellow),
            SpanRole::Error => Some(Color::Red),
            SpanRole::Info => Some(Color::Blue),
            SpanRole::SyntaxKeyword => Some(if self.light_bg {
                Color::Magenta
            } else {
                Color::LightMagenta
            }),
            SpanRole::SyntaxString => Some(if self.light_bg {
                Color::Green
            } else {
                Color::LightGreen
            }),
            SpanRole::SyntaxNumber | SpanRole::SyntaxConstant => Some(if self.light_bg {
                Color::Cyan
            } else {
                Color::LightCyan
            }),
            SpanRole::SyntaxType => Some(if self.light_bg {
                Color::Yellow
            } else {
                Color::LightYellow
            }),
            SpanRole::SyntaxFunction => Some(if self.light_bg {
                Color::Blue
            } else {
                Color::LightBlue
            }),
        }
    }
}

/// The frames of the spinner.
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The frames of the spinner with `ui.ascii`.
const SPINNER_ASCII: [&str; 4] = ["|", "/", "-", "\\"];

/// The frame of the spinner at `now`.
fn spinner_frame(state: &State, now: Instant) -> &'static str {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(|| now);
    let frames: &[&str] = if state.settings().ui.ascii {
        &SPINNER_ASCII
    } else {
        &SPINNER
    };
    let step = usize::try_from(
        now.saturating_duration_since(epoch).as_millis() / lott_core::SPINNER_FRAME.as_millis(),
    )
    .unwrap_or(0);
    frames[step % frames.len()]
}

fn terminal_colour(colour: TerminalColor) -> Option<Color> {
    Some(match colour {
        TerminalColor::Default => return None,
        TerminalColor::Indexed(index) => Color::Indexed(index),
        TerminalColor::Rgb(r, g, b) => Color::Rgb(r, g, b),
        TerminalColor::Ansi(ansi) => match ansi {
            AnsiColor::Black => Color::Black,
            AnsiColor::Red => Color::Red,
            AnsiColor::Green => Color::Green,
            AnsiColor::Yellow => Color::Yellow,
            AnsiColor::Blue => Color::Blue,
            AnsiColor::Magenta => Color::Magenta,
            AnsiColor::Cyan => Color::Cyan,
            AnsiColor::White => Color::Gray,
            AnsiColor::BrightBlack => Color::DarkGray,
            AnsiColor::BrightRed => Color::LightRed,
            AnsiColor::BrightGreen => Color::LightGreen,
            AnsiColor::BrightYellow => Color::LightYellow,
            AnsiColor::BrightBlue => Color::LightBlue,
            AnsiColor::BrightMagenta => Color::LightMagenta,
            AnsiColor::BrightCyan => Color::LightCyan,
            AnsiColor::BrightWhite => Color::White,
        },
    })
}
