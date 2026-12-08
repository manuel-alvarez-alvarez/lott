//! Ratatui rendering of the transcript region from [`lott_core::transcript`].

use std::time::Instant;

use lott_core::State;
use lott_core::mouse::SelectView;
use lott_core::theme::Role;
use lott_core::transcript::{
    HalfRow, Highlight, RowBg, SpanRole, SpanStyle, TranscriptRow, ViewerFrame, WordBg,
};
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;

use crate::palette::Palette;
use crate::screen::{GutterRow, TEXT_COLUMN, gutter_line};

/// Render the visible session's transcript into `area`.
pub(crate) fn draw_transcript(state: &State, area: Rect, frame: &mut Frame, now: Instant) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let tf = state.transcript_frame_at(area.width, area.height, now);
    let theme = Palette::of(state);
    let text_width = tf.text_width;
    let hyperlinks = state.hyperlinks_on();
    let spinner = spinner_frame(state, now);

    for (idx, row) in tf.rows.into_iter().enumerate() {
        let Ok(rel_y) = u16::try_from(idx) else {
            break;
        };
        if rel_y >= area.height {
            break;
        }
        let row_rect = Rect::new(area.x, area.y + rel_y, area.width, 1);
        if hyperlinks {
            record_links(&row, row_rect, text_width);
        }
        draw_row(
            state,
            frame,
            row,
            row_rect,
            RowParts {
                bar: None,
                highlights: &[],
                text_width,
                spinner,
            },
            &theme,
        );
    }
    show_selection(
        state,
        SelectView::Transcript,
        area,
        area.width.saturating_sub(1),
        frame,
    );
}

/// Record the hyperlinks of the spans of `row`, which is drawn in `rect`.
fn record_links(row: &TranscriptRow, rect: Rect, text_width: usize) {
    let end = rect.x.saturating_add(rect.width.saturating_sub(1));
    let mut x = rect.x.saturating_add(TEXT_COLUMN);
    let limit = x.saturating_add(u16::try_from(text_width).unwrap_or(u16::MAX));
    for span in &row.spans {
        let width = u16::try_from(lott_core::safety::display_width(&span.text)).unwrap_or(u16::MAX);
        if let Some(link) = span.style.link {
            crate::links::record(rect.y, x, x.saturating_add(width).min(end).min(limit), link);
        }
        x = x.saturating_add(width);
    }
}

/// What a row has besides its text.
struct RowParts<'a> {
    /// The bar in column 0: the cursor of the viewer.
    bar: Option<Span<'static>>,
    highlights: &'a [Highlight],
    /// The width of the text column.
    text_width: usize,
    spinner: &'a str,
}

/// Draw `row` in `rect`: the plane of its background, the icon of the
/// gutter, the text from column 4 and the fact at the right edge.
fn draw_row(
    state: &State,
    frame: &mut Frame,
    row: TranscriptRow,
    rect: Rect,
    parts: RowParts<'_>,
    theme: &Palette,
) {
    if let Some(half) = row.half {
        draw_half_row(state, frame, half, rect, theme);
        return;
    }
    let row_bg = row_background(row.bg);
    // The icon and the fact of a user message are on its plane.
    let user_bg = row_bg.filter(|_| row.bg == RowBg::User);
    let text_cells: usize = row
        .spans
        .iter()
        .map(|span| lott_core::safety::display_width(&span.text))
        .sum();
    let fact: Vec<Span<'static>> = row
        .fact
        .iter()
        .map(|span| {
            Span::styled(
                span.text.clone(),
                span_style(span.style, false, user_bg, theme),
            )
        })
        .collect();
    let fact_width: usize = fact.iter().map(Span::width).sum();
    if let Some(role) = row_bg {
        let plane = plane(
            row.bg,
            row.body,
            text_cells.max(row.plane_width),
            parts.text_width,
        );
        let across = row.bg == RowBg::User;
        let from = rect.x.saturating_add(plane.0);
        let limit = rect.x.saturating_add(rect.width.saturating_sub(1));
        // The plane of a user message goes to the last column.
        let edge = if across {
            rect.x.saturating_add(rect.width)
        } else {
            limit
        };
        let mut to = rect.x.saturating_add(plane.1).min(edge);
        // The plane never reaches the gap before the fact, nor the fact.
        if fact_width > 0 && !across {
            let fact_at = limit.saturating_sub(u16::try_from(fact_width).unwrap_or(0));
            to = to.min(fact_at.saturating_sub(1));
        }
        if from < to {
            frame
                .buffer_mut()
                .set_style(Rect::new(from, rect.y, to - from, 1), theme.fill(role));
        }
    }
    let gutter = row.gutter.as_ref().map(|span| {
        Span::styled(
            span.text.clone(),
            span_style(span.style, false, user_bg, theme),
        )
    });
    let bare = row.bare;
    // The bar of a run that waits for the user shows instead of the mark of the cursor.
    let bar = row
        .bar
        .as_ref()
        .map(|span| {
            Span::styled(
                span.text.clone(),
                span_style(span.style, false, None, theme),
            )
        })
        .or(parts.bar);
    let line = to_ratatui_line(row, row_bg, theme, parts.spinner);
    let line = highlighted(line, parts.highlights, theme);
    if bare {
        frame.render_widget(line, rect);
        return;
    }
    let placeholder = (fact_width > 0).then(|| Span::raw(" ".repeat(fact_width)));
    let drawn = gutter_line(
        state,
        GutterRow {
            bar,
            icon: gutter,
            text: line.spans,
            fact: placeholder,
            fill: Style::new(),
        },
        rect.width,
    );
    frame.render_widget(drawn, rect);
    // The room of the fact is the width that the row has after its text column.
    let room = usize::from(rect.width).saturating_sub(usize::from(TEXT_COLUMN) + 1);
    if fact_width > 0 && fact_width <= room {
        let x = rect
            .x
            .saturating_add(rect.width.saturating_sub(1))
            .saturating_sub(u16::try_from(fact_width).unwrap_or(0));
        frame.render_widget(
            Line::from(fact),
            Rect::new(x, rect.y, u16::try_from(fact_width).unwrap_or(0), 1),
        );
    }
}

