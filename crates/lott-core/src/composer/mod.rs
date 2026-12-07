//! The draft, editing actions, wrapping, paste cleaning, chips, undo, history
//! steps, stash and placeholder of the composer.
//!
//! The `composer` capability owns these rules. The `vim-mode` capability
//! owns the modes, motions and operators of [`vim`].

mod chip;
mod history;
mod kill;
mod vim;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use crate::agent::{Connection, FailureKind};
use crate::model::{ConfigValue, Session};
use crate::safety::{
    DisplayOptions, display_width, grapheme_display_width, truncate_to_width_ellipsis,
};

pub use chip::{Chip, ChipKind, count_lines, is_chip_char};
pub use history::{History, HistoryEntry, KIND_PROMPT, KIND_SHELL, rfc3339_utc};
pub use kill::{Fragment, KILL_RING_SIZE, KillRing};
pub(crate) use vim::VimReply;
pub use vim::{CursorShape, VimMode};

/// The display width of one tab character in the composer.
pub const TAB_WIDTH: usize = 4;

/// The number of edit groups that a draft keeps for `edit.undo`.
pub const UNDO_DEPTH: usize = 100;

/// The pause that ends a run of typed characters or deletes.
pub const GROUP_PAUSE: Duration = Duration::from_secs(1);

/// The state of a draft at one time, for undo, redo and the stash.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Snapshot {
    text: String,
    cursor: usize,
    chips: Vec<Arc<Chip>>,
    /// Whether the draft was in shell mode. Only the stash restores it.
    shell: bool,
}

/// The kind of a run of changes that make one edit group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunKind {
    Typing,
    Delete(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    kind: RunKind,
    at: Instant,
}

/// The place in the history after a step with `edit.up`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Nav {
    /// The distance from the newest prompt entry.
    index: usize,
    /// The draft from before the first step.
    saved: Snapshot,
}

/// What `prompt.stash` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StashOutcome {
    Stashed,
    Restored,
    Nothing,
    Full,
}

/// A part of the draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment<'a> {
    Text(&'a str),
    Chip(&'a Chip),
}

/// The draft and editing state of the composer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    /// The text. A chip is one character of [`is_chip_char`].
    text: String,
    /// Byte offset of the caret in `text`. Always on a grapheme boundary.
    cursor: usize,
    /// Preferred visual column during a run of `edit.up` and `edit.down`.
    desired_col: Option<usize>,
    /// Index of the first visible visual row when the draft scrolls.
    scroll_top: usize,
    /// The user scrolled the view with the wheel, so the caret can be out of view
    /// until the next edit or move.
    scroll_free: bool,
    /// The chips. The chip character `n` stands for the chip at index `n`.
    chips: Vec<Arc<Chip>>,
    /// The state before each edit group, the newest last.
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    run: Option<Run>,
    /// The time of the event that the state applies.
    now: Option<Instant>,
    nav: Option<Nav>,
    stash: Option<Box<Snapshot>>,
    /// An open edit group of the vim mode: `Some(true)` after its first
    /// change. While it is open, each change joins it.
    hold: Option<bool>,
    /// The mode and the pending keys of the vim mode.
    vim: vim::Vim,
    /// Whether the draft is a shell command (the `shell-commands` capability).
    shell: bool,
}

/// One visual row produced by wrapping a logical line of a [`Draft`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualRow {
    /// Start byte offset in [`Draft::text`].
    pub start: usize,
    /// End byte offset in [`Draft::text`].
    pub end: usize,
    /// Whether this row is the last visual row of its logical line.
    pub is_logical_end: bool,
}

/// The wrapped visual rows and cursor coordinates of a [`Draft`] at one text
/// width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftLayout {
    pub rows: Vec<VisualRow>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    width: usize,
}

impl DraftLayout {
    /// Clamp `current` scroll offset so `cursor_row` is in view and no blank
    /// tail appears when the draft shrinks.
    pub fn scroll_top(&self, current: usize, visible_rows: usize) -> usize {
        let max_top = self.rows.len().saturating_sub(visible_rows);
        let mut top = current.min(max_top);
        if self.cursor_row < top {
            top = self.cursor_row;
        } else if visible_rows > 0 && self.cursor_row >= top + visible_rows {
            top = self.cursor_row + 1 - visible_rows;
        }
        top.min(max_top)
    }

    /// The text to draw for `row` of `draft`, with each tab shown as 4 spaces
    /// and each chip shown as its label. A label wider than the text width
    /// ends with `…`, or with `...` in ASCII mode.
    pub fn display_row(&self, draft: &Draft, row: usize, options: DisplayOptions) -> String {
        let Some(visual) = self.rows.get(row) else {
            return String::new();
        };
        self.display_slice(draft, visual.start, visual.end, options)
    }

