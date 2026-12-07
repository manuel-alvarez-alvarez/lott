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
    PaletteView, QueueView, SPINNER_FRAME, SelectedAgent, SessionListRow, SlashList, State,
    ValuePickerRow, ValuePickerView, spinner_frame,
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
pub fn view_at_time(state: &State, frame: &mut Frame, now: Instant, wall: SystemTime) {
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

/// Draw the theme picker: one row for each theme. The selected row shows the
/// theme on the whole screen, so the rows stay plain.
fn draw_theme_picker(
    state: &State,
    picker: &lott_core::look_ops::ThemePickerView,
    area: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    let lines: Vec<Line<'static>> = picker
        .names
        .iter()
        .map(|name| Line::from(name.clone()))
        .collect();
    draw_rows(&pal, lines, picker.selected, area, frame);
}

/// Draw the row that replaces the composer in a child view.
fn draw_child_row(state: &State, row: &str, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let cut = truncate_to_width_ellipsis(row, usize::from(area.width), display_options(state));
    // The row sits at the bottom of the region of the composer.
    let rect = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
    frame.render_widget(Line::from(cut).style(pal.dim()), rect);
}

/// Draw the subagent list: the title row, then one row for each child.
fn draw_subagent_list(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(list) = state.subagent_list() else {
        return;
    };
    let width = usize::from(area.width);
    let title = if list.filter.is_empty() {
        "Subagents".to_owned()
    } else {
        format!("Subagents: {}", list.filter)
    };
    frame.render_widget(
        Line::from(title).style(pal.text(Role::Accent)),
        Rect::new(area.x, area.y, area.width, 1),
    );
    if area.height < 2 {
        return;
    }
    let ascii = state.settings().ui.ascii;
    let options = display_options(state);
    let lines: Vec<Line<'static>> = list
        .rows
        .iter()
        .map(|row| Line::from(truncate_to_width_ellipsis(&row.text(ascii), width, options)))
        .collect();
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    draw_rows(&pal, lines, list.selected, body, frame);
}

/// Draw the permission dialog. The full view takes the screen above the footer.
fn draw_permission(
    state: &State,
    layout: lott_core::PermissionLayout,
    regions: Regions,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    let area = if regions.is_smallest() {
        regions.screen
    } else if layout.full {
        let screen = frame.area();
        Rect::new(
            screen.x,
            screen.y,
            screen.width,
            screen.height.saturating_sub(1),
        )
    } else {
        let rows = u16::try_from(layout.rows.len()).unwrap_or(u16::MAX);
        regions.dialog(rows.saturating_add(2))
    };
    frame.render_widget(Clear, area);
    let block = bordered(state).border_style(pal.text(Role::BorderFocus));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    // The options of the dialog are the targets of a click.
    let options = layout
        .options
        .iter()
        .map(|option| {
            option.map(|(first, count)| {
                (
                    inner.y + u16::try_from(first).unwrap_or(u16::MAX),
                    u16::try_from(count).unwrap_or(u16::MAX),
                )
            })
        })
        .collect();
    crate::hits::set_dialog(crate::hits::DialogHit { area, options });
    let caret = layout.caret;
    let lines = styled_lines(state, layout.rows);
    frame.render_widget(Text::from(lines), inner);
    // The cursor of the terminal shows on the caret of a focused text field.
    if let Some((row, column)) = caret {
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        let column = u16::try_from(column).unwrap_or(u16::MAX);
        if row < inner.height && column < inner.width {
            frame.set_cursor_position(Position::new(inner.x + column, inner.y + row));
        }
    }
}

/// Draw the composer box, its placeholder or wrapped visible rows, and place
/// the terminal cursor at the caret when the composer has the focus.
/// The area of the text of the draft inside the composer box at `area`.
pub(crate) fn composer_text_area(state: &State, area: Rect) -> Rect {
    let inner = bordered(state).inner(area);
    let chips = state.shell_chips().len();
    let chip_height =
        u16::try_from(chips.min(usize::from(inner.height).saturating_sub(1))).unwrap_or(0);
    Rect::new(
        inner.x,
        inner.y + chip_height,
        inner.width,
        inner.height.saturating_sub(chip_height),
    )
}

fn draw_composer(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    let mut block = bordered(state);
    let labels = state.border_labels();
    for label in &labels {
        block = block.title(format!(" {label} "));
    }
    // The role `mode_other` shows while a mode name shows. The label gives the
    // state without the colour.
    let mode_shown = state.visible().and_then(composer::mode_label).is_some();
    if state.composer().shell_mode() {
        block = block.border_style(pal.text(Role::Shell));
    } else if mode_shown {
        block = block.border_style(pal.text(Role::ModeOther));
    } else if state.focus() == Focus::Composer {
        block = block.border_style(pal.text(Role::BorderFocus));
    } else {
        block = block.border_style(pal.text(Role::Border));
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    // The shell chips are rows of their own above the text of the draft.
    let chips = state.shell_chips();
    let chip_rows = chips.len().min(usize::from(inner.height) - 1);
    let first_chip = chips.len() - chip_rows;
    let chip_lines: Vec<Line> = chips[first_chip..]
        .iter()
        .map(|chip| Line::from(chip.clone()).style(pal.text(Role::Shell)))
        .collect();
    let chip_height = u16::try_from(chip_rows).unwrap_or(0);
    frame.render_widget(
        Text::from(chip_lines),
        Rect::new(inner.x, inner.y, inner.width, chip_height),
    );
    let inner = Rect::new(
        inner.x,
        inner.y + chip_height,
        inner.width,
        inner.height - chip_height,
    );

    let text_width = usize::from(inner.width);
    let visible_rows = usize::from(inner.height);
    let draft = state.composer();
    let options = display_options(state);

    if draft.is_empty() {
        if let Some(placeholder) = state.placeholder() {
            let placeholder = ascii_form(&placeholder, state.settings().ui.ascii);
            let first_line = placeholder.lines().next().unwrap_or_default();
            let cut = truncate_to_width_ellipsis(first_line, text_width, options);
            let line = Line::from(cut).style(pal.dim());
            frame.render_widget(line, Rect::new(inner.x, inner.y, inner.width, 1));
        }
        if state.focus() == Focus::Composer {
            frame.set_cursor_position(Position::new(inner.x, inner.y));
        }
        return;
    }

    let layout = draft.layout(text_width);
    let top = draft.view_top(&layout, visible_rows);
    let end = (top + visible_rows).min(layout.rows.len());
    let selection = state.vim_selection();
    let lines: Vec<Line> = (top..end)
        .map(|row| composer_row(&pal, &layout, draft, row, selection, options))
        .collect();
    frame.render_widget(Text::from(lines), inner);

    // The input hint of an agent command shows after the draft.
    if let Some(hint) = state.input_hint()
        && layout.rows.len() == 1
        && layout.cursor_col < text_width
    {
        let x = inner.x + u16::try_from(layout.cursor_col).unwrap_or(0);
        let room = text_width - layout.cursor_col;
        let cut = truncate_to_width_ellipsis(&hint, room, options);
        let area = Rect::new(x, inner.y, u16::try_from(room).unwrap_or(0), 1);
        frame.render_widget(Line::from(cut).style(pal.dim()), area);
    }

    // After a scroll with the wheel, the caret can be out of view: no cursor.
    if state.focus() == Focus::Composer && (top..top + visible_rows).contains(&layout.cursor_row) {
        let rel_y = layout.cursor_row - top;
        let rel_x = layout.cursor_col.min(text_width.saturating_sub(1));
        let x = inner.x + u16::try_from(rel_x).unwrap_or(0);
        let y = inner.y + u16::try_from(rel_y).unwrap_or(0);
        frame.set_cursor_position(Position::new(x, y));
    }
}

/// The line of the visual `row` of the draft, with the part in the vim
/// selection in the style of the roles `selection_background` and
/// `selection_text`.
fn composer_row(
    pal: &Palette,
    layout: &composer::DraftLayout,
    draft: &lott_core::Draft,
    row: usize,
    selection: Option<(usize, usize)>,
    options: DisplayOptions,
) -> Line<'static> {
    let Some(visual) = layout.rows.get(row).copied() else {
        return Line::default();
    };
    let Some((start, end)) = selection.filter(|(s, e)| *s <= visual.end && *e > visual.start)
    else {
        return Line::from(layout.display_row(draft, row, options));
    };
    let selected = pal.selected();
    let (a, b) = (start.max(visual.start), end.min(visual.end));
    let mut spans = vec![Span::raw(layout.display_slice(
        draft,
        visual.start,
        a,
        options,
    ))];
    if a < b {
        spans.push(Span::styled(
            layout.display_slice(draft, a, b, options),
            selected,
        ));
    } else if visual.is_logical_end && end > visual.end {
        // The selection holds the line break of this row.
        spans.push(Span::styled(" ", selected));
    }
    spans.push(Span::raw(layout.display_slice(
        draft,
        b.max(a),
        visual.end,
        options,
    )));
    Line::from(spans)
}

fn display_options(state: &State) -> DisplayOptions {
    if state.settings().ui.ascii {
        DisplayOptions::ascii()
    } else {
        DisplayOptions::unicode()
    }
}

/// Draw the query and the rows of the history search.
fn draw_history_search(state: &State, search: &HistorySearchView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let mut lines = vec![Line::from(truncate_to_width(
        &format!("> {}", search.query),
        width,
    ))];
    if let Some(message) = search.empty_message(state.has_prompt_history()) {
        lines.push(Line::from(message).style(pal.dim()));
    }
    let room = usize::from(area.height).saturating_sub(lines.len());
    let rows = search.rows();
    let top = (search.selected + 1).saturating_sub(room);
    let first_row = lines.len();
    lines.extend(
        rows.iter()
            .enumerate()
            .skip(top)
            .take(room)
            .map(|(index, row)| {
                let line = Line::from(truncate_to_width_ellipsis(row, width, options));
                let line = if index == search.selected {
                    line.style(pal.selected())
                } else {
                    line
                };
                mark_row(&pal, line, index == search.selected)
            }),
    );
    frame.render_widget(Text::from(lines), area);
    if rows.is_empty() {
        set_filter_cursor(frame, area, &search.query);
    } else if search.selected >= top && search.selected - top < room {
        let y = area.y + u16::try_from(first_row + search.selected - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(area.x, y));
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

/// Draw the filter and the rows of the command palette.
fn draw_palette(state: &State, palette: &PaletteView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height < 2 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let query = truncate_to_width(&format!("> {}", palette.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
    let lines = palette
        .rows
        .iter()
        .map(|row| {
            let tail = match (row.unavailable, &row.key) {
                (Some(reason), _) => format!("  {reason}"),
                (None, Some(key)) => format!("  {key}"),
                (None, None) => String::new(),
            };
            let text = format!("{}  {}{tail}", row.action.description, row.action.id);
            let line = Line::from(truncate_to_width_ellipsis(&text, width, options));
            if row.unavailable.is_some() {
                line.style(pal.dim())
            } else {
                line
            }
        })
        .collect();
    let rows = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if palette.rows.is_empty() {
        // No row has the focus: the cursor is at the end of the filter text.
        set_filter_cursor(frame, area, &palette.filter);
    }
    draw_rows(&pal, lines, palette.selected, rows, frame);
}

/// Draw the keys and the description of each row of the help.
fn draw_help(state: &State, help: &HelpView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let lines = help
        .rows
        .iter()
        .map(|row| {
            let text = format!("{}  {}", row.keys.join(", "), row.description);
            Line::from(truncate_to_width_ellipsis(&text, width, options))
        })
        .collect();
    let Some(hint) = help.hint.filter(|_| area.height > 1) else {
        draw_rows(&pal, lines, help.selected, area, frame);
        return;
    };
    let rows = Rect::new(area.x, area.y, area.width, area.height - 1);
    draw_rows(&pal, lines, help.selected, rows, frame);
    let line = Line::from(truncate_to_width_ellipsis(hint, width, options)).style(pal.dim());
    frame.render_widget(
        line,
        Rect::new(area.x, area.y + area.height - 1, area.width, 1),
    );
}

/// Draw the filter, status, rows and configuration notes of the agent picker.
fn draw_agent_picker(state: &State, picker: &AgentPickerView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let mut y = area.y;
    let bottom = area.y + area.height;

    let query = truncate_to_width(&format!("> {}", picker.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, y, area.width, 1));
    y += 1;

    if y < bottom
        && let Some(status) = picker.status.line()
    {
        let text = truncate_to_width_ellipsis(&status, width, options);
        frame.render_widget(
            Line::from(text).style(pal.dim()),
            Rect::new(area.x, y, area.width, 1),
        );
        y += 1;
    }

    // Reserve rows at the bottom for configuration notes when there is room
    // beyond at least one body row.
    let available = bottom.saturating_sub(y);
    let notes_count = if available > 1 && !state.notes().is_empty() {
        u16::try_from(state.notes().len())
            .unwrap_or(u16::MAX)
            .min(available - 1)
    } else {
        0
    };
    let body_height = available.saturating_sub(notes_count);

    if body_height > 0 {
        let body_area = Rect::new(area.x, y, area.width, body_height);
        if let Some(message) = picker.empty_message() {
            frame.render_widget(
                Paragraph::new(Line::from(message).style(pal.dim())).wrap(Wrap { trim: false }),
                body_area,
            );
        } else {
            let lines = picker
                .rows
                .iter()
                .map(|row| {
                    let text = match &row.kind {
                        AgentRowKind::Named { command } => {
                            format!("{}  {}  {}", row.name, command, row.readiness)
                        }
                        AgentRowKind::Registry {
                            version,
                            description,
                        } => {
                            let base = format!("{}  {}  {}", row.name, version, row.readiness);
                            match description {
                                Some(desc) if !desc.is_empty() => format!("{base}  {desc}"),
                                _ => base,
                            }
                        }
                    };
                    Line::from(truncate_to_width_ellipsis(&text, width, options))
                })
                .collect();
            draw_rows(&pal, lines, picker.selected, body_area, frame);
        }
    }

    if notes_count > 0 {
        let notes_y = y + body_height;
        let lines: Vec<Line> = state
            .notes()
            .iter()
            .take(usize::from(notes_count))
            .map(|n| {
                let text =
                    truncate_to_width_ellipsis(&format!("Warning: {}", n.text), width, options);
                Line::from(text).style(pal.text(Role::Warning))
            })
            .collect();
        frame.render_widget(
            Text::from(lines),
            Rect::new(area.x, notes_y, area.width, notes_count),
        );
    }
}

/// Draw the filter and rows of the `session.config` overlay.
fn draw_config_list(state: &State, list: &ConfigListView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let query = truncate_to_width(&format!("> {}", list.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
    if area.height < 2 {
        return;
    }
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if let Some(message) = list.empty_message() {
        frame.render_widget(
            Paragraph::new(Line::from(message).style(pal.dim())).wrap(Wrap { trim: false }),
            body,
        );
        return;
    }
    let lines = list
        .rows
        .iter()
        .map(|row| {
            let mut spans = vec![
                Span::raw(row.name.clone()),
                Span::raw("  "),
                if row.pending {
                    Span::styled(row.value_name.clone(), pal.dim())
                } else {
                    Span::raw(row.value_name.clone())
                },
            ];
            if let Some(desc) = &row.description {
                let md = inline_markdown_spans(&pal, desc, options);
                if !md.is_empty() {
                    spans.push(Span::raw("  "));
                    spans.extend(md);
                }
            }
            Line::from(truncate_spans_ellipsis(spans, width, options))
        })
        .collect();
    draw_rows(&pal, lines, list.selected, body, frame);
}

/// Draw the filter, group headings and value rows of a value picker.
fn draw_value_picker(state: &State, picker: &ValuePickerView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let query = truncate_to_width(&format!("> {}", picker.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
    if area.height < 2 {
        return;
    }
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if picker.rows.is_empty() {
        frame.render_widget(Line::from("No match").style(pal.dim()), body);
        // No row has the focus: the cursor is at the end of the filter text.
        set_filter_cursor(frame, area, &picker.filter);
        return;
    }
    let check = if options.ascii { "+ " } else { "✓ " };
    let lines: Vec<Line<'static>> = picker
        .rows
        .iter()
        .map(|row| match row {
            ValuePickerRow::Heading(heading) => {
                Line::from(truncate_to_width_ellipsis(heading, width, options))
                    .style(pal.text(Role::Accent))
            }
            ValuePickerRow::Value {
                name,
                thought_level,
                description,
                is_current,
                is_selected,
                ..
            } => {
                let mut spans = Vec::new();
                if *is_current {
                    spans.push(Span::raw(check));
                } else {
                    spans.push(Span::raw("  "));
                }
                if let Some(level) = thought_level {
                    spans.push(Span::raw(ascii_form(
                        &format!("{name} · {level}"),
                        state.settings().ui.ascii,
                    )));
                } else {
                    spans.push(Span::raw(name.clone()));
                }
                if let Some(desc) = description {
                    let md = inline_markdown_spans(&pal, desc, options);
                    if !md.is_empty() {
                        spans.push(Span::raw("  "));
                        spans.extend(md);
                    }
                }
                let line = Line::from(truncate_spans_ellipsis(spans, width, options));
                let line = if *is_selected {
                    line.style(pal.selected())
                } else {
                    line
                };
                mark_row(&pal, line, *is_selected)
            }
        })
        .collect();
    let room = usize::from(body.height);
    let selected_row = picker.selected_row.unwrap_or(0);
    let mut top = (selected_row + 1).saturating_sub(room);
    if top > 0
        && selected_row == top
        && matches!(picker.rows.get(top - 1), Some(ValuePickerRow::Heading(_)))
    {
        top -= 1;
    }
    let shown: Vec<Line> = lines.into_iter().skip(top).take(room).collect();
    frame.render_widget(Text::from(shown), body);
    if let Some(row) = picker
        .selected_row
        .filter(|row| *row >= top && row - top < room)
    {
        let y = body.y + u16::try_from(row - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(body.x, y));
    }
}

/// Put the cursor of the terminal after the filter text on the first row of
/// `area`, which shows `> <filter>`.
fn set_filter_cursor(frame: &mut Frame, area: Rect, filter: &str) {
    let end = u16::try_from(display_width(&format!("> {filter}"))).unwrap_or(u16::MAX);
    frame.set_cursor_position(Position::new(
        area.x + end.min(area.width.saturating_sub(1)),
        area.y,
    ));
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

/// Draw the filter and the rows of the queue overlay.
fn draw_queue(state: &State, queue: &QueueView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    if queue.empty {
        let text = truncate_to_width("The queue is empty", width);
        frame.render_widget(
            Line::from(text).style(pal.dim()),
            Rect::new(area.x, area.y, area.width, 1),
        );
        return;
    }
    let body = if !queue.filter.is_empty() && area.height >= 2 {
        let query = truncate_to_width(&format!("> {}", queue.filter), width);
        frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
        Rect::new(area.x, area.y + 1, area.width, area.height - 1)
    } else {
        area
    };
    if queue.rows.is_empty() {
        let text = truncate_to_width("No match", width);
        frame.render_widget(
            Line::from(text).style(pal.dim()),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }
    let lines = queue
        .rows
        .iter()
        .map(|row| Line::from(truncate_to_width_ellipsis(&row.text, width, options)))
        .collect();
    draw_rows(&pal, lines, queue.selected, body, frame);
}

/// Draw the slash list above the composer.
fn draw_slash_list(state: &State, list: &SlashList, composer: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    let height = u16::try_from(list.rows.len())
        .unwrap_or(u16::MAX)
        .min(composer.y)
        .min(8);
    if height == 0 || composer.width == 0 {
        return;
    }
    let area = Rect::new(composer.x, composer.y - height, composer.width, height);
    frame.render_widget(Clear, area);
    let width = usize::from(area.width);
    let options = display_options(state);
    let lines = list
        .rows
        .iter()
        .map(|row| {
            let text = format!("{}  {}  {}", row.name, row.description, row.source);
            Line::from(truncate_to_width_ellipsis(&text, width, options))
        })
        .collect();
    draw_rows(&pal, lines, list.selected, area, frame);
}

/// Draw the mention list above the composer: at most 8 rows including the
/// `Indexing` and `Too many files · type a longer path` banners. Long paths
/// are cut from the start with `…` (ASCII `...`).
fn draw_mention_list(state: &State, list: &MentionList, composer: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    let max_height = u16::try_from(attachments::MENTION_POPUP_MAX_ROWS)
        .unwrap_or(8)
        .min(composer.y);
    if max_height == 0 || composer.width == 0 {
        return;
    }
    let width = usize::from(composer.width);
    let options = display_options(state);
    let banners = usize::from(list.indexing) + usize::from(list.at_limit);
    let room = usize::from(max_height).saturating_sub(banners);

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(usize::from(max_height));
    if list.indexing {
        lines.push(
            Line::from(truncate_to_width(attachments::INDEXING_BANNER, width)).style(pal.dim()),
        );
    }
    if list.rows.is_empty() {
        if !list.indexing && room > 0 {
            lines.push(
                Line::from(truncate_to_width(attachments::NO_FILE_MATCHES, width)).style(pal.dim()),
            );
        }
    } else if room > 0 {
        let top = (list.selected + 1).saturating_sub(room);
        for (index, entry) in list.rows.iter().enumerate().skip(top).take(room) {
            let text = truncate_start_ellipsis(&entry.path, width, options);
            let line = Line::from(text);
            let line = if index == list.selected {
                line.style(pal.selected())
            } else {
                line
            };
            lines.push(mark_row(&pal, line, index == list.selected));
        }
    }
    if list.at_limit {
        lines.push(
            Line::from(truncate_to_width(
                &ascii_form(
                    attachments::TOO_MANY_FILES_BANNER,
                    state.settings().ui.ascii,
                ),
                width,
            ))
            .style(pal.dim()),
        );
    }

    let height = u16::try_from(lines.len())
        .unwrap_or(u16::MAX)
        .min(max_height);
    if height == 0 {
        return;
    }
    let area = Rect::new(composer.x, composer.y - height, composer.width, height);
    frame.render_widget(Clear, area);
    frame.render_widget(Text::from(lines), area);
}

/// The rows of text of the composer.
fn text_rows(state: &State, area: Rect) -> u16 {
    let limit = composer::row_limit(state.settings().composer.max_rows, area.height);
    let draft_rows = if state.composer().is_empty() {
        1
    } else {
        let width = usize::from(area.width.saturating_sub(2)).max(1);
        state.composer().layout(width).rows.len()
    };
    // The rows of the shell chips count as text rows.
    let rows = (draft_rows + state.shell_chips().len()).clamp(1, limit);
    u16::try_from(rows).unwrap_or(u16::MAX)
}

/// The text of the status row at `now`, with its spinner frame.
fn status_text(state: &State, now: Instant) -> Option<String> {
    let row = state.status_row(now)?;
    if !row.spinner {
        return Some(row.text);
    }
    let session = state.on_screen()?;
    let elapsed = session.elapsed(now).unwrap_or_default();
    let step = if state.settings().ui.animations {
        usize::try_from(elapsed.as_millis() / SPINNER_FRAME.as_millis()).unwrap_or(0)
    } else {
        0
    };
    Some(format!(
        "{} {}",
        spinner_frame(step, state.settings().ui.ascii),
        row.text
    ))
}

/// The rows of the live area of the visible session. The task of each
/// capability gives the final text of its rows.
fn live_area(state: &State, now: Instant, width: u16) -> LiveArea {
    if state.visible().is_none() {
        return LiveArea::default();
    }
    let status = status_text(state, now);
    let plan_styled = state.plan_rows(width);
    let plan = plan_styled.iter().map(|row| row.plain_text()).collect();
    let queue = state.queue_rows();
    LiveArea {
        subagents: state.subagents_row(),
        background: state.background_row(),
        status,
        plan,
        plan_styled,
        queue,
    }
}

/// Draw the plans of the plan view, with the head row of the plan of the
/// item cursor reversed.
fn draw_plan_view(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let view = state.plan_view(area.width, area.height);
    if let Some(message) = view.message {
        frame.render_widget(Line::from(message), area);
        return;
    }
    let head = view.cursor.map(|rows| rows.start);
    let lines: Vec<Line> = styled_lines(state, view.rows)
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            if Some(index) == head {
                line.style(pal.selected())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Text::from(lines), area);
}

/// Draw the diff review: the header, the file list and the diff of the
/// selected file, with the selected file reversed.
fn draw_review(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let view = state.review_view(area.width, area.height);
    let width = usize::from(area.width);
    let options = display_options(state);
    let mut lines: Vec<Line> = vec![
        Line::from(truncate_to_width_ellipsis(&view.header, width, options))
            .style(pal.text(Role::Accent)),
        Line::from(truncate_to_width_ellipsis(view.help, width, options)).style(pal.dim()),
    ];
    if let Some(message) = view.message {
        lines.push(Line::from(message));
        frame.render_widget(Text::from(lines), area);
        return;
    }
    for file in &view.files {
        let line = Line::from(file.text.clone());
        let line = if file.selected {
            line.style(pal.selected())
        } else {
            line
        };
        // The text of the file already starts with the mark.
        lines.push(line);
    }
    let files = view.files.len();
    if view.input_cursor.is_none()
        && let Some(index) = view.files.iter().position(|file| file.selected)
    {
        let y = area.y + u16::try_from(2 + index).unwrap_or(u16::MAX);
        if y < area.bottom() {
            frame.set_cursor_position(Position::new(area.x, y));
        }
    }
    lines.extend(styled_lines(state, view.rows));
    frame.render_widget(Text::from(lines), area);
    if let Some((row, column)) = view.input_cursor {
        let y = area.y + u16::try_from(2 + files + row).unwrap_or(u16::MAX);
        let x = area.x + u16::try_from(column).unwrap_or(u16::MAX);
        if y < area.bottom() && x < area.right() {
            frame.set_cursor_position(Position::new(x, y));
        }
    }
}

/// Draw the session list overlay across the full overlay width: header on row 0,
/// optional filter row when active, then live, stored and status rows.
fn draw_session_list(state: &State, area: Rect, wall: SystemTime, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(list) = state.session_list_at(wall) else {
        return;
    };
    let width = usize::from(area.width);
    let options = display_options(state);
    let header = truncate_to_width(&list.header, width);
    frame.render_widget(
        Line::from(header).style(pal.text(Role::Accent)),
        Rect::new(area.x, area.y, area.width, 1),
    );
    if area.height < 2 {
        return;
    }
    let body = if !list.filter.is_empty() && area.height >= 3 {
        let query = truncate_to_width(&format!("> {}", list.filter), width);
        frame.render_widget(
            Line::from(query),
            Rect::new(area.x, area.y + 1, area.width, 1),
        );
        Rect::new(area.x, area.y + 2, area.width, area.height - 2)
    } else {
        Rect::new(area.x, area.y + 1, area.width, area.height - 1)
    };
    let lines: Vec<Line<'static>> = list
        .rows
        .iter()
        .map(|row| {
            let text = session_list::format_row(row, width, options);
            let line = Line::from(text);
            match row {
                SessionListRow::Loading | SessionListRow::Disconnected | SessionListRow::Empty => {
                    line.style(pal.dim())
                }
                SessionListRow::Error(_) => line.style(pal.text(Role::Error)),
                _ => line,
            }
        })
        .collect();
    draw_rows(&pal, lines, list.selected, body, frame);
}

fn overlay_title(state: &State, overlay: Overlay) -> String {
    match overlay {
        Overlay::SessionList => "Sessions".to_owned(),
        Overlay::SubagentList => "Subagents".to_owned(),
        Overlay::ThemePicker => "Theme".to_owned(),
        Overlay::TranscriptViewer => "Transcript".to_owned(),
        Overlay::HistorySearch => "History".to_owned(),
        Overlay::ProtocolLog => "Protocol log".to_owned(),
        Overlay::Status => "Status".to_owned(),
        Overlay::Palette => "Commands".to_owned(),
        Overlay::Help => "Help".to_owned(),
        Overlay::AgentPicker => "Agents".to_owned(),
        Overlay::ConfigList => "Config".to_owned(),
        Overlay::ValuePicker => "Options".to_owned(),
        Overlay::Queue => "Queue".to_owned(),
        Overlay::PlanView => "Plan".to_owned(),
        Overlay::Review => "Review".to_owned(),
        Overlay::Login => format!("Log in to {}", state.agent_name()),
    }
}

/// Draw the login overlay: waiting state, no-methods state, or filterable method list.
fn draw_login(state: &State, login: &LoginView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    if let Some(name) = &login.waiting {
        let text = truncate_to_width_ellipsis(&format!("Waiting for {name}"), width, options);
        frame.render_widget(Line::from(text), Rect::new(area.x, area.y, area.width, 1));
        return;
    }
    if !login.has_methods {
        let mut lines = vec![Line::from("The agent gave no login method")];
        if !login.error_output.is_empty() {
            lines.push(Line::default());
            for err in &login.error_output {
                lines.push(Line::from(truncate_to_width_ellipsis(err, width, options)));
            }
        }
        lines.push(Line::default());
        lines.push(Line::from(format!(
            "Log in with {} outside lott, then run /restart",
            login.program_name
        )));
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
        return;
    }
    let mut y = area.y;
    let bottom = area.y + area.height;
    let query = truncate_to_width(&format!("> {}", login.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, y, area.width, 1));
    y += 1;

    if let Some(error) = &login.error
        && y < bottom
    {
        let text = truncate_to_width_ellipsis(error, width, options);
        frame.render_widget(
            Line::from(text).style(pal.text(Role::Error)),
            Rect::new(area.x, y, area.width, 1),
        );
        y += 1;
    }

    let body_height = usize::from(bottom.saturating_sub(y));
    if body_height == 0 {
        return;
    }

    let mut all_lines: Vec<Line<'static>> = Vec::new();
    let mut selected_range: (usize, usize) = (0, 0);
    for (index, row) in login.rows.iter().enumerate() {
        let start = all_lines.len();
        let name = truncate_to_width_ellipsis(&row.name, width, options);
        let name_line = if index == login.selected {
            Line::from(name).style(pal.selected())
        } else {
            Line::from(name)
        };
        all_lines.push(mark_row(&pal, name_line, index == login.selected));
        if let Some(desc) = &row.description {
            for desc_line in auth::format_description_lines(desc, width, options) {
                all_lines.push(Line::from(desc_line).style(pal.dim()));
            }
        }
        let end = all_lines.len();
        if index == login.selected {
            selected_range = (start, end);
        }
    }
    let top = selected_range.1.saturating_sub(body_height);
    let visible: Vec<Line> = all_lines.into_iter().skip(top).take(body_height).collect();
    let body_area = Rect::new(
        area.x,
        y,
        area.width,
        u16::try_from(body_height).unwrap_or(0),
    );
    frame.render_widget(Text::from(visible), body_area);
    if !login.rows.is_empty() && selected_range.0 >= top && selected_range.0 - top < body_height {
        let row_y = y + u16::try_from(selected_range.0 - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(area.x, row_y));
    } else if login.rows.is_empty() {
        set_filter_cursor(frame, area, &login.filter);
    }
}

/// Draw the protocol log overlay across the full overlay width (so narrow 40-col
/// rows keep all 40 columns without side borders).
fn draw_protocol_log(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let log = state.protocol_log();
    let ascii = state.settings().ui.ascii;
    let sep = if ascii { "-" } else { "·" };
    let header = truncate_to_width(
        &format!("Protocol log {sep} {}", log.section().title()),
        usize::from(area.width),
    );
    frame.render_widget(
        Line::from(header).style(pal.text(Role::Accent)),
        Rect::new(area.x, area.y, area.width, 1),
    );

    let searching = log.is_searching() && area.height >= 2;
    let search_rows = u16::from(searching);
    let body_height = area.height.saturating_sub(1 + search_rows);

    if body_height > 0 {
        let body_area = Rect::new(area.x, area.y + 1, area.width, body_height);
        let visible = log.visible_rows(area.width, usize::from(body_height), ascii);
        if visible.is_empty() {
            let empty = match log.section() {
                LogSection::Messages => "No messages",
                LogSection::ErrorOutput => "No error output",
            };
            frame.render_widget(
                Line::from(truncate_to_width(empty, usize::from(area.width))).style(pal.dim()),
                Rect::new(body_area.x, body_area.y, body_area.width, 1),
            );
        } else {
            let visible_selected = visible.iter().position(|row| row.selected);
            let lines: Vec<Line> = visible
                .into_iter()
                .map(|row| {
                    let selected = row.selected;
                    let line = Line::from(row.text);
                    let line = if selected {
                        line.style(pal.selected())
                    } else if row.is_detail {
                        line.style(pal.dim())
                    } else {
                        line
                    };
                    mark_row(&pal, line, selected)
                })
                .collect();
            frame.render_widget(Text::from(lines), body_area);
            if let Some(index) = visible_selected
                && !searching
            {
                frame.set_cursor_position(Position::new(
                    body_area.x,
                    body_area.y + u16::try_from(index).unwrap_or(0),
                ));
            }
        }
    }

    if searching {
        let search_y = area.y + area.height - 1;
        let prompt = format!("/{}", log.search_input());
        let shown = truncate_to_width(&prompt, usize::from(area.width));
        frame.render_widget(
            Line::from(shown.clone()),
            Rect::new(area.x, search_y, area.width, 1),
        );
        let col = display_width(&shown).min(usize::from(area.width.saturating_sub(1)));
        let x = area.x + u16::try_from(col).unwrap_or(0);
        frame.set_cursor_position(Position::new(x, search_y));
    }
}

fn dialog_content(state: &State, dialog: Dialog) -> (&'static str, Vec<Line<'static>>) {
    let pal = Palette::of(state);
    match dialog {
        Dialog::Consent => {
            let mut lines: Vec<Line> = state
                .consent_lines()
                .unwrap_or_default()
                .into_iter()
                .map(Line::from)
                .collect();
            lines.push(Line::from("Enter: start  Esc: back").style(pal.dim()));
            ("Registry agent", lines)
        }
        Dialog::Confirm => (
            "Confirm",
            vec![
                Line::from(state.confirmation_text().unwrap_or_default().to_owned()),
                Line::from(ascii_form("y: yes · n: no", state.settings().ui.ascii))
                    .style(pal.dim()),
            ],
        ),
        Dialog::Rename => (
            "Title",
            vec![Line::from(
                state
                    .rename_input()
                    .map(|draft| draft.text().to_owned())
                    .unwrap_or_default(),
            )],
        ),
        Dialog::Quit { working } => (
            "Quit",
            vec![
                Line::from(format!("Quit? Sessions that still work: {working}")),
                Line::from("y: quit  n: stay").style(pal.dim()),
            ],
        ),
        Dialog::Restart { working } => (
            "Restart",
            vec![
                Line::from(format!(
                    "Restart the agent? Sessions that still work: {working}"
                )),
                Line::from("y: restart  n: keep the agent").style(pal.dim()),
            ],
        ),
        // The permission dialog has its own rows.
        Dialog::Permission => ("Permission", Vec::new()),
        Dialog::Question => ("Question", Vec::new()),
        Dialog::LoginCommand => ("Run this command to log in?", Vec::new()),
        Dialog::Logout => (
            "Log out",
            vec![
                Line::from(format!("Log out of {}?", state.agent_name())),
                Line::from(ascii_form("y: yes · n: no", state.settings().ui.ascii))
                    .style(pal.dim()),
            ],
        ),
    }
}

/// Draw the scrollable terminal login command confirmation dialog so every
/// wrapped command character and environment row is accessible before
/// confirmation, even on narrow or short screens.
fn draw_login_confirm(state: &State, regions: Regions, frame: &mut Frame) {
    let pal = Palette::of(state);
    let Some(confirm) = state.login_confirm() else {
        return;
    };
    let ascii = state.settings().ui.ascii;
    let inner_width = usize::from(regions.composer.width.saturating_sub(2)).max(1);
    let layout = confirm.layout(inner_width, ascii);
    let requested = u16::try_from(layout.lines.len().saturating_add(1))
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let area = regions.dialog(requested);
    frame.render_widget(Clear, area);
    let block = bordered(state)
        .border_style(pal.text(Role::BorderFocus))
        .title(Line::styled(
            "Run this command to log in?",
            pal.text(Role::Accent),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let has_hint = inner.height >= 2;
    let body_height = if has_hint {
        usize::from(inner.height - 1)
    } else {
        usize::from(inner.height)
    };
    let total = layout.lines.len();
    let max_scroll = total.saturating_sub(body_height);
    let scroll_top = confirm.scroll.min(max_scroll);

    let selected_at = layout
        .lines
        .iter()
        .skip(scroll_top)
        .take(body_height)
        .position(|row| matches!(row.kind, LoginConfirmLineKind::Env { selected: true, .. }));
    let visible: Vec<Line<'static>> = layout
        .lines
        .into_iter()
        .skip(scroll_top)
        .take(body_height)
        .map(|row| {
            let line = Line::from(row.text);
            match row.kind {
                LoginConfirmLineKind::Command => line,
                LoginConfirmLineKind::Warning => line.style(pal.text(Role::Warning)),
                LoginConfirmLineKind::Env {
                    risky, selected, ..
                } => {
                    let line = if selected {
                        line.style(pal.selected())
                    } else if risky {
                        line.style(pal.text(Role::Warning))
                    } else {
                        line
                    };
                    mark_row(&pal, line, selected)
                }
            }
        })
        .collect();
    let body_area = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        u16::try_from(body_height).unwrap_or(0),
    );
    frame.render_widget(Text::from(visible), body_area);
    if let Some(index) = selected_at {
        frame.set_cursor_position(Position::new(
            body_area.x,
            body_area.y + u16::try_from(index).unwrap_or(0),
        ));
    }

    if has_hint {
        let sep = if ascii { " - " } else { " · " };
        let hint = if total > body_height {
            let first = scroll_top + 1;
            let last = (scroll_top + body_height).min(total);
            let nav = if ascii {
                "Up/Down PgUp/PgDn"
            } else {
                "↑/↓ PgUp/PgDn"
            };
            if confirm.env.is_empty() {
                format!("{first}-{last}/{total}{sep}{nav}{sep}y/n")
            } else {
                format!("{first}-{last}/{total}{sep}{nav}{sep}Space{sep}y/n")
            }
        } else if confirm.env.is_empty() {
            format!("y: yes{sep}n: no")
        } else {
            format!("Space: toggle{sep}y: yes{sep}n: no")
        };
        let hint_text =
            truncate_to_width_ellipsis(&hint, usize::from(inner.width), display_options(state));
        let hint_area = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
        frame.render_widget(Line::from(hint_text).style(pal.dim()), hint_area);
    }
}

/// The start view text for an agent that offers no sessions.
const NO_SESSIONS: &str = "The agent offers no sessions";

/// The name and the version, the connection state, then each note.
fn start_view(state: &State) -> Text<'_> {
    let pal = Palette::of(state);
    let mut text = Text::from(Line::from(format!("lott {VERSION}")).style(pal.text(Role::Accent)));
    text.lines.extend(connection(state).lines);
    text.lines
        .extend(state.registry_start_lines().into_iter().map(Line::from));
    if let Some(error) = state.setup_failure() {
        text.lines
            .push(Line::from("Session failed").style(pal.text(Role::Error)));
        text.lines.push(Line::from(error));
    } else if state.abilities().no_sessions
        && matches!(state.connection(), Connection::Connected { .. })
    {
        text.lines.push(Line::from(NO_SESSIONS));
    } else if let Some(notice) = state.start_login_notice() {
        text.lines
            .push(Line::from(notice).style(pal.text(Role::Warning)));
    } else if state.visible().is_some_and(|session| session.is_starting()) {
        text.lines.push(Line::from("Starting session"));
    }
    if !state.notes().is_empty() || !state.pending_session_notes().is_empty() {
        text.lines.push(Line::default());
    }
    text.lines
        .extend(state.notes().iter().map(|n| note(&pal, n)));
    text.lines.extend(
        state
            .pending_session_notes()
            .iter()
            .map(|n| Line::from(format!("Warning: {}", n.text)).style(pal.text(Role::Warning))),
    );
    text
}

fn note<'a>(pal: &Palette, note: &'a Note) -> Line<'a> {
    match note.level {
        NoteLevel::Warning => {
            Line::from(format!("Warning: {}", note.text)).style(pal.text(Role::Warning))
        }
    }
}

/// The text of the connection state. The state holds only safe agent text.
fn connection(state: &State) -> Text<'_> {
    match state.connection() {
        Connection::Unselected => Text::default(),
        Connection::Connecting if state.package_start_text().is_some() => {
            Text::from(state.package_start_text().unwrap_or_default())
        }
        Connection::Connecting => {
            match state.selected_agent().and_then(SelectedAgent::display_name) {
                Some(name) => Text::from(format!("Connecting: {name}")),
                None => Text::from("Connecting"),
            }
        }
        Connection::Connected { name } => Text::from(format!("Connected: {name}")),
        Connection::Failed(failure) => failed(&Palette::of(state), failure, &state.failure_hints()),
    }
}

fn failed<'a>(pal: &Palette, failure: &'a AgentFailure, hints: &[String]) -> Text<'a> {
    let summary = failure.kind.to_string();
    let mut lines = vec![Line::from(summary).style(pal.text(Role::Error))];
    for hint in hints {
        lines.push(Line::from(hint.clone()));
    }
    if !failure.error_output.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from("Agent error output:").style(pal.dim()));
        lines.extend(
            failure
                .error_output
                .iter()
                .map(|line| Line::from(line.as_str())),
        );
    }
    Text::from(lines)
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