/// The columns of the plane of a row, from the start of the row: a user
/// message covers column 0 to the last column. A thought covers
/// the text and one cell before and after it. A code block and a diff cover
/// the text column, and from column 6 for a row of a body.
fn plane(bg: RowBg, body: bool, text_cells: usize, text_width: usize) -> (u16, u16) {
    let column = usize::from(TEXT_COLUMN);
    let (from, to) = match bg {
        RowBg::User => (0, usize::MAX),
        RowBg::Thought => (column - 1, column + text_cells + 1),
        // A body starts 2 columns deeper than its tool row.
        _ if body => (column + 2, column + text_width),
        _ => (column, column + text_width),
    };
    (
        u16::try_from(from).unwrap_or(u16::MAX),
        u16::try_from(to).unwrap_or(u16::MAX),
    )
}

/// Draw a half row of a user message: `▄` or `▀` from column 0 to the last
/// column, in the colour of the plane. With no colour or in ASCII it
/// is an empty row.
fn draw_half_row(state: &State, frame: &mut Frame, half: HalfRow, rect: Rect, theme: &Palette) {
    if state.settings().ui.ascii || !theme.colours() || rect.width == 0 {
        return;
    }
    let Some(colour) = theme.fill(Role::UserBackground).bg else {
        return;
    };
    let glyph = match half {
        HalfRow::Lower => "\u{2584}",
        HalfRow::Upper => "\u{2580}",
    };
    let count = usize::from(rect.width);
    frame.render_widget(
        Line::from(Span::styled(glyph.repeat(count), Style::new().fg(colour))),
        rect,
    );
}

