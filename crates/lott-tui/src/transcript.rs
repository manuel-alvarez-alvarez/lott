//! Ratatui rendering of the transcript region from [`lott_core::transcript`].

use std::sync::OnceLock;
use std::time::Instant;

use lott_core::State;
use lott_core::mouse::SelectView;
use lott_core::theme::Role;
use lott_core::transcript::{
    Highlight, RowBg, SpanRole, SpanStyle, TranscriptRow, ViewerFrame, WordBg,
};
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;

use crate::palette::Palette;

/// Render the visible session's transcript into `area`.
pub(crate) fn draw_transcript(state: &State, area: Rect, frame: &mut Frame, now: Instant) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let tf = state.transcript_frame_at(area.width, area.height, now);
    let theme = Palette::of(state);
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
        let row_bg = row_background(row.bg);
        if let Some(role) = row_bg {
            let mut bg_style = theme.fill(role);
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
        let line = to_ratatui_line(row, row_bg, &theme, spinner_frame(state, now));
        frame.render_widget(line, row_rect);
    }
    show_selection(state, SelectView::Transcript, area, fill_width, frame);
}

/// The role of the background of a row.
fn row_background(bg: RowBg) -> Option<Role> {
    match bg {
        RowBg::None => None,
        RowBg::User => Some(Role::UserBackground),
        RowBg::Code => Some(Role::CodeBackground),
        RowBg::DiffAdded => Some(Role::DiffAddedBackground),
        RowBg::DiffRemoved => Some(Role::DiffRemovedBackground),
    }
}

/// Show the selected cells of `view` with the roles `selection_background`
/// and `selection_text`. `origin` is the first cell of the rows, and the rows
/// are `width` cells wide.
fn show_selection(state: &State, view: SelectView, origin: Rect, width: u16, frame: &mut Frame) {
    let Some(cells) = state.selection().filter(|cells| cells.view == view) else {
        return;
    };
    let style = Palette::of(state).selected();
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

/// Split `line` at the highlights, and style each highlighted run.
fn highlighted(line: Line<'static>, highlights: &[Highlight], theme: &Palette) -> Line<'static> {
    if highlights.is_empty() {
        return line;
    }
    let style_of = |current: bool| theme.found(current);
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
    let theme = Palette::of(state);
    let mark = if settings.ui.ascii { "|" } else { "\u{258c}" };
    let body = area.height.saturating_sub(1);
    let fill = u16::try_from(text_width.min(usize::from(area.width.saturating_sub(1))))
        .unwrap_or(area.width);
    if empty {
        frame.render_widget(
            Line::from("No items").style(theme.dim()),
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
            frame.render_widget(
                Span::styled(mark, theme.text(Role::Accent)),
                Rect::new(area.x, y, 1, 1),
            );
        }
        let row = viewer_row.row;
        let row_rect = Rect::new(area.x + 1, y, fill, 1);
        let row_bg = row_background(row.bg);
        if let Some(role) = row_bg {
            frame.buffer_mut().set_style(row_rect, theme.fill(role));
        }
        let line = to_ratatui_line(row, row_bg, &theme, " ");
        let line = highlighted(line, &viewer_row.highlights, &theme);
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
        let block = crate::screen::bordered(state)
            .border_style(theme.text(Role::BorderFocus))
            .title(Line::styled("Code blocks", theme.text(Role::Accent)));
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
                line.style(theme.selected())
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
        frame.render_widget(
            Line::from(status).style(theme.text(Role::Accent)),
            status_rect,
        );
    }
}

/// The lines of `rows`, styled as the transcript styles its rows.
pub(crate) fn styled_lines(state: &State, rows: Vec<TranscriptRow>) -> Vec<Line<'static>> {
    let theme = Palette::of(state);
    rows.into_iter()
        .map(|row| {
            let row_bg = row_background(row.bg);
            to_ratatui_line(row, row_bg, &theme, " ")
        })
        .collect()
}

fn to_ratatui_line(
    row: TranscriptRow,
    row_bg: Option<Role>,
    theme: &Palette,
    spinner: &str,
) -> Line<'static> {
    let dimmed = row.dimmed;
    let spans: Vec<Span<'static>> = row
        .spans
        .into_iter()
        .map(|s| {
            let style = span_style(s.style, dimmed, row_bg, theme);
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

/// The role of the colour of a span.
fn role_of(role: SpanRole) -> Role {
    match role {
        SpanRole::Text => Role::Text,
        SpanRole::TextDim => Role::TextDim,
        SpanRole::Accent => Role::Accent,
        SpanRole::User => Role::User,
        SpanRole::Agent => Role::Agent,
        SpanRole::Thought => Role::Thought,
        SpanRole::Success => Role::Success,
        SpanRole::Warning => Role::Warning,
        SpanRole::Error => Role::Error,
        SpanRole::Info => Role::Info,
        SpanRole::Border => Role::Border,
        SpanRole::Link => Role::Link,
        SpanRole::SyntaxKeyword => Role::SyntaxKeyword,
        SpanRole::SyntaxString => Role::SyntaxString,
        SpanRole::SyntaxComment => Role::SyntaxComment,
        SpanRole::SyntaxNumber => Role::SyntaxNumber,
        SpanRole::SyntaxType => Role::SyntaxType,
        SpanRole::SyntaxFunction => Role::SyntaxFunction,
        SpanRole::SyntaxConstant => Role::SyntaxConstant,
        SpanRole::SyntaxOperator => Role::SyntaxOperator,
        SpanRole::SyntaxPunctuation => Role::SyntaxPunctuation,
        SpanRole::Shell => Role::Shell,
        SpanRole::DiffAdded => Role::DiffAdded,
        SpanRole::DiffRemoved => Role::DiffRemoved,
        SpanRole::DiffContext => Role::DiffContext,
    }
}

fn span_style(s: SpanStyle, row_dimmed: bool, row_bg: Option<Role>, theme: &Palette) -> Style {
    let word_bg = match s.word_bg {
        WordBg::None => None,
        WordBg::Added => Some(Role::DiffAddedWordBackground),
        WordBg::Removed => Some(Role::DiffRemovedWordBackground),
    };
    let bg_role = word_bg
        .or(s.code_bg.then_some(Role::CodeBackground))
        .or(row_bg);
    let role = role_of(s.role);
    // The colour sequences of command output come before the role.
    let mut style = match bg_role {
        Some(bg) => theme.on(role, bg),
        None => theme.text(role),
    };
    if let Some(fg) = s.fg.and_then(|colour| theme.output(colour)) {
        style = style.fg(fg);
    }
    if let Some(bg) = s.bg.and_then(|colour| theme.output(colour)) {
        style = style.bg(bg);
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
    if s.reverse {
        mods |= Modifier::REVERSED;
    }
    if !mods.is_empty() {
        style = style.add_modifier(mods);
    }
    style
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
    let step = if state.settings().ui.animations {
        usize::try_from(
            now.saturating_duration_since(epoch).as_millis() / lott_core::SPINNER_FRAME.as_millis(),
        )
        .unwrap_or(0)
    } else {
        0
    };
    frames[step % frames.len()]
}
