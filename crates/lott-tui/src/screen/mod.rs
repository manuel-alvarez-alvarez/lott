//! The view. It reads the state and does not change it.

use lott_core::attachments;
use lott_core::auth;
use lott_core::composer;
use lott_core::config_ui::parse_inline_markdown;
use lott_core::diagnostics::LogSection;
use lott_core::safety::ascii_form;
use lott_core::safety::{
    DisplayOptions, display_width, truncate_start_ellipsis, truncate_to_width,
    truncate_to_width_ellipsis,
};
use lott_core::session_list;
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{
    AgentFailure, AgentPickerView, AgentRowKind, ConfigListView, Connection, HelpView,
    HistorySearchView, InlineStyle, LoginConfirmLineKind, LoginView, MentionList, Note, NoteLevel,
    PaletteView, QueueView, SelectedAgent, SessionListRow, SlashList, State, ValuePickerRow,
    ValuePickerView,
};
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use std::time::{Instant, SystemTime};

use crate::footer;
use crate::layout::{LiveArea, Regions};
use crate::palette::Palette;
use crate::transcript::{draw_transcript, styled_lines};
use lott_core::theme::Role;

mod dialogs;
mod main_view;
mod overlays;

use dialogs::*;
pub use dialogs::{Band, BandKind, band_lines};
pub(crate) use main_view::composer_text_area;
pub use main_view::note_lines;
use main_view::*;
pub use overlays::title_rule;
use overlays::*;

/// The version of `lott`.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The text of the footer after one `Ctrl+C`.
pub const QUIT_HINT: &str = "Ctrl+C again to quit";

/// The regions of the main screen of `state` on `area`.
pub fn regions(state: &State, area: Rect) -> Regions {
    layout(state, &live_area(state, Instant::now(), area.width), area)
}

/// The regions for the rows of `live` that fit.
fn layout(state: &State, live: &LiveArea, area: Rect) -> Regions {
    // The row of a child view replaces the whole composer box.
    let region = if state.child_view_row().is_some() {
        1
    } else {
        text_rows(state, area).saturating_add(2)
    };
    let probe = Regions::with_composer(area, region, 0);
    let room = Regions::live_room(probe.transcript.height);
    let rows = u16::try_from(live.fit(room).len()).unwrap_or(u16::MAX);
    Regions::with_composer(area, region, rows)
}

/// Draw `state` on the full frame.
pub fn view(state: &State, frame: &mut Frame) {
    view_at(state, frame, Instant::now());
}

/// Draw `state` on the full frame, as it looks at `now`.
pub fn view_at(state: &State, frame: &mut Frame, now: Instant) {
    view_at_time(state, frame, now, SystemTime::now());
}

/// Draw `state` on the full frame, as it looks at `now` and wall-clock `wall`.
/// The canvas of the theme fills each cell that has no background of its own.
pub fn view_at_time(state: &State, frame: &mut Frame, now: Instant, wall: SystemTime) {
    draw_screen(state, frame, now, wall);
    Palette::of(state).paint_canvas(frame.buffer_mut());
}