    /// The text to draw for the bytes `start..end` of `draft`, as
    /// [`DraftLayout::display_row`] tells.
    pub fn display_slice(
        &self,
        draft: &Draft,
        start: usize,
        end: usize,
        options: DisplayOptions,
    ) -> String {
        let slice = draft.text.get(start..end).unwrap_or_default();
        let mut out = String::with_capacity(slice.len() + TAB_WIDTH);
        for c in slice.chars() {
            if c == '\t' {
                out.push_str("    ");
            } else if is_chip_char(c) {
                match draft.chip(c) {
                    Some(chip) => {
                        out.push_str(&truncate_to_width_ellipsis(
                            &chip.label,
                            self.width,
                            options,
                        ));
                    }
                    None => out.push('?'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}

/// The widths of the graphemes of a draft at one text width.
struct Metrics<'a> {
    chips: &'a [Arc<Chip>],
    max: usize,
}

impl Metrics<'_> {
    fn width(&self, grapheme: &str) -> usize {
        if grapheme == "\t" {
            return TAB_WIDTH;
        }
        match grapheme.chars().next() {
            Some(c) if is_chip_char(c) => self
                .chips
                .get(chip_index(c))
                .map_or(1, |chip| display_width(&chip.label).min(self.max)),
            _ => grapheme_display_width(grapheme),
        }
    }
}

fn chip_index(c: char) -> usize {
    (c as usize).wrapping_sub(chip::CHIP_BASE as usize)
}

impl Draft {
    /// The text of the draft. Each chip is one private-use character. Use
    /// [`Draft::entry_text`] for the text that a prompt holds.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text that a prompt or a history entry holds: each paste chip is
    /// its text, and each other chip is its label.
    pub fn entry_text(&self) -> String {
        self.expand(|chip| chip.entry_text())
    }

    /// The text that the composer shows, with each chip as its label.
    pub fn display_text(&self) -> String {
        self.expand(|chip| chip.label.as_str())
    }

    fn expand<'a>(&'a self, replace: impl Fn(&'a Chip) -> &'a str) -> String {
        let mut out = String::with_capacity(self.text.len());
        for c in self.text.chars() {
            match self.chip(c) {
                Some(chip) if is_chip_char(c) => out.push_str(replace(chip)),
                _ => out.push(c),
            }
        }
        out
    }

    /// The chip that the character `c` stands for.
    pub fn chip(&self, c: char) -> Option<&Chip> {
        if !is_chip_char(c) {
            return None;
        }
        self.chips.get(chip_index(c)).map(Arc::as_ref)
    }

    /// The text and the chips of the draft, in order.
    pub fn segments(&self) -> Vec<Segment<'_>> {
        let mut out = Vec::new();
        let mut start = 0;
        for (index, c) in self.text.char_indices() {
            if let Some(chip) = self.chip(c) {
                if start < index {
                    out.push(Segment::Text(&self.text[start..index]));
                }
                out.push(Segment::Chip(chip));
                start = index + c.len_utf8();
            }
        }
        if start < self.text.len() {
            out.push(Segment::Text(&self.text[start..]));
        }
        out
    }

    /// The chips of the draft, in order.
    pub fn chips(&self) -> Vec<&Chip> {
        self.text.chars().filter_map(|c| self.chip(c)).collect()
    }

    /// The byte offset of the cursor in [`Draft::text`].
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether the draft has no text and no chip.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Whether the draft is a shell command.
    pub fn shell_mode(&self) -> bool {
        self.shell
    }

    pub(crate) fn set_shell_mode(&mut self, shell: bool) {
        self.shell = shell;
    }

    /// Whether the stash slot holds a draft.
    pub fn has_stash(&self) -> bool {
        self.stash.is_some()
    }

    /// The text of the stash slot, with each chip as its label.
    pub fn stash_text(&self) -> Option<String> {
        let stash = self.stash.as_ref()?;
        let probe = Draft {
            text: stash.text.clone(),
            chips: stash.chips.clone(),
            ..Draft::default()
        };
        Some(probe.display_text())
    }

    /// The first visual row shown when the draft scrolls.
    pub fn scroll_top(&self) -> usize {
        self.scroll_top
    }

    /// Remove all text and chips and reset the cursor, the scroll position
    /// and the undo and redo lists. The stash stays.
    pub fn clear(&mut self) {
        self.shell = false;
        self.text.clear();
        self.chips.clear();
        self.cursor = 0;
        self.reset_edits();
        self.scroll_top = 0;
        self.scroll_free = false;
    }

    /// Give the full draft text, as [`Draft::entry_text`] tells, and clear the
    /// draft.
    pub fn take(&mut self) -> String {
        let text = self.entry_text();
        self.clear();
        text
    }

    /// Take the text and chips of the draft (keeping the stash) and clear the
    /// draft.
    pub fn take_draft(&mut self) -> Draft {
        self.shell = false;
        let taken = Draft {
            text: std::mem::take(&mut self.text),
            chips: std::mem::take(&mut self.chips),
            ..Draft::default()
        };
        self.cursor = 0;
        self.reset_edits();
        self.scroll_top = 0;
        self.scroll_free = false;
        taken
    }

    /// Replace the text and chips with those of `saved`, placing the cursor at
    /// the end. The stash stays.
    pub(crate) fn load_draft(&mut self, saved: Draft) {
        self.text = saved.text;
        self.cursor = self.text.len();
        self.chips = saved.chips;
        self.reset_edits();
        self.scroll_top = 0;
        self.scroll_free = false;
    }
    fn reset_edits(&mut self) {
        self.desired_col = None;
        self.undo.clear();
        self.redo.clear();
        self.run = None;
        self.nav = None;
        self.hold = None;
    }

    /// Set the time of the event that the state applies.
    pub(crate) fn set_time(&mut self, now: Instant) {
        self.now = Some(now);
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
            chips: self.chips.clone(),
            shell: self.shell,
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.text = snapshot.text;
        self.cursor = snapshot.cursor;
        self.chips = snapshot.chips;
        self.desired_col = None;
    }

    /// Start an edit group before a change, unless the change continues the
    /// run of `kind`. A change empties the redo list.
    fn begin_edit(&mut self, kind: Option<RunKind>) {
        let now = self.now.unwrap_or_else(Instant::now);
        let continues = match (self.hold, self.run, kind) {
            (Some(_), _, _) => self.hold == Some(true),
            (None, Some(run), Some(kind)) => {
                run.kind == kind && now.saturating_duration_since(run.at) <= GROUP_PAUSE
            }
            _ => false,
        };
        if self.hold.is_some() {
            self.hold = Some(true);
        }
        if !continues {
            let before = self.snapshot();
            self.push_undo(before);
        }
        self.redo.clear();
        self.run = kind.map(|kind| Run { kind, at: now });
        self.desired_col = None;
        // Each change makes the shown history entry the draft.
        self.nav = None;
    }

    fn push_undo(&mut self, snapshot: Snapshot) {
        self.undo.push_back(snapshot);
        if self.undo.len() > UNDO_DEPTH {
            self.undo.pop_front();
        }
    }

    /// A no-op action ends the run of an edit group.
    pub(crate) fn break_run(&mut self) {
        self.run = None;
    }

    /// Revert the newest edit group.
    pub(crate) fn undo(&mut self) {
        self.run = None;
        self.reopen_hold();
        if let Some(before) = self.undo.pop_back() {
            self.redo.push(self.snapshot());
            self.restore(before);
        }
    }

    /// Apply again the group that the last undo reverted.
    pub(crate) fn redo(&mut self) {
        self.run = None;
        self.reopen_hold();
        if let Some(after) = self.redo.pop() {
            let current = self.snapshot();
            self.push_undo(current);
            self.restore(after);
        }
    }

    /// After an undo or a redo, the next change of an open group starts a new
    /// edit group.
    fn reopen_hold(&mut self) {
        if self.hold.is_some() {
            self.hold = Some(false);
        }
    }

    /// Wrap the draft for `text_width` terminal columns and locate the cursor.
    pub fn layout(&self, text_width: usize) -> DraftLayout {
        let width = text_width.max(1);
        let metrics = Metrics {
            chips: &self.chips,
            max: width,
        };
        let mut rows = Vec::new();
        let mut offset = 0;
        for line in self.text.split('\n') {
            wrap_logical_line(line, offset, width, &metrics, &mut rows);
            offset += line.len() + 1;
        }
        let (cursor_row, cursor_col) = locate_cursor(&self.text, self.cursor, &rows, &metrics);
        DraftLayout {
            rows,
            cursor_row,
            cursor_col,
            width,
        }
    }

    /// Move the caret to the cell at `column` of the visible row `row`, or to
    /// the end of its line when the cell is past the text. `row` counts from
    /// the first visible row.
    pub(crate) fn click_cell(
        &mut self,
        text_width: usize,
        visible_rows: usize,
        row: usize,
        column: usize,
    ) {
        let layout = self.layout(text_width);
        let top = self.view_top(&layout, visible_rows);
        let Some(visual) = layout.rows.get(top + row) else {
            return;
        };
        let metrics = Metrics {
            chips: &self.chips,
            max: layout.width,
        };
        self.cursor = offset_for_col(&self.text, visual, column, &metrics);
        self.desired_col = None;
    }

    /// The first visible row of the draft in `layout`. After a scroll with the
    /// wheel, the caret can be out of view.
    pub fn view_top(&self, layout: &DraftLayout, visible_rows: usize) -> usize {
        if self.scroll_free {
            self.scroll_top
                .min(layout.rows.len().saturating_sub(visible_rows))
        } else {
            layout.scroll_top(self.scroll_top, visible_rows)
        }
    }

    /// Scroll the view by `by` rows (negative: up). The caret stays where it is.
    pub(crate) fn scroll_view(&mut self, text_width: usize, visible_rows: usize, by: isize) {
        let layout = self.layout(text_width);
        let max_top = layout.rows.len().saturating_sub(visible_rows);
        let top = self.view_top(&layout, visible_rows);
        self.scroll_top = top.saturating_add_signed(by).min(max_top);
        self.scroll_free = true;
    }

    /// Update the stored scroll offset so the cursor stays in view.
    pub(crate) fn keep_cursor_in_view(&mut self, text_width: usize, visible_rows: usize) {
        let layout = self.layout(text_width);
        self.scroll_free = false;
        self.scroll_top = layout.scroll_top(self.scroll_top, visible_rows);
    }

    /// Insert one typed character at the cursor.
    pub(crate) fn insert_char(&mut self, c: char) {
        if is_chip_char(c) {
            return;
        }
        self.begin_edit(Some(RunKind::Typing));
        self.text.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    /// Insert a line break at the cursor.
    pub(crate) fn insert_newline(&mut self) {
        self.begin_edit(None);
        self.text.insert(self.cursor, '\n');
        self.cursor += 1;
    }

    /// When the character directly before the cursor is `\`, replace it with a
    /// line break and return `true`.
    pub(crate) fn continue_backslash(&mut self) -> bool {
        if self.text[..self.cursor].ends_with('\\') {
            self.begin_edit(None);
            let start = self.cursor - 1;
            self.text.replace_range(start..self.cursor, "\n");
            true
        } else {
            false
        }
    }

    /// Clean `text` as a bracketed paste and insert it at the cursor. A paste
    /// of more than `max_lines` lines or more than `max_chars` characters
    /// becomes one chip.
    pub(crate) fn paste(&mut self, text: &str, max_lines: u32, max_chars: u32) {
        let cleaned = clean_paste(text);
        if cleaned.is_empty() {
            return;
        }
        self.begin_edit(None);
        let lines = count_lines(&cleaned);
        let chars = cleaned.chars().count();
        let large = lines > usize::try_from(max_lines).unwrap_or(usize::MAX)
            || chars > usize::try_from(max_chars).unwrap_or(usize::MAX);
        let inserted = if large {
            let number = self.next_paste_number();
            self.alloc_chip(Chip::paste(number, &cleaned))
                .map_or(cleaned, String::from)
        } else {
            cleaned
        };
        self.text.insert_str(self.cursor, &inserted);
        self.cursor += inserted.len();
    }

    /// Insert `chip` at the cursor as one edit group.
    pub fn insert_chip(&mut self, chip: Chip) {
        self.begin_edit(None);
        let inserted = self
            .alloc_chip(chip.clone())
            .map_or_else(|| chip.label.clone(), String::from);
        self.text.insert_str(self.cursor, &inserted);
        self.cursor += inserted.len();
    }

    /// Replace bytes `start..end` with `chip` followed by one space, as one
    /// edit group, placing the cursor directly after the space.
    pub(crate) fn replace_range_with_chip_and_space(
        &mut self,
        start: usize,
        end: usize,
        chip: Chip,
    ) {
        let end = end.min(self.text.len());
        let start = start.min(end);
        self.begin_edit(None);
        let mut inserted = self
            .alloc_chip(chip.clone())
            .map_or_else(|| chip.label.clone(), String::from);
        inserted.push(' ');
        self.text.replace_range(start..end, &inserted);
        self.cursor = start + inserted.len();
    }

    /// Replace bytes `start..end` with plain `replacement`, as one edit group,
    /// placing the cursor at the end of `replacement`.
    pub(crate) fn replace_range_with_text(&mut self, start: usize, end: usize, replacement: &str) {
        let end = end.min(self.text.len());
        let start = start.min(end);
        self.begin_edit(None);
        self.text.replace_range(start..end, replacement);
        self.cursor = start + replacement.len();
    }

    /// The number of the next image chip: 1 plus the largest image chip number
    /// in the draft.
    pub fn next_image_number(&self) -> u32 {
        let largest = self
            .text
            .chars()
            .filter_map(|c| match self.chip(c).map(|chip| &chip.kind) {
                Some(ChipKind::Image { number, .. }) => Some(*number),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        largest + 1
    }

    /// The number of the next paste chip: 1 plus the largest number in the draft.
    fn next_paste_number(&self) -> u32 {
        let largest = self
            .text
            .chars()
            .filter_map(|c| match self.chip(c).map(|chip| &chip.kind) {
                Some(ChipKind::Paste { number, .. }) => Some(*number),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        largest + 1
    }

    fn alloc_chip(&mut self, chip: Chip) -> Option<char> {
        let c = u32::try_from(self.chips.len())
            .ok()
            .and_then(|index| char::from_u32(chip::CHIP_BASE.checked_add(index)?))
            .filter(|c| is_chip_char(*c))?;
        self.chips.push(Arc::new(chip));
        Some(c)
    }

    /// The piece of the draft from `start` to `end`.
    fn fragment(&self, start: usize, end: usize) -> Fragment {
        let text = self.text[start..end].to_owned();
        let chips = text
            .chars()
            .filter_map(|c| Some((c, Arc::clone(self.chips.get(chip_index(c))?))))
            .filter(|(c, _)| is_chip_char(*c))
            .collect();
        Fragment {
            text,
            chips,
            linewise: false,
        }
    }

    /// The text of `fragment` for this draft: each chip is a new chip here.
    fn adopt(&mut self, fragment: &Fragment) -> String {
        let mut out = String::with_capacity(fragment.text.len());
        for c in fragment.text.chars() {
            if !is_chip_char(c) {
                out.push(c);
                continue;
            }
            let chip = fragment.chips.iter().find(|(old, _)| *old == c);
            if let Some((_, chip)) = chip {
                match self.alloc_chip(Chip::clone(chip)) {
                    Some(new) => out.push(new),
                    None => out.push_str(&chip.label),
                }
            }
        }
        out
    }

    /// Insert `fragment` at the cursor as one edit group. Return the byte
    /// range of the inserted text.
    pub(crate) fn insert_fragment(&mut self, fragment: &Fragment) -> (usize, usize) {
        self.begin_edit(None);
        let start = self.cursor;
        let text = self.adopt(fragment);
        self.text.insert_str(start, &text);
        self.cursor = start + text.len();
        (start, self.cursor)
    }

    /// Replace the bytes `start..end` with `fragment` as one edit group.
    pub(crate) fn replace_with_fragment(
        &mut self,
        start: usize,
        end: usize,
        fragment: &Fragment,
    ) -> (usize, usize) {
        self.begin_edit(None);
        let end = end.min(self.text.len());
        let start = start.min(end);
        let text = self.adopt(fragment);
        self.text.replace_range(start..end, &text);
        self.cursor = start + text.len();
        (start, self.cursor)
    }

    pub(crate) fn char_left(&mut self) {
        self.moved();
        self.cursor = prev_grapheme(&self.text, self.cursor);
    }

    pub(crate) fn char_right(&mut self) {
        self.moved();
        self.cursor = next_grapheme(&self.text, self.cursor);
    }

    pub(crate) fn word_left(&mut self) {
        self.moved();
        self.cursor = word_left_pos(&self.text, self.cursor);
    }

    pub(crate) fn word_right(&mut self) {
        self.moved();
        self.cursor = word_right_pos(&self.text, self.cursor);
    }

    pub(crate) fn line_start(&mut self) {
        self.moved();
        self.cursor = line_start_pos(&self.text, self.cursor);
    }

    pub(crate) fn line_end(&mut self) {
        self.moved();
        self.cursor = line_end_pos(&self.text, self.cursor);
    }

    /// A cursor action ends the run of an edit group.
    fn moved(&mut self) {
        self.desired_col = None;
        self.run = None;
    }

    pub(crate) fn move_up(&mut self, text_width: usize) {
        self.run = None;
        let layout = self.layout(text_width);
        if layout.cursor_row == 0 {
            return;
        }
        let col = self.desired_col.unwrap_or(layout.cursor_col);
        self.desired_col = Some(col);
        let metrics = self.metrics(text_width);
        self.cursor = offset_for_col(
            &self.text,
            &layout.rows[layout.cursor_row - 1],
            col,
            &metrics,
        );
    }

    pub(crate) fn move_down(&mut self, text_width: usize) {
        self.run = None;
        let layout = self.layout(text_width);
        if layout.cursor_row + 1 >= layout.rows.len() {
            return;
        }
        let col = self.desired_col.unwrap_or(layout.cursor_col);
        self.desired_col = Some(col);
        let metrics = self.metrics(text_width);
        self.cursor = offset_for_col(
            &self.text,
            &layout.rows[layout.cursor_row + 1],
            col,
            &metrics,
        );
    }

    fn metrics(&self, text_width: usize) -> Metrics<'_> {
        Metrics {
            chips: &self.chips,
            max: text_width.max(1),
        }
    }

    pub(crate) fn delete_back(&mut self) {
        if self.cursor == 0 {
            self.moved();
            return;
        }
        self.begin_edit(Some(RunKind::Delete("back")));
        let start = prev_grapheme(&self.text, self.cursor);
        self.text.drain(start..self.cursor);
        self.cursor = start;
    }

    pub(crate) fn delete_forward(&mut self) {
        if self.cursor >= self.text.len() {
            self.moved();
            return;
        }
        self.begin_edit(Some(RunKind::Delete("forward")));
        let end = next_grapheme(&self.text, self.cursor);
        self.text.drain(self.cursor..end);
    }

    /// Remove the bytes `start..end` as a kill, and give the killed piece.
    fn kill(&mut self, start: usize, end: usize) -> Option<Fragment> {
        if start >= end {
            self.moved();
            return None;
        }
        self.begin_edit(None);
        let killed = self.fragment(start, end);
        self.text.drain(start..end);
        self.cursor = start;
        Some(killed)
    }

    pub(crate) fn delete_word_back(&mut self) -> Option<Fragment> {
        let start = word_left_pos(&self.text, self.cursor);
        self.kill(start, self.cursor)
    }

    pub(crate) fn delete_word_forward(&mut self) -> Option<Fragment> {
        let end = word_right_pos(&self.text, self.cursor);
        self.kill(self.cursor, end)
    }

    pub(crate) fn kill_line_end(&mut self) -> Option<Fragment> {
        let mut end = line_end_pos(&self.text, self.cursor);
        if end == self.cursor && self.text.as_bytes().get(self.cursor) == Some(&b'\n') {
            end += 1;
        }
        self.kill(self.cursor, end)
    }

    pub(crate) fn kill_line_start(&mut self) -> Option<Fragment> {
        let start = line_start_pos(&self.text, self.cursor);
        self.kill(start, self.cursor)
    }

    /// Replace the draft with plain `text`, with the cursor at the end. The
    /// undo and redo lists are empty after it.
    pub(crate) fn set_plain(&mut self, text: &str) {
        self.text = text.to_owned();
        self.chips.clear();
        self.cursor = self.text.len();
        self.reset_edits();
    }

    /// Replace the draft with `text` as one edit group, with the cursor at the end.
    pub(crate) fn replace_text(&mut self, text: &str) {
        self.begin_edit(None);
        self.text = text.to_owned();
        self.chips.clear();
        self.cursor = self.text.len();
    }

    /// The step of `edit.up` on the first visual row. `prompts` are the prompt
    /// entries, the newest first.
    pub(crate) fn history_up(&mut self, prompts: &[&str], width: usize) {
        self.run = None;
        let next = self.nav.as_ref().map_or(0, |nav| nav.index + 1);
        let Some(entry) = prompts.get(next) else {
            return;
        };
        let saved = match self.nav.take() {
            Some(nav) => nav.saved,
            None => self.snapshot(),
        };
        self.show_entry(entry, next, saved);
        let layout = self.layout(width);
        let metrics = self.metrics(width);
        if let Some(first) = layout.rows.first() {
            self.cursor = offset_for_col(&self.text, first, usize::MAX, &metrics);
        }
    }

    /// The step of `edit.down` on the last visual row.
    pub(crate) fn history_down(&mut self, prompts: &[&str]) {
        self.run = None;
        let Some(nav) = self.nav.take() else {
            return;
        };
        if nav.index == 0 {
            self.restore(nav.saved);
            self.reset_edits();
        } else if let Some(entry) = prompts.get(nav.index - 1) {
            self.show_entry(entry, nav.index - 1, nav.saved);
        }
    }

    fn show_entry(&mut self, entry: &str, index: usize, saved: Snapshot) {
        self.set_plain(entry);
        self.nav = Some(Nav { index, saved });
    }

    /// The action `prompt.stash`.
    pub(crate) fn stash(&mut self) -> StashOutcome {
        self.run = None;
        match (self.text.is_empty(), self.stash.is_some()) {
            (true, false) => StashOutcome::Nothing,
            (true, true) => {
                if let Some(stashed) = self.stash.take() {
                    let shell = stashed.shell;
                    self.restore(*stashed);
                    self.shell = shell;
                    self.reset_edits();
                }
                StashOutcome::Restored
            }
            (false, true) => StashOutcome::Full,
            (false, false) => {
                self.stash = Some(Box::new(self.snapshot()));
                self.clear();
                StashOutcome::Stashed
            }
        }
    }

    /// Replace the draft with the found history entry `text`. Move a draft
    /// that is not empty to the stash first. Return `false`, with no change,
    /// when the stash is full.
    pub(crate) fn use_history_entry(&mut self, text: &str) -> bool {
        if !self.text.is_empty() {
            if self.stash.is_some() {
                return false;
            }
            self.stash = Some(Box::new(self.snapshot()));
        }
        self.set_plain(text);
        true
    }

    /// The action `prompt.expand_paste`. Return `false` when no paste chip is
    /// next to the cursor.
    pub(crate) fn expand_paste(&mut self) -> bool {
        let paste = |draft: &Draft, start: usize, end: usize| {
            let c = draft.text[start..end].chars().next()?;
            match &draft.chip(c)?.kind {
                ChipKind::Paste { text, .. } => Some(text.clone()),
                _ => None,
            }
        };
        let before = prev_grapheme(&self.text, self.cursor);
        let after = next_grapheme(&self.text, self.cursor);
        let (start, end, text, cursor_after) = if self.cursor > 0
            && let Some(text) = paste(self, before, self.cursor)
        {
            (before, self.cursor, text, true)
        } else if self.cursor < self.text.len()
            && let Some(text) = paste(self, self.cursor, after)
        {
            (self.cursor, after, text, false)
        } else {
            self.run = None;
            return false;
        };
        self.begin_edit(None);
        self.text.replace_range(start..end, &text);
        self.cursor = if cursor_after {
            start + text.len()
        } else {
            start
        };
        true
    }

    /// Replace the text of the draft with the content of the external editor
    /// file, as one edit group, with the cursor at the end. Each mention chip
    /// and image chip stays when its label is in the new text.
    pub(crate) fn apply_editor_text(&mut self, content: &str) {
        let mut cleaned = clean_paste(content);
        if cleaned.ends_with('\n') {
            cleaned.pop();
        }
        let old: Vec<Arc<Chip>> = self
            .text
            .chars()
            .filter_map(|c| self.chips.get(chip_index(c)).filter(|_| is_chip_char(c)))
            .filter(|chip| !matches!(chip.kind, ChipKind::Paste { .. }))
            .cloned()
            .collect();
        let mut taken: Vec<(usize, usize, Arc<Chip>)> = Vec::new();
        for chip in old {
            let found = cleaned
                .match_indices(chip.label.as_str())
                .find(|(start, label)| {
                    let end = start + label.len();
                    taken.iter().all(|(s, e, _)| end <= *s || *start >= *e)
                });
            if let Some((start, label)) = found {
                taken.push((start, start + label.len(), chip));
            }
        }
        taken.sort_by_key(|(start, _, _)| *start);
        self.begin_edit(None);
        self.chips.clear();
        let mut text = String::with_capacity(cleaned.len());
        let mut at = 0;
        for (start, end, chip) in taken {
            text.push_str(&cleaned[at..start]);
            match self.alloc_chip(Chip::clone(&chip)) {
                Some(c) => text.push(c),
                None => text.push_str(&cleaned[start..end]),
            }
            at = end;
        }
        text.push_str(&cleaned[at..]);
        self.cursor = text.len();
        self.text = text;
    }
}

/// The maximum number of text rows of the composer on a screen of `screen_rows`
/// rows: the smaller of `max_rows` and one third of the screen rows rounded
/// down (at least 1).
pub fn row_limit(max_rows: u32, screen_rows: u16) -> usize {
    let cap = usize::try_from(max_rows).unwrap_or(usize::MAX);
    let third = usize::from(screen_rows) / 3;
    cap.min(third).max(1)
}

/// Clean pasted text: change `\r\n` and `\r` to `\n`, then remove every control
/// character in U+0000..=U+001F and U+007F..=U+009F other than tab and line
/// feed.
pub fn clean_paste(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\t' | '\n' => out.push(c),
            c if is_chip_char(c) => {}
            '\u{0000}'..='\u{001F}' | '\u{007F}'..='\u{009F}' => {}
            other => out.push(other),
        }
    }
    out
}

/// The longest mode name that the border shows in full.
pub const MODE_LABEL_CHARS: usize = 20;

/// The mode label of `session`: the name of the current value of its `mode`
/// option, when that value is not the first value. A name of more than 20
/// characters shows as its first 19 characters and `…`.
pub fn mode_label(session: &Session) -> Option<String> {
    let option = session
        .config_options
        .iter()
        .find(|option| option.category.as_deref() == Some("mode"))?;
    let ConfigValue::Select { current, values } = &option.value else {
        return None;
    };
    if values.first().is_some_and(|first| &first.id == current) {
        return None;
    }
    let name = values
        .iter()
        .find(|value| &value.id == current)
        .map_or(current.as_str(), |value| value.name.as_str());
    if name.chars().count() > MODE_LABEL_CHARS {
        let mut cut: String = name.chars().take(MODE_LABEL_CHARS - 1).collect();
        cut.push('\u{2026}');
        Some(cut)
    } else {
        Some(name.to_owned())
    }
}

/// `text` without each bidirectional control character and each tag
/// character, and the count of the removed characters.
pub fn remove_invisible(text: &str) -> (String, usize) {
    let hidden = |c: char| {
        matches!(
            c,
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{E0000}'..='\u{E007F}'
        )
    };
    let kept: String = text.chars().filter(|c| !hidden(*c)).collect();
    let removed = text.chars().count() - kept.chars().count();
    (kept, removed)
}

/// The placeholder text of an empty composer for `connection`.
pub fn placeholder(connection: &Connection) -> String {
    match connection {
        Connection::Unselected => String::new(),
        Connection::Connecting => "Connecting".to_owned(),
        Connection::Connected { name } => format!("Message {name}"),
        Connection::Failed(failure) => match failure.kind {
            FailureKind::Exit(_) => "The agent exited · /restart".to_owned(),
            FailureKind::Start { .. }
            | FailureKind::Handshake { .. }
            | FailureKind::NotAvailable { .. } => "The agent did not start · /restart".to_owned(),
        },
    }
}

fn is_word_grapheme(grapheme: &str) -> bool {
    grapheme
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || is_chip_char(c))
}

fn prev_grapheme(text: &str, cursor: usize) -> usize {
    if cursor == 0 {
        return 0;
    }
    GraphemeCursor::new(cursor, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(0)
}

fn next_grapheme(text: &str, cursor: usize) -> usize {
    if cursor >= text.len() {
        return text.len();
    }
    GraphemeCursor::new(cursor, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(text.len())
}

fn word_left_pos(text: &str, mut pos: usize) -> usize {
    while pos > 0 {
        let prev = prev_grapheme(text, pos);
        if is_word_grapheme(&text[prev..pos]) {
            break;
        }
        pos = prev;
    }
    while pos > 0 {
        let prev = prev_grapheme(text, pos);
        if !is_word_grapheme(&text[prev..pos]) {
            break;
        }
        pos = prev;
    }
    pos
}

fn word_right_pos(text: &str, mut pos: usize) -> usize {
    let len = text.len();
    while pos < len {
        let next = next_grapheme(text, pos);
        if is_word_grapheme(&text[pos..next]) {
            break;
        }
        pos = next;
    }
    while pos < len {
        let next = next_grapheme(text, pos);
        if !is_word_grapheme(&text[pos..next]) {
            break;
        }
        pos = next;
    }
    pos
}

fn line_start_pos(text: &str, cursor: usize) -> usize {
    text[..cursor].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end_pos(text: &str, cursor: usize) -> usize {
    text[cursor..].find('\n').map_or(text.len(), |i| cursor + i)
}

fn wrap_logical_line(
    line: &str,
    base: usize,
    max_width: usize,
    metrics: &Metrics,
    out: &mut Vec<VisualRow>,
) {
    if line.is_empty() {
        out.push(VisualRow {
            start: base,
            end: base,
            is_logical_end: true,
        });
        return;
    }
    if line.is_ascii() && !line.contains('\r') {
        wrap_ascii_line(line.as_bytes(), base, max_width, out);
        return;
    }
    let mut row_start = 0;
    while row_start < line.len() {
        let mut row_width = 0;
        let mut last_ws_end: Option<usize> = None;
        let mut split_at: Option<usize> = None;
        for (rel, grapheme) in line[row_start..].grapheme_indices(true) {
            let abs = row_start + rel;
            let end = abs + grapheme.len();
            let width = metrics.width(grapheme);
            if row_width + width > max_width && abs > row_start {
                split_at = Some(last_ws_end.unwrap_or(abs));
                break;
            }
            row_width += width;
            if grapheme.chars().all(char::is_whitespace) {
                last_ws_end = Some(end);
            }
        }
        match split_at {
            Some(end) => {
                out.push(VisualRow {
                    start: base + row_start,
                    end: base + end,
                    is_logical_end: false,
                });
                row_start = end;
            }
            None => {
                out.push(VisualRow {
                    start: base + row_start,
                    end: base + line.len(),
                    is_logical_end: true,
                });
                break;
            }
        }
    }
}

fn wrap_ascii_line(bytes: &[u8], base: usize, max_width: usize, out: &mut Vec<VisualRow>) {
    let mut row_start = 0;
    while row_start < bytes.len() {
        let mut row_width = 0;
        let mut last_ws_end: Option<usize> = None;
        let mut split_at: Option<usize> = None;
        for (offset, &byte) in bytes[row_start..].iter().enumerate() {
            let abs = row_start + offset;
            let width = if byte == b'\t' { TAB_WIDTH } else { 1 };
            if row_width + width > max_width && abs > row_start {
                split_at = Some(last_ws_end.unwrap_or(abs));
                break;
            }
            row_width += width;
            if byte.is_ascii_whitespace() {
                last_ws_end = Some(abs + 1);
            }
        }
        match split_at {
            Some(end) => {
                out.push(VisualRow {
                    start: base + row_start,
                    end: base + end,
                    is_logical_end: false,
                });
                row_start = end;
            }
            None => {
                out.push(VisualRow {
                    start: base + row_start,
                    end: base + bytes.len(),
                    is_logical_end: true,
                });
                break;
            }
        }
    }
}

fn locate_cursor(
    text: &str,
    cursor: usize,
    rows: &[VisualRow],
    metrics: &Metrics,
) -> (usize, usize) {
    for (index, row) in rows.iter().enumerate() {
        let in_row =
            (cursor >= row.start && cursor < row.end) || (row.is_logical_end && cursor == row.end);
        if in_row {
            let col = text[row.start..cursor]
                .graphemes(true)
                .map(|g| metrics.width(g))
                .sum();
            return (index, col);
        }
    }
    (rows.len().saturating_sub(1), 0)
}

fn offset_for_col(text: &str, row: &VisualRow, target_col: usize, metrics: &Metrics) -> usize {
    let mut col = 0;
    let mut last_start = row.start;
    for (rel, grapheme) in text[row.start..row.end].grapheme_indices(true) {
        let abs = row.start + rel;
        let width = metrics.width(grapheme);
        if col >= target_col || col + width > target_col {
            return abs;
        }
        col += width;
        last_start = abs;
    }
    if row.is_logical_end {
        row.end
    } else {
        last_start
    }
}