/// The role of the background of a row.
fn row_background(bg: RowBg) -> Option<Role> {
    match bg {
        RowBg::None => None,
        RowBg::User => Some(Role::UserBackground),
        RowBg::Thought => Some(Role::ThoughtBackground),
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
        toggle,
    } = view;
    let settings = state.settings();
    let theme = Palette::of(state);
    let mark = if settings.ui.ascii { "|" } else { "\u{258c}" };
    let body = area.height.saturating_sub(1);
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
        let bar = viewer_row
            .marked
            .then(|| Span::styled(mark, theme.text(Role::Accent)));
        let row_rect = Rect::new(area.x, y, area.width, 1);
        draw_row(
            state,
            frame,
            viewer_row.row,
            row_rect,
            RowParts {
                bar,
                highlights: &viewer_row.highlights,
                text_width,
                spinner: " ",
            },
            &theme,
        );
    }
    let rows_area = Rect::new(area.x, area.y, area.width, body);
    crate::hits::set_viewer(crate::hits::ViewerHit {
        rows: rows_area,
        width: area.width,
        height: area.height,
    });
    show_selection(
        state,
        SelectView::Viewer,
        rows_area,
        area.width.saturating_sub(1),
        frame,
    );
    if let Some(list) = list.as_ref().filter(|list| list.sheet.is_some()) {
        // A sheet: a title rule, and a row for each item with the bar of the
        // selection in column 0, the icon in column 1 and the text from column 4.
        let (title, fact) = list.sheet.clone().unwrap_or_default();
        let height = u16::try_from(list.rows.len() + 1)
            .unwrap_or(u16::MAX)
            .min(body);
        let top = area.y + body - height;
        let rect = Rect::new(area.x, top, area.width, height);
        frame.render_widget(Clear, rect);
        frame.render_widget(
            crate::screen::title_rule(state, &title, Some(&fact), area.width),
            Rect::new(rect.x, rect.y, rect.width, 1),
        );
        for (idx, text) in list.rows.iter().enumerate() {
            let Ok(rel_y) = u16::try_from(idx + 1) else {
                break;
            };
            if rel_y >= height {
                break;
            }
            let selected = idx == list.selected;
            let row = Rect::new(area.x, rect.y + rel_y, area.width, 1);
            let line = gutter_line(
                state,
                GutterRow {
                    bar: selected.then(|| Span::styled(mark, theme.text(Role::Accent))),
                    icon: list.icons.get(idx).map(|icon| Span::raw(icon.clone())),
                    text: vec![Span::raw(text.clone())],
                    fill: if selected {
                        theme.selected()
                    } else {
                        Style::new()
                    },
                    ..GutterRow::default()
                },
                area.width,
            );
            frame.render_widget(line, row);
        }
    } else if let Some(list) = list {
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
        let hints = viewer_hints(state, toggle);
        let right = lott_core::safety::display_width(&status);
        let room = usize::from(area.width).saturating_sub(right + 3);
        frame.render_widget(
            crate::screen::hints_line(state, &hints, u16::try_from(room).unwrap_or(0)),
            status_rect,
        );
        // The last column stays empty.
        let width = u16::try_from(right)
            .unwrap_or(area.width)
            .min(area.width.saturating_sub(1));
        frame.render_widget(
            Line::from(status).style(theme.text(Role::Accent)),
            Rect::new(
                area.x + area.width.saturating_sub(1) - width,
                status_rect.y,
                width,
                1,
            ),
        );
    }
}

/// The hints of the status row of the viewer, from the key map.
fn viewer_hints(state: &State, toggle: Option<&str>) -> Vec<lott_core::Hint> {
    use lott_core::action::Context;
    let keymap = state.keymap();
    let taken = |_| false;
    [
        toggle.and_then(|verb| keymap.hint(Context::Viewer, "view.toggle_item", verb, taken)),
        keymap.pair_hint(
            Context::Viewer,
            ("view.previous_tool", "view.next_tool"),
            "tool",
            taken,
        ),
        keymap.hint(Context::Viewer, "view.toggle_all", "all", taken),
        keymap.hint(Context::Viewer, "view.close", "close", taken),
    ]
    .into_iter()
    .flatten()
    .collect()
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
    let body = row.body;
    let spans: Vec<Span<'static>> = row
        .spans
        .into_iter()
        .enumerate()
        .map(|(at, s)| {
            // The indent of a body, in columns 4 and 5, stays on the canvas.
            let bg = if body && at == 0 { None } else { row_bg };
            let style = span_style(s.style, dimmed, bg, theme);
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
        SpanRole::Avatar => Role::Avatar,
        SpanRole::Gutter => Role::Gutter,
        SpanRole::ToolText => Role::ToolText,
        SpanRole::Attention => Role::Attention,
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
    // Text of less weight and the rows that the agent dropped take the role
    // `text_dim`. The style of a role comes from the theme.
    let role = if s.dim || row_dimmed {
        Role::TextDim
    } else {
        role_of(s.role)
    };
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
    // The marks of the content: emphasis, a link and a strike. They add no colour.
    let mut mods = Modifier::empty();
    // With no colour, the text of a user message is bold.
    if s.bold || (!theme.colours() && s.role == SpanRole::User) {
        mods |= Modifier::BOLD;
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

/// The glyph of the spinner at `now`, from the one spinner clock.
fn spinner_frame(state: &State, now: Instant) -> &'static str {
    lott_core::spinner_glyph(state.spinner_step(now), state.icon_form())
}