fn draw_screen(state: &State, frame: &mut Frame, now: Instant, wall: SystemTime) {
    crate::hits::clear();
    let area = frame.area();
    if lott_core::too_small(area.width, area.height) {
        // Only one centred line shows. The state stays as it is.
        let row = Rect {
            y: area.y + area.height / 2,
            height: area.height.min(1),
            ..area
        };
        frame.render_widget(
            Paragraph::new(lott_core::TOO_SMALL).alignment(ratatui::layout::Alignment::Center),
            row,
        );
        return;
    }
    let pal = Palette::of(state);
    let live = live_area(state, now, frame.area().width);
    let regions = layout(state, &live, frame.area());
    let room = regions.live.height;

    match state.on_screen() {
        // The replay of a loading session shows at its response.
        Some(session) if session.is_loading() => {
            frame.render_widget(Paragraph::new("Loading session"), regions.transcript);
        }
        Some(session) if !session.is_starting() => {
            draw_transcript(state, regions.transcript, frame, now);
        }
        _ => {
            frame.render_widget(
                Paragraph::new(start_view(state)).wrap(Wrap { trim: false }),
                regions.transcript,
            );
        }
    }
    let live_width = usize::from(regions.live.width);
    let live_options = display_options(state);
    let mut plan_lines: Vec<Option<Line>> = styled_lines(state, live.plan_styled.clone())
        .into_iter()
        .map(Some)
        .collect();
    let rows: Vec<Line> = live
        .fit_rows(room)
        .into_iter()
        .map(|(row, plan)| {
            plan.and_then(|index| plan_lines.get_mut(index).and_then(Option::take))
                .unwrap_or_else(|| {
                    Line::from(truncate_to_width_ellipsis(row, live_width, live_options))
                })
        })
        .collect();
    frame.render_widget(Text::from(rows), regions.live);

    let permission = state.permission_layout();
    let dialog_shown = state.views().overlay().is_none()
        && (state.views().dialog().is_some() || permission.is_some());
    if state.permission_aside() {
        let block = bordered(state).border_style(pal.text(Role::Border));
        let inner = block.inner(regions.composer);
        frame.render_widget(block, regions.composer);
        frame.render_widget(
            Paragraph::new(lott_core::permission::ASIDE_TEXT).wrap(Wrap { trim: false }),
            inner,
        );
    } else if let Some(row) = state.child_view_row() {
        if !dialog_shown {
            draw_child_row(state, &row, regions.composer, frame);
        }
    } else if !dialog_shown {
        draw_composer(state, regions.composer, frame);
    }

    if let Some(overlay) = state.views().overlay() {
        let area = regions.overlay();
        frame.render_widget(Clear, area);
        if overlay == Overlay::ProtocolLog {
            draw_protocol_log(state, area, frame);
        } else if overlay == Overlay::TranscriptViewer {
            crate::transcript::draw_viewer(state, area, frame);
        } else if overlay == Overlay::PlanView {
            // The plan view takes the whole area, so that a small screen shows more rows.
            draw_plan_view(state, area, frame);
        } else if overlay == Overlay::Review {
            draw_review(state, area, frame);
        } else if overlay == Overlay::SessionList {
            draw_session_list(state, area, wall, frame);
        } else if overlay == Overlay::SubagentList {
            draw_subagent_list(state, area, frame);
        } else {
            let title = if overlay == Overlay::ValuePicker {
                state
                    .value_picker()
                    .map_or_else(|| overlay_title(state, overlay), |p| p.title)
            } else {
                overlay_title(state, overlay)
            };
            let block = bordered(state)
                .border_style(pal.text(Role::BorderFocus))
                .title(Line::styled(title, pal.text(Role::Accent)));
            let inner = block.inner(area);
            frame.render_widget(block, area);
            if let Some(search) = state.history_search() {
                draw_history_search(state, &search, inner, frame);
            } else if overlay == Overlay::Status {
                state.set_status_area(inner.width, inner.height);
                let rows: Vec<Line> = state
                    .status_rows()
                    .into_iter()
                    .skip(state.status_scroll())
                    .map(Line::from)
                    .collect();
                frame.render_widget(Text::from(rows), inner);
            } else if let Some(palette) = state.palette() {
                draw_palette(state, &palette, inner, frame);
            } else if let Some(help) = state.help() {
                draw_help(state, &help, inner, frame);
            } else if let Some(picker) = state.agent_picker() {
                draw_agent_picker(state, &picker, inner, frame);
            } else if let Some(list) = state.config_list() {
                draw_config_list(state, &list, inner, frame);
            } else if let Some(picker) = state.theme_picker() {
                draw_theme_picker(state, &picker, inner, frame);
            } else if let Some(picker) = state.value_picker() {
                draw_value_picker(state, &picker, inner, frame);
            } else if let Some(queue) = state.queue_view() {
                draw_queue(state, &queue, inner, frame);
            } else if let Some(login) = state.login_view() {
                draw_login(state, &login, inner, frame);
            }
        }
    }
    if let Some(layout) = permission.filter(|_| state.views().dialog().is_none()) {
        draw_permission(state, layout, regions, frame);
    } else if let Focus::Dialog(dialog) = state.focus() {
        // A dialog waits under an open overlay, unless the user opened it there.
        if dialog == Dialog::LoginCommand {
            draw_login_confirm(state, regions, frame);
        } else {
            let inner_width = usize::from(regions.composer.width.saturating_sub(2)).max(1);
            let (title, lines) = dialog_content(state, dialog);
            let rows: usize = lines
                .iter()
                .map(|line| lott_core::catalog::wrapped_rows(&line.to_string(), inner_width))
                .sum();
            let height = u16::try_from(rows).unwrap_or(u16::MAX).saturating_add(2);
            let area = regions.dialog(height);
            // A dialog that is taller than the screen scrolls.
            let visible = usize::from(area.height.saturating_sub(2));
            let scroll = if dialog == Dialog::Consent {
                state.consent_scroll().min(rows.saturating_sub(visible))
            } else {
                0
            };
            let mut block = bordered(state)
                .border_style(pal.text(Role::BorderFocus))
                .title(Line::styled(title, pal.text(Role::Accent)));
            if rows > visible {
                block = block.title_bottom("Up/Down: scroll");
            }
            crate::hits::set_dialog(crate::hits::DialogHit {
                area,
                options: Vec::new(),
            });
            frame.render_widget(Clear, area);
            frame.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: false })
                    .scroll((u16::try_from(scroll).unwrap_or(u16::MAX), 0))
                    .block(block),
                area,
            );
            if dialog == Dialog::Rename
                && let Some(draft) = state.rename_input()
            {
                let before = draft.text().get(..draft.cursor()).unwrap_or_default();
                let room = usize::from(area.width.saturating_sub(3));
                let col = u16::try_from(display_width(before).min(room)).unwrap_or(0);
                frame.set_cursor_position(Position::new(area.x + 1 + col, area.y + 1));
            }
        }
    }
    if let Some(list) = state.slash_list() {
        draw_slash_list(state, &list, regions.composer, frame);
    } else if let Some(list) = state.mention_list() {
        draw_mention_list(state, &list, regions.composer, frame);
    }
    // A full screen view covers the footer.
    let covered = regions.is_smallest()
        && (state.views().overlay().is_some()
            || dialog_shown
            || state.focus() == Focus::Dialog(Dialog::LoginCommand));
    if !covered {
        frame.render_widget(footer::line(state, regions.footer.width), regions.footer);
    }
}

