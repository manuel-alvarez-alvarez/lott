//! The draft, editing actions, wrapping, paste cleaning and placeholder of the
//! composer.
//!
//! The `composer` capability owns these rules. Later tasks extend [`Draft`]
//! with history, stash, undo, paste chips and vim mode.

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use crate::agent::{Connection, FailureKind};
use crate::safety::grapheme_display_width;

/// The display width of one tab character in the composer.
pub const TAB_WIDTH: usize = 4;

/// The draft and editing state of the composer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    text: String,
    /// Byte offset of the caret in `text`. Always on a grapheme boundary.
    cursor: usize,
    /// Preferred visual column during a run of `edit.up` and `edit.down`.
    desired_col: Option<usize>,
    /// Index of the first visible visual row when the draft scrolls.
    scroll_top: usize,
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

    /// The text to draw for `row`, with each tab shown as 4 spaces.
    pub fn display_row(&self, text: &str, row: usize) -> String {
        let Some(visual) = self.rows.get(row) else {
            return String::new();
        };
        let slice = &text[visual.start..visual.end];
        if !slice.contains('\t') {
            return slice.to_owned();
        }
        let mut out = String::with_capacity(slice.len() + TAB_WIDTH);
        for c in slice.chars() {
            if c == '\t' {
                out.push_str("    ");
            } else {
                out.push(c);
            }
        }
        out
    }
}

impl Draft {
    /// The plain text of the draft.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The byte offset of the cursor in [`Draft::text`].
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether the draft has no text.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The first visual row shown when the draft scrolls.
    pub fn scroll_top(&self) -> usize {
        self.scroll_top
    }

    /// Remove all text and reset the cursor and scroll position.
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.desired_col = None;
        self.scroll_top = 0;
    }

    /// Give the full draft text and clear the draft.
    pub fn take(&mut self) -> String {
        let text = std::mem::take(&mut self.text);
        self.cursor = 0;
        self.desired_col = None;
        self.scroll_top = 0;
        text
    }

    /// Wrap the draft for `text_width` terminal columns and locate the cursor.
    pub fn layout(&self, text_width: usize) -> DraftLayout {
        let width = text_width.max(1);
        let mut rows = Vec::new();
        let mut offset = 0;
        for line in self.text.split('\n') {
            wrap_logical_line(line, offset, width, &mut rows);
            offset += line.len() + 1;
        }
        let (cursor_row, cursor_col) = locate_cursor(&self.text, self.cursor, &rows);
        DraftLayout {
            rows,
            cursor_row,
            cursor_col,
        }
    }

    /// Update the stored scroll offset so the cursor stays in view.
    pub(crate) fn keep_cursor_in_view(&mut self, text_width: usize, visible_rows: usize) {
        let layout = self.layout(text_width);
        self.scroll_top = layout.scroll_top(self.scroll_top, visible_rows);
    }

    /// Insert one typed character at the cursor.
    pub(crate) fn insert_char(&mut self, c: char) {
        self.desired_col = None;
        self.text.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    /// Insert a line break at the cursor.
    pub(crate) fn insert_newline(&mut self) {
        self.insert_char('\n');
    }

    /// When the character directly before the cursor is `\`, replace it with a
    /// line break and return `true`.
    pub(crate) fn continue_backslash(&mut self) -> bool {
        if self.text[..self.cursor].ends_with('\\') {
            self.desired_col = None;
            let start = self.cursor - 1;
            self.text.replace_range(start..self.cursor, "\n");
            true
        } else {
            false
        }
    }

    /// Clean `text` as a bracketed paste and insert it at the cursor.
    pub(crate) fn paste(&mut self, text: &str) {
        let cleaned = clean_paste(text);
        if cleaned.is_empty() {
            return;
        }
        self.desired_col = None;
        self.text.insert_str(self.cursor, &cleaned);
        self.cursor += cleaned.len();
    }

    pub(crate) fn char_left(&mut self) {
        self.desired_col = None;
        self.cursor = prev_grapheme(&self.text, self.cursor);
    }

    pub(crate) fn char_right(&mut self) {
        self.desired_col = None;
        self.cursor = next_grapheme(&self.text, self.cursor);
    }

    pub(crate) fn word_left(&mut self) {
        self.desired_col = None;
        self.cursor = word_left_pos(&self.text, self.cursor);
    }

    pub(crate) fn word_right(&mut self) {
        self.desired_col = None;
        self.cursor = word_right_pos(&self.text, self.cursor);
    }

    pub(crate) fn line_start(&mut self) {
        self.desired_col = None;
        self.cursor = line_start_pos(&self.text, self.cursor);
    }

    pub(crate) fn line_end(&mut self) {
        self.desired_col = None;
        self.cursor = line_end_pos(&self.text, self.cursor);
    }

    pub(crate) fn move_up(&mut self, text_width: usize) {
        let layout = self.layout(text_width);
        if layout.cursor_row == 0 {
            return;
        }
        let col = self.desired_col.unwrap_or(layout.cursor_col);
        self.desired_col = Some(col);
        self.cursor = offset_for_col(&self.text, &layout.rows[layout.cursor_row - 1], col);
    }

    pub(crate) fn move_down(&mut self, text_width: usize) {
        let layout = self.layout(text_width);
        if layout.cursor_row + 1 >= layout.rows.len() {
            return;
        }
        let col = self.desired_col.unwrap_or(layout.cursor_col);
        self.desired_col = Some(col);
        self.cursor = offset_for_col(&self.text, &layout.rows[layout.cursor_row + 1], col);
    }

    pub(crate) fn delete_back(&mut self) {
        self.desired_col = None;
        if self.cursor == 0 {
            return;
        }
        let start = prev_grapheme(&self.text, self.cursor);
        self.text.drain(start..self.cursor);
        self.cursor = start;
    }

    pub(crate) fn delete_forward(&mut self) {
        self.desired_col = None;
        if self.cursor >= self.text.len() {
            return;
        }
        let end = next_grapheme(&self.text, self.cursor);
        self.text.drain(self.cursor..end);
    }

    pub(crate) fn delete_word_back(&mut self) {
        self.desired_col = None;
        let start = word_left_pos(&self.text, self.cursor);
        if start < self.cursor {
            self.text.drain(start..self.cursor);
            self.cursor = start;
        }
    }

    pub(crate) fn delete_word_forward(&mut self) {
        self.desired_col = None;
        let end = word_right_pos(&self.text, self.cursor);
        if end > self.cursor {
            self.text.drain(self.cursor..end);
        }
    }

    pub(crate) fn kill_line_end(&mut self) {
        self.desired_col = None;
        let end = line_end_pos(&self.text, self.cursor);
        if end > self.cursor {
            self.text.drain(self.cursor..end);
        } else if self.text.as_bytes().get(self.cursor) == Some(&b'\n') {
            self.text.drain(self.cursor..self.cursor + 1);
        }
    }

    pub(crate) fn kill_line_start(&mut self) {
        self.desired_col = None;
        let start = line_start_pos(&self.text, self.cursor);
        if start < self.cursor {
            self.text.drain(start..self.cursor);
            self.cursor = start;
        }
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
            '\u{0000}'..='\u{001F}' | '\u{007F}'..='\u{009F}' => {}
            other => out.push(other),
        }
    }
    out
}

