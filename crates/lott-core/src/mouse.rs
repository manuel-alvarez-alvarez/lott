//! The mouse: the wheel, the clicks and the selection of text (capability
//! `terminal-integration`). The terminal loop finds the view under the
//! pointer and gives these events to the state.

use std::time::Instant;

use crate::model::{Item, MessageKind};
use crate::settings::Mouse;
use crate::shell::{Dialog, Focus, Overlay};
use crate::transcript::{self, TranscriptRow};
use crate::{CopyRequest, State};

/// The rows that one step of the mouse wheel scrolls (reason: the common
/// step of terminals and editors).
const WHEEL_ROWS: usize = 3;

/// A view that the wheel scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelView {
    Transcript,
    Viewer,
    List,
    Dialog,
    Composer,
}

/// A click of the left button on a target. Row and column count from the
/// first cell of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// A cell of the text of the composer.
    Composer { row: u16, column: u16 },
    /// A row of the list that has the focus. `delta` counts the rows from the
    /// selected row.
    List { delta: i32 },
    /// An option of the dialog that has the focus.
    DialogOption(usize),
    /// A row of the transcript, in a view of `width` by `height`.
    TranscriptRow { row: u16, width: u16, height: u16 },
}

/// A view in which a drag selects text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectView {
    Transcript,
    Viewer,
}

/// The step of a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Start,
    Drag,
    End,
}

/// One step of a drag with the left button, at a cell of a view of `width` by
/// `height` cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Select {
    pub view: SelectView,
    pub phase: Phase,
    pub column: u16,
    pub row: u16,
    pub width: u16,
    pub height: u16,
}

/// The selection of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    view: SelectView,
    anchor: (u16, u16),
    pointer: (u16, u16),
    width: u16,
    height: u16,
}

/// The selected cells, from the first to the last, as `(column, row)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectedCells {
    pub view: SelectView,
    pub start: (u16, u16),
    pub end: (u16, u16),
}

impl State {
    /// Scroll `view` by `steps` steps of the wheel in one direction.
    pub(crate) fn wheel(&mut self, view: WheelView, up: bool, steps: usize, now: Instant) {
        if self.settings.ui.mouse == Mouse::Off || steps == 0 {
            return;
        }
        // The steps have one direction, so one move by all of them has the
        // same clamp at the end as one move for each.
        let count = WHEEL_ROWS.saturating_mul(steps);
        let focus = self.focus();
        let id = if up { "list.up" } else { "list.down" };
        match (view, focus) {
            (WheelView::Transcript, Focus::Composer) => {
                self.scroll_on_screen(|session, scene, viewport| {
                    if up {
                        transcript::scroll_up_by(session, scene, viewport, count)
                    } else {
                        transcript::scroll_down_by(session, scene, viewport, count)
                    }
                });
            }
            (WheelView::Viewer, Focus::Overlay(Overlay::TranscriptViewer)) => {
                let by = isize::try_from(count).unwrap_or(isize::MAX);
                self.scroll_viewer(if up { -by } else { by });
            }
            (WheelView::List, Focus::Overlay(overlay)) if overlay != Overlay::TranscriptViewer => {
                self.move_cursor(id, count, now);
            }
            (WheelView::Dialog, Focus::Dialog(_)) => self.move_cursor(id, count, now),
            (WheelView::Composer, Focus::Composer) => {
                let width = self.composer_text_width();
                let visible = self.composer_visible_rows();
                let by = isize::try_from(count).unwrap_or(isize::MAX);
                let by = if up { -by } else { by };
                self.composer_mut().scroll_view(width, visible, by);
            }
            _ => {}
        }
    }

    /// Run `id`, `list.up` or `list.down`, `moves` times or to the end of
    /// the list.
    fn move_cursor(&mut self, id: &str, moves: usize, now: Instant) {
        for _ in 0..moves {
            let before = self.list_cursors();
            self.run_id(id, now);
            // A list clamps at its ends. A move that changes no cursor is at
            // an end, and so is each move after it.
            if self.list_cursors() == before {
                break;
            }
        }
    }

    /// The cursor of each list and dialog that `list.up` and `list.down` move.
    /// A new one goes here too: without it, the wheel moves it by one row only.
    fn list_cursors(&self) -> ([usize; 16], Option<String>) {
        let confirm = self.login.confirm.as_ref();
        (
            [
                self.permission.selected,
                self.consent_scroll(),
                usize::from(self.update_choice().is_some_and(|c| c.keep_selected)),
                confirm.map_or(0, |confirm| confirm.selected),
                confirm.map_or(0, |confirm| confirm.scroll),
                self.session_list.selected,
                self.search.selected,
                self.palette.selected,
                self.help.selected,
                self.agent_picker.selected,
                self.config_list.selected,
                self.value_picker.selected,
                self.queue_overlay.selected,
                self.login.selected,
                self.subagent_list.selected,
                self.providers.selected,
            ],
            self.look
                .picker
                .as_ref()
                .map(|picker| picker.selected.clone()),
        )
    }