fn display_options(state: &State) -> DisplayOptions {
    if state.settings().ui.ascii {
        DisplayOptions::ascii()
    } else {
        DisplayOptions::unicode()
    }
}

fn inline_markdown_spans(pal: &Palette, text: &str, options: DisplayOptions) -> Vec<Span<'static>> {
    parse_inline_markdown(text, options)
        .into_iter()
        .map(|span| Span::styled(span.text, inline_style(pal, span.style)))
        .collect()
}

fn inline_style(pal: &Palette, style: InlineStyle) -> Style {
    let mut out = Style::new();
    if style.bold {
        out = out.bold();
    }
    if style.italic {
        out = out.italic();
    }
    if style.code {
        out = out.patch(pal.dim());
    }
    if style.strikethrough {
        out = out.crossed_out();
    }
    out
}

fn truncate_spans_ellipsis(
    spans: Vec<Span<'static>>,
    max_width: usize,
    options: DisplayOptions,
) -> Vec<Span<'static>> {
    let total: usize = spans.iter().map(|s| display_width(&s.content)).sum();
    if total <= max_width {
        return spans;
    }
    let (ellipsis, ellipsis_width) = if options.ascii {
        ("...", 3)
    } else {
        ("\u{2026}", 1)
    };
    let budget = max_width.saturating_sub(ellipsis_width);
    let mut out = Vec::new();
    let mut used = 0;
    for span in spans {
        let w = display_width(&span.content);
        if used + w <= budget {
            out.push(span);
            used += w;
        } else {
            if used < budget {
                let cut = truncate_to_width(&span.content, budget - used);
                if !cut.is_empty() {
                    out.push(Span::styled(cut, span.style));
                }
            }
            break;
        }
    }
    if max_width >= ellipsis_width {
        out.push(Span::raw(ellipsis));
    }
    out
}

/// The border characters of `ui.ascii`.
const ASCII_BORDER: ratatui::symbols::border::Set<'static> = ratatui::symbols::border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

/// A block with a border. With `ui.ascii`, the border has ASCII characters.
pub(crate) fn bordered(state: &State) -> Block<'static> {
    if state.settings().ui.ascii {
        Block::bordered().border_set(ASCII_BORDER)
    } else {
        Block::bordered()
    }
}

