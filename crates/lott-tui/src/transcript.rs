//! Ratatui rendering of the transcript region from [`lott_core::transcript`].

use lott_core::State;
use lott_core::settings::{Background, Colors};
use lott_core::transcript::{RowBg, SpanRole, SpanStyle, TranscriptRow};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Render the visible session's transcript into `area`.
pub(crate) fn draw_transcript(state: &State, area: Rect, frame: &mut Frame) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let tf = state.transcript_frame(area.width, area.height);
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
        let line = to_ratatui_line(row, row_bg, colors_enabled, &theme);
        frame.render_widget(line, row_rect);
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
            to_ratatui_line(row, row_bg, colors_enabled, &theme)
        })
        .collect()
}

fn to_ratatui_line(
    row: TranscriptRow,
    row_bg: Option<Color>,
    colors_enabled: bool,
    theme: &ThemePalette,
) -> Line<'static> {
    let dimmed = row.dimmed;
    let spans: Vec<Span<'static>> = row
        .spans
        .into_iter()
        .map(|s| {
            let style = span_style(s.style, dimmed, row_bg, colors_enabled, theme);
            Span::styled(s.text, style)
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
        if let Some(fg) = theme.fg(s.role) {
            style = style.fg(fg);
        }
        let bg = if s.code_bg {
            theme.code_bg.or(row_bg)
        } else {
            row_bg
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
    if !mods.is_empty() {
        style = style.add_modifier(mods);
    }
    style
}

struct ThemePalette {
    light_bg: bool,
    user_bg: Option<Color>,
    code_bg: Option<Color>,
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
        ThemePalette {
            light_bg,
            user_bg,
            code_bg,
        }
    }

    fn row_bg(&self, bg: RowBg) -> Option<Color> {
        match bg {
            RowBg::None => None,
            RowBg::User => self.user_bg,
            RowBg::Code => self.code_bg,
        }
    }

    fn fg(&self, role: SpanRole) -> Option<Color> {
        match role {
            SpanRole::Text
            | SpanRole::TextDim
            | SpanRole::User
            | SpanRole::Agent
            | SpanRole::Thought
            | SpanRole::Border
            | SpanRole::SyntaxComment
            | SpanRole::SyntaxOperator
            | SpanRole::SyntaxPunctuation => None,
            SpanRole::Accent | SpanRole::Link => Some(Color::Cyan),
            SpanRole::Success => Some(Color::Green),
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