    pub(crate) fn click(&mut self, click: Click, now: Instant) {
        if self.settings.ui.mouse != Mouse::On {
            return;
        }
        match (click, self.focus()) {
            (Click::Composer { row, column }, Focus::Composer) if !self.in_child_view() => {
                let visible = self.composer_visible_rows();
                self.edit_composer(|draft, width| {
                    draft.click_cell(width, visible, row.into(), column.into());
                });
            }
            (Click::List { delta }, Focus::Overlay(overlay))
                if overlay != Overlay::TranscriptViewer =>
            {
                let id = if delta < 0 { "list.up" } else { "list.down" };
                for _ in 0..delta.unsigned_abs() {
                    self.run_id(id, now);
                }
                self.run_id("list.accept", now);
            }
            (Click::DialogOption(option), Focus::Dialog(Dialog::Permission)) => {
                self.click_permission_option(option, now);
            }
            (Click::TranscriptRow { row, width, height }, Focus::Composer) => {
                let frame = self.transcript_frame_at(width, height, self.clock());
                let Some(row) = frame.rows.get(usize::from(row)) else {
                    return;
                };
                if row.new_mark {
                    self.scroll_transcript_bottom();
                    return;
                }
                let Some(index) = row.item else {
                    return;
                };
                self.toggle_clicked_item(index, row.run);
            }
            _ => {}
        }
    }

    /// Open the tool call or the thought at `index` of the timeline, or fold
    /// it when it is open. A different item does nothing.
    fn toggle_clicked_item(&mut self, index: usize, run: bool) {
        let Some(session) = self.on_screen_mut() else {
            return;
        };
        let foldable = match session.timeline.items().get(index) {
            Some(Item::ToolCall(_)) => true,
            Some(Item::Message(message)) => message.kind == MessageKind::Thought,
            _ => false,
        };
        if foldable {
            transcript::toggle_item_at(session, index, run);
            self.reanchor_on_screen();
        }
    }

    pub(crate) fn select(&mut self, select: Select) {
        if self.settings.ui.mouse != Mouse::On {
            return;
        }
        let cell = (select.column, select.row);
        match select.phase {
            Phase::Start => {
                self.selection = Some(Selection {
                    view: select.view,
                    anchor: cell,
                    pointer: cell,
                    width: select.width,
                    height: select.height,
                });
            }
            Phase::Drag => {
                let last = self.selection_rows(select).len().saturating_sub(1);
                if let Some(selection) = &mut self.selection {
                    let row = usize::from(select.row).min(last);
                    selection.pointer = (select.column, u16::try_from(row).unwrap_or(0));
                }
            }
            Phase::End => {
                let Some(selection) = self.selection else {
                    return;
                };
                // A click with no move selects nothing.
                if selection.anchor == selection.pointer {
                    self.selection = None;
                    return;
                }
                let rows = self.selection_rows(select);
                let (start, end) = order(selection.anchor, selection.pointer);
                let (text, lines) = selected_text(&rows, start, end);
                if lines > 0 {
                    let label = if lines == 1 {
                        "Copied 1 line".to_owned()
                    } else {
                        format!("Copied {lines} lines")
                    };
                    self.pending_copy = Some(CopyRequest { text, label });
                }
            }
        }
    }

    /// The rows that the view of `select` shows.
    fn selection_rows(&self, select: Select) -> Vec<TranscriptRow> {
        match select.view {
            SelectView::Transcript => {
                self.transcript_frame_at(select.width, select.height, self.clock())
                    .rows
            }
            SelectView::Viewer => self
                .viewer_frame(select.width, select.height)
                .map(|frame| frame.rows.into_iter().map(|row| row.row).collect())
                .unwrap_or_default(),
        }
    }

    /// The cells that the user selected with the mouse.
    pub fn selection(&self) -> Option<SelectedCells> {
        let selection = self.selection?;
        let (start, end) = order(selection.anchor, selection.pointer);
        Some(SelectedCells {
            view: selection.view,
            start,
            end,
        })
    }
}

/// `a` and `b` as `(column, row)`, the first cell first.
fn order(a: (u16, u16), b: (u16, u16)) -> ((u16, u16), (u16, u16)) {
    if (a.1, a.0) <= (b.1, b.0) {
        (a, b)
    } else {
        (b, a)
    }
}

/// The content of the cells from `start` to `end`: no chrome, one line for a
/// wrapped line, and no space at the end of a line. The count is the number
/// of lines.
pub(crate) fn selected_text(
    rows: &[TranscriptRow],
    start: (u16, u16),
    end: (u16, u16),
) -> (String, usize) {
    let mut lines: Vec<String> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let Ok(y) = u16::try_from(index) else {
            break;
        };
        if y < start.1 || y > end.1 {
            continue;
        }
        let from = if y == start.1 {
            usize::from(start.0)
        } else {
            0
        };
        let to = if y == end.1 {
            usize::from(end.0) + 1
        } else {
            usize::MAX
        };
        let text = row_content(row, from, to);
        match lines.last_mut() {
            Some(last) if row.wrapped => {
                if !last.is_empty() && !text.is_empty() {
                    last.push_str(&" ".repeat(row.wrapped_spaces));
                }
                last.push_str(&text);
            }
            _ => lines.push(text),
        }
    }
    let lines: Vec<String> = lines
        .into_iter()
        .map(|line| line.trim_end().to_owned())
        .collect();
    let count = lines.len();
    (lines.join("\n"), count)
}

/// The content of the cells `from..to` of `row`.
fn row_content(row: &TranscriptRow, from: usize, to: usize) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    let mut text = String::new();
    // The text starts after the gutter.
    let mut column = usize::from(crate::transcript::TEXT_COLUMN);
    for span in &row.spans {
        for grapheme in span.text.graphemes(true) {
            let width = crate::safety::grapheme_display_width(grapheme);
            let selected = column + width > from && column < to;
            if selected && !span.style.chrome && !span.style.spinner {
                text.push_str(grapheme);
            }
            column += width;
        }
    }
    text
}