/// Draw `lines`, with the selected one reversed, so that the selection shows.
fn draw_rows(
    pal: &Palette,
    lines: Vec<Line<'static>>,
    selected: usize,
    area: Rect,
    frame: &mut Frame,
) {
    let room = usize::from(area.height);
    let total = lines.len();
    let top = (selected + 1).saturating_sub(room);
    crate::hits::set_list(crate::hits::ListHit {
        area,
        top,
        selected,
        len: lines.len(),
    });
    let shown: Vec<Line> = lines
        .into_iter()
        .enumerate()
        .skip(top)
        .take(room)
        .map(|(index, line)| {
            let line = if index == selected {
                line.style(pal.selected())
            } else {
                line
            };
            mark_row(pal, line, index == selected)
        })
        .collect();
    frame.render_widget(Text::from(shown), area);
    // The cursor of the terminal is on the first cell of the selected row.
    if selected >= top && selected - top < room && selected < total {
        let y = area.y + u16::try_from(selected - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(area.x, y));
    }
}

/// Without colour, the selected row starts with `>`. The other rows start
/// with a space, so that the text stays in its column.
fn mark_row(pal: &Palette, line: Line<'static>, selected: bool) -> Line<'static> {
    if pal.colours() {
        return line;
    }
    let mut spans = vec![Span::raw(if selected { "> " } else { "  " })];
    spans.extend(line.spans.iter().cloned());
    Line::from(spans).style(line.style)
}

/// The first column of the text column. Columns 0 to 2 are the gutter.
pub const TEXT_COLUMN: u16 = 4;
/// The least number of columns between the text and the fact of a row.
const FACT_GAP: usize = 2;

/// One row of the gutter and the text column of the `app-shell` capability.
#[derive(Clone, Debug, Default)]
pub struct GutterRow {
    /// The bar in column 0: the selection bar or the bar of a band.
    pub bar: Option<Span<'static>>,
    /// The icon in column 1.
    pub icon: Option<Span<'static>>,
    /// The text from column 4.
    pub text: Vec<Span<'static>>,
    /// The fact that ends in the column before the last column.
    pub fact: Option<Span<'static>>,
    /// The style of each cell of the row from column 1 to the column before
    /// the last, under the styles of the parts.
    pub fill: Style,
}

/// The line of `row` on a row of `width` columns. The text ends in the
/// column before the last. A text that does not fit beside the fact ends
/// with `…`, and the fact stays. The last column stays empty.
pub fn gutter_line(state: &State, row: GutterRow, width: u16) -> Line<'static> {
    let edge = usize::from(width).saturating_sub(1);
    let fill = row.fill;
    let blank = move |count: usize| Span::styled(" ".repeat(count), fill);
    // One cell of the gutter: the first character of `span`, or a space.
    let cell = |span: Option<Span<'static>>, style: Style| match span {
        Some(span) => {
            let text = truncate_to_width(&span.content, 1);
            let text = if text.is_empty() {
                " ".to_owned()
            } else {
                text
            };
            Span::styled(text, style.patch(span.style))
        }
        None => Span::styled(" ", style),
    };
    // The bar keeps its own style: the fill starts in column 1.
    let mut spans = vec![cell(row.bar, Style::new()), cell(row.icon, fill)];
    let text_column = usize::from(TEXT_COLUMN);
    if edge <= text_column {
        spans.truncate(edge);
        spans.push(blank(edge.saturating_sub(spans.len())));
        return Line::from(spans);
    }
    spans.push(blank(text_column - 2));
    let room = edge - text_column;
    let fact = row.fact.map(|fact| {
        Span::styled(
            truncate_to_width(&fact.content, room),
            fill.patch(fact.style),
        )
    });
    let fact_width = fact.as_ref().map_or(0, |fact| display_width(&fact.content));
    let text_room = match fact_width {
        0 => room,
        shown => room.saturating_sub(shown + FACT_GAP),
    };
    let text = fit_spans(row.text, text_room, display_options(state), fill);
    let text_width: usize = text.iter().map(|span| display_width(&span.content)).sum();
    spans.extend(text);
    spans.push(blank(room.saturating_sub(fact_width + text_width)));
    spans.extend(fact);
    Line::from(spans)
}