/// The placeholder text of an empty composer for `connection`.
pub fn placeholder(connection: &Connection) -> String {
    match connection {
        Connection::Connecting => "Connecting".to_owned(),
        Connection::Connected { name } => format!("Ask {name}"),
        Connection::Failed(failure) => match failure.kind {
            FailureKind::Exit(_) => "The agent exited · /restart".to_owned(),
            FailureKind::Start { .. } | FailureKind::Handshake { .. } => {
                "The agent did not start · /restart".to_owned()
            }
        },
    }
}

fn grapheme_width(grapheme: &str) -> usize {
    if grapheme == "\t" {
        TAB_WIDTH
    } else {
        grapheme_display_width(grapheme)
    }
}

fn is_word_grapheme(grapheme: &str) -> bool {
    grapheme
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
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

fn wrap_logical_line(line: &str, base: usize, max_width: usize, out: &mut Vec<VisualRow>) {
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
            let width = grapheme_width(grapheme);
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

fn locate_cursor(text: &str, cursor: usize, rows: &[VisualRow]) -> (usize, usize) {
    for (index, row) in rows.iter().enumerate() {
        let in_row =
            (cursor >= row.start && cursor < row.end) || (row.is_logical_end && cursor == row.end);
        if in_row {
            let col = text[row.start..cursor]
                .graphemes(true)
                .map(grapheme_width)
                .sum();
            return (index, col);
        }
    }
    (rows.len().saturating_sub(1), 0)
}

fn offset_for_col(text: &str, row: &VisualRow, target_col: usize) -> usize {
    let mut col = 0;
    let mut last_start = row.start;
    for (rel, grapheme) in text[row.start..row.end].grapheme_indices(true) {
        let abs = row.start + rel;
        let width = grapheme_width(grapheme);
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
