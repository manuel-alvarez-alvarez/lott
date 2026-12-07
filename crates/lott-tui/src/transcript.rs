//! Ratatui rendering of the transcript region from [`lott_core::transcript`].

use std::sync::OnceLock;
use std::time::Instant;

use lott_core::State;
use lott_core::safety::{AnsiColor, TerminalColor};
use lott_core::settings::{Background, Colors};
use lott_core::transcript::{RowBg, SpanRole, SpanStyle, TranscriptRow, WordBg};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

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
        let line = to_ratatui_line(
            row,
            row_bg,
            colors_enabled,
            &theme,
            spinner_frame(state, now),
        );
        frame.render_widget(line, row_rect);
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