/// `spans` cut to `room` columns: a text that is wider ends with `…`
/// (ASCII `...`).
fn fit_spans(
    spans: Vec<Span<'static>>,
    room: usize,
    options: DisplayOptions,
    fill: Style,
) -> Vec<Span<'static>> {
    let total: usize = spans.iter().map(|span| display_width(&span.content)).sum();
    if total <= room {
        return spans
            .into_iter()
            .map(|span| Span::styled(span.content, fill.patch(span.style)))
            .collect();
    }
    let ellipsis = if options.ascii { "..." } else { "…" };
    let mut left = room.saturating_sub(display_width(ellipsis));
    let mut out = Vec::new();
    let mut last = fill;
    for span in spans {
        if left == 0 {
            break;
        }
        let text = truncate_to_width(&span.content, left);
        left -= display_width(&text);
        last = fill.patch(span.style);
        out.push(Span::styled(text, last));
    }
    if room >= display_width(ellipsis) {
        out.push(Span::styled(ellipsis, last));
    }
    out
}

/// The line of the selected row of a list: the selection bar `▌` (ASCII
/// `|`) in column 0 with the role `accent`, and the roles
/// `selection_background` and `selection_text` from column 1 to the column
/// before the last.
pub fn selected_line(state: &State, row: GutterRow, width: u16) -> Line<'static> {
    let pal = Palette::of(state);
    let bar = if state.settings().ui.ascii {
        "|"
    } else {
        "▌"
    };
    let selected = pal.selected();
    let row = GutterRow {
        bar: Some(Span::styled(bar, pal.text(Role::Accent))),
        icon: row.icon,
        text: row
            .text
            .into_iter()
            .map(|span| Span::styled(span.content, selected))
            .collect(),
        fact: row.fact.map(|span| Span::styled(span.content, selected)),
        fill: selected,
    };
    gutter_line(state, row, width)
}

/// The rows of a list with their parts in aligned columns. Each column is
/// as wide as its widest cell, with 2 spaces between two columns. The last
/// part of each row is its fact at the right edge, with the role
/// `text_dim`. When the columns do not fit, the first column ends with `…`.
pub fn list_columns(state: &State, rows: &[Vec<String>], width: u16) -> Vec<GutterRow> {
    let options = display_options(state);
    let parts = rows.iter().map(Vec::len).max().unwrap_or(0);
    if parts == 0 {
        return Vec::new();
    }
    let text_parts = parts.saturating_sub(1).max(1);
    let widest = |index: usize| {
        rows.iter()
            .filter_map(|row| row.get(index))
            .map(|cell| display_width(cell))
            .max()
            .unwrap_or(0)
    };
    let mut widths: Vec<usize> = (0..text_parts).map(widest).collect();
    let fact = if parts > 1 { widest(parts - 1) } else { 0 };
    let room = usize::from(width)
        .saturating_sub(1)
        .saturating_sub(usize::from(TEXT_COLUMN))
        .saturating_sub(if fact > 0 { fact + FACT_GAP } else { 0 });
    let others: usize = widths.iter().skip(1).map(|width| width + FACT_GAP).sum();
    widths[0] = widths[0].min(room.saturating_sub(others));
    let dim = Palette::of(state).dim();
    rows.iter()
        .map(|row| {
            let mut text = String::new();
            for (index, column) in widths.iter().enumerate() {
                let cell = row.get(index).map_or("", String::as_str);
                let cell = if index == 0 {
                    truncate_to_width_ellipsis(cell, *column, options)
                } else {
                    cell.to_owned()
                };
                if index + 1 < widths.len() {
                    let pad = column.saturating_sub(display_width(&cell)) + FACT_GAP;
                    text.push_str(&cell);
                    text.push_str(&" ".repeat(pad));
                } else {
                    text.push_str(&cell);
                }
            }
            GutterRow {
                text: vec![Span::raw(text.trim_end().to_owned())],
                fact: (parts > 1)
                    .then(|| row.get(parts - 1).cloned().unwrap_or_default())
                    .map(|cell| Span::styled(cell, dim)),
                ..GutterRow::default()
            }
        })
        .collect()
}
