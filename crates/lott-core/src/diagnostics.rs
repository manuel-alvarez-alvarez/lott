//! The protocol log model of the `diagnostics` capability.
//!
//! `ProtocolLog` keeps the last 2000 protocol messages (each capped at 16 KiB
//! of kept text) and the last 200 lines of agent standard error (each capped at
//! 10 000 characters). It holds no protocol type and performs no I/O.

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::SessionId;
use crate::safety::{
    DisplayOptions, MAX_DISPLAY_LINE_CHARS, TextPlace, clean_for_copy, clean_multiline_with,
    clean_single_line_with, truncate_to_width,
};

/// Maximum number of protocol log entries kept in memory.
pub const MAX_LOG_ENTRIES: usize = 2_000;

/// Maximum number of bytes of text kept per entry in memory (16 KiB).
pub const MAX_ENTRY_BYTES: usize = 16_384;

/// Maximum number of agent standard error lines kept in memory.
pub const MAX_ERROR_LINES: usize = 200;

/// Maximum number of characters kept per line of agent standard error.
pub const MAX_ERROR_LINE_CHARS: usize = MAX_DISPLAY_LINE_CHARS;

/// Screen width threshold below which log rows omit time and size.
pub const NARROW_SCREEN_COLUMNS: u16 = 80;

/// Maximum characters of an invalid line shown in the summary row.
const INVALID_PREVIEW_CHARS: usize = 60;

/// Direction of a wire message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Send,
    Receive,
}

impl Direction {
    /// Wire direction name for the JSONL log file.
    pub fn wire_name(self) -> &'static str {
        match self {
            Direction::Send => "send",
            Direction::Receive => "recv",
        }
    }

    /// Display mark in a protocol log row.
    pub fn mark(self, ascii: bool) -> &'static str {
        match (self, ascii) {
            (Direction::Send, false) => "→",
            (Direction::Send, true) => ">",
            (Direction::Receive, false) => "←",
            (Direction::Receive, true) => "<",
        }
    }
}

/// Outcome of a JSON-RPC response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseOutcome {
    Ok,
    Error(i64),
}

/// Kind of a protocol log entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Request,
    Response(ResponseOutcome),
    Notification,
    InvalidLine,
}

impl EntryKind {
    /// Display name of the kind in a protocol log row.
    pub fn label(self) -> &'static str {
        match self {
            EntryKind::Request => "request",
            EntryKind::Response(_) => "response",
            EntryKind::Notification => "notification",
            EntryKind::InvalidLine => "invalid line",
        }
    }
}

/// Why `lott` ignored a message in full or in part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgnoreReason {
    /// A line that is not a JSON-RPC 2.0 message.
    InvalidLine,
    /// A notification with a method that `lott` does not know.
    UnknownNotification,
    /// A `session/update` with a `sessionUpdate` value that `lott` does not know.
    UnknownUpdate,
    /// A `session/update` for a session that `lott` does not know.
    UnknownSession,
    /// A message of a known kind with a body that `lott` cannot read.
    Malformed,
    /// A message with a list of which `lott` dropped one or more items.
    ItemDropped,
    /// A response with an ID that is not pending.
    UnknownResponse,
    /// A `$/cancel_request` for a request that is not pending.
    UnknownRequest,
}

impl IgnoreReason {
    /// The exact reason text from the `diagnostics` reason table.
    pub fn as_str(self) -> &'static str {
        match self {
            IgnoreReason::InvalidLine => "invalid line",
            IgnoreReason::UnknownNotification => "unknown notification",
            IgnoreReason::UnknownUpdate => "unknown update",
            IgnoreReason::UnknownSession => "unknown session",
            IgnoreReason::Malformed => "malformed",
            IgnoreReason::ItemDropped => "item dropped",
            IgnoreReason::UnknownResponse => "unknown response",
            IgnoreReason::UnknownRequest => "unknown request",
        }
    }
}

/// Local wall-clock time of day (`HH:MM:SS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl ClockTime {
    pub const fn new(hour: u8, minute: u8, second: u8) -> Self {
        ClockTime {
            hour,
            minute,
            second,
        }
    }

    /// Extract UTC time of day from `time`.
    pub fn from_utc(time: SystemTime) -> Self {
        let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86_400;
        ClockTime {
            hour: (secs / 3600) as u8,
            minute: ((secs % 3600) / 60) as u8,
            second: (secs % 60) as u8,
        }
    }
}

impl fmt::Display for ClockTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

/// Format `time` as RFC 3339 in UTC with milliseconds (e.g. `2026-12-06T12:03:04.123Z`).
pub fn format_rfc3339_utc(time: SystemTime) -> String {
    let (secs, millis) = match time.duration_since(UNIX_EPOCH) {
        Ok(dur) => (dur.as_secs() as i64, dur.subsec_millis()),
        Err(_) => (0, 0),
    };
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Inverse of `days_from_civil`: Gregorian calendar date from days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// A full wire item emitted before in-memory truncation (consumed by the log file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireItem {
    Message {
        time: SystemTime,
        local_time: ClockTime,
        direction: Direction,
        kind: EntryKind,
        method: Option<String>,
        session_update: Option<String>,
        request_id: Option<String>,
        /// Full byte length of the wire line without its line end.
        size: usize,
        /// Full line text (with `initialize` auth method `env` values redacted).
        text: String,
        ignored: Option<IgnoreReason>,
    },
    Stderr {
        time: SystemTime,
        line: String,
    },
}

/// Tap that receives every wire message and error line before truncation.
///
/// Returns `Some(note)` once when a write fault stops the log file.
pub trait WireTap: Send + Sync {
    fn record(&self, item: &WireItem) -> Option<String>;
}

/// One bounded entry stored in the in-memory [`ProtocolLog`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// Monotonic sequence number assigned when inserted into [`ProtocolLog`].
    pub seq: u64,
    pub time: SystemTime,
    pub local_time: ClockTime,
    pub direction: Direction,
    pub kind: EntryKind,
    pub method: Option<String>,
    pub session_update: Option<String>,
    pub request_id: Option<String>,
    /// Full byte length of the original line without its line end.
    pub size: usize,
    /// Kept text (at most [`MAX_ENTRY_BYTES`] bytes).
    pub text: String,
    /// Bytes omitted past the kept prefix (`0` when the entry was not cut).
    pub omitted_bytes: usize,
    pub ignored: Option<IgnoreReason>,
    /// The session that an ignored message names in its `sessionId`.
    pub session: Option<SessionId>,
}

impl LogEntry {
    /// Build a bounded in-memory entry from wire data, keeping at most 16 KiB of text.
    #[allow(clippy::too_many_arguments)]
    pub fn from_wire(
        time: SystemTime,
        local_time: ClockTime,
        direction: Direction,
        kind: EntryKind,
        method: Option<String>,
        session_update: Option<String>,
        request_id: Option<String>,
        size: usize,
        text: String,
        ignored: Option<IgnoreReason>,
    ) -> Self {
        // The session is read before the text is cut.
        let session = ignored
            .and_then(|_| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|message| {
                let id = message.get("params")?.get("sessionId")?.as_str()?;
                Some(SessionId::from(id))
            });
        let (kept, omitted_bytes) = if text.len() > MAX_ENTRY_BYTES {
            let cut = floor_char_boundary(&text, MAX_ENTRY_BYTES);
            let kept = text[..cut].to_owned();
            let omitted = size.saturating_sub(kept.len());
            (kept, omitted)
        } else {
            (text, 0)
        };
        LogEntry {
            seq: 0,
            time,
            local_time,
            direction,
            kind,
            method,
            session_update,
            request_id,
            size,
            text: kept,
            omitted_bytes,
            ignored,
            session,
        }
    }

    /// Build a bounded in-memory entry from a [`WireItem::Message`].
    pub fn from_wire_item(item: &WireItem) -> Option<Self> {
        let WireItem::Message {
            time,
            local_time,
            direction,
            kind,
            method,
            session_update,
            request_id,
            size,
            text,
            ignored,
        } = item
        else {
            return None;
        };
        Some(Self::from_wire(
            *time,
            *local_time,
            *direction,
            *kind,
            method.clone(),
            session_update.clone(),
            request_id.clone(),
            *size,
            text.clone(),
            *ignored,
        ))
    }

    /// Format the summary row for a screen of `columns` width.
    ///
    /// On screens narrower than 80 columns, time and size are omitted.
    /// Rows wider than `columns` are cut at the right edge.
    pub fn format_row(&self, columns: u16, ascii: bool) -> String {
        let narrow = columns < NARROW_SCREEN_COLUMNS;
        let full = self.format_row_untruncated(narrow, ascii);
        truncate_to_width(&full, usize::from(columns))
    }

    /// Format the full summary row without truncating to screen width.
    fn format_row_untruncated(&self, narrow: bool, ascii: bool) -> String {
        let opts = DisplayOptions { ascii };
        let mut parts: Vec<String> = Vec::with_capacity(9);

        if self.ignored.is_some() {
            parts.push(if ascii { "!" } else { "⚠" }.to_owned());
        }
        if !narrow {
            parts.push(self.local_time.to_string());
        }
        parts.push(self.direction.mark(ascii).to_owned());
        parts.push(self.kind.label().to_owned());

        match self.kind {
            EntryKind::InvalidLine => {
                let clean = clean_single_line_with(&self.text, TextPlace::Plain, opts);
                let preview: String = clean.chars().take(INVALID_PREVIEW_CHARS).collect();
                if !preview.is_empty() {
                    parts.push(preview);
                }
            }
            EntryKind::Request | EntryKind::Response(_) | EntryKind::Notification => {
                if let Some(method) = &self.method {
                    parts.push(clean_single_line_with(method, TextPlace::Plain, opts));
                    if method == "session/update"
                        && let Some(update) = &self.session_update
                    {
                        parts.push(clean_single_line_with(update, TextPlace::Plain, opts));
                    }
                }
            }
        }

        if let Some(id) = &self.request_id {
            parts.push(format!(
                "#{}",
                clean_single_line_with(id, TextPlace::Plain, opts)
            ));
        }

        if let EntryKind::Response(outcome) = self.kind {
            match outcome {
                ResponseOutcome::Ok => parts.push("ok".to_owned()),
                ResponseOutcome::Error(code) => parts.push(format!("error {code}")),
            }
        }

        if !narrow {
            parts.push(format!("{} B", self.size));
        }

        if let Some(reason) = self.ignored {
            parts.push(format!("ignored: {}", reason.as_str()));
        }

        parts.join(" ")
    }

    /// Format the expanded detail lines for display in the protocol log view.
    pub fn detail_lines(&self, ascii: bool) -> Vec<String> {
        let opts = DisplayOptions { ascii };
        if self.omitted_bytes > 0 {
            let cleaned = clean_multiline_with(&self.text, TextPlace::Plain, opts);
            let mut lines: Vec<String> = cleaned.split('\n').map(str::to_owned).collect();
            let ellipsis = if ascii { "..." } else { "…" };
            lines.push(format!("{ellipsis} +{} bytes", self.omitted_bytes));
            return lines;
        }
        let body = if self.kind != EntryKind::InvalidLine {
            pretty_json(&self.text).unwrap_or_else(|| self.text.clone())
        } else {
            self.text.clone()
        };
        let cleaned = clean_multiline_with(&body, TextPlace::Plain, opts);
        cleaned.split('\n').map(str::to_owned).collect()
    }

    /// Format the detail text for copying to the clipboard.
    pub fn detail_for_copy(&self, ascii: bool) -> String {
        if self.omitted_bytes > 0 {
            let cleaned = clean_for_copy(&self.text, TextPlace::Plain);
            let ellipsis = if ascii { "..." } else { "…" };
            return format!("{cleaned}\n{ellipsis} +{} bytes", self.omitted_bytes);
        }
        let body = if self.kind != EntryKind::InvalidLine {
            pretty_json(&self.text).unwrap_or_else(|| self.text.clone())
        } else {
            self.text.clone()
        };
        clean_for_copy(&body, TextPlace::Plain)
    }

    /// Whether the row text or kept entry text contains `needle_lower` (case-insensitive).
    pub fn matches_query(&self, needle_lower: &str) -> bool {
        let row = self.format_row_untruncated(false, false);
        row.to_lowercase().contains(needle_lower) || self.text.to_lowercase().contains(needle_lower)
    }
}

/// Pretty-print a JSON string with 2-space indent and one key per line.
fn pretty_json(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// Largest byte index `<= max` that lies on a UTF-8 character boundary.
fn floor_char_boundary(text: &str, max: usize) -> usize {
    let mut index = max.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// Active section of the protocol log overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogSection {
    #[default]
    Messages,
    ErrorOutput,
}

impl LogSection {
    pub fn title(self) -> &'static str {
        match self {
            LogSection::Messages => "Messages",
            LogSection::ErrorOutput => "Agent error output",
        }
    }

    pub fn next(self) -> Self {
        match self {
            LogSection::Messages => LogSection::ErrorOutput,
            LogSection::ErrorOutput => LogSection::Messages,
        }
    }
}

/// A pending clipboard copy produced by a copy action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRequest {
    pub text: String,
    pub label: String,
}

/// One rendered line of the protocol log overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayRow {
    pub text: String,
    pub selected: bool,
    pub is_detail: bool,
}

/// In-memory protocol log and its viewer state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolLog {
    next_seq: u64,
    entries: VecDeque<LogEntry>,
    errors: VecDeque<String>,
    section: LogSection,
    message_cursor: usize,
    message_follow: bool,
    message_scroll: usize,
    expanded: HashSet<u64>,
    error_cursor: usize,
    error_follow: bool,
    error_scroll: usize,
    searching: bool,
    search_input: String,
    search_query: Option<String>,
}

impl Default for ProtocolLog {
    fn default() -> Self {
        ProtocolLog {
            next_seq: 0,
            entries: VecDeque::new(),
            errors: VecDeque::new(),
            section: LogSection::Messages,
            message_cursor: 0,
            message_follow: true,
            message_scroll: 0,
            expanded: HashSet::new(),
            error_cursor: 0,
            error_follow: true,
            error_scroll: 0,
            searching: false,
            search_input: String::new(),
            search_query: None,
        }
    }
}

impl ProtocolLog {
    /// Kept protocol log entries, oldest first.
    pub fn entries(&self) -> &VecDeque<LogEntry> {
        &self.entries
    }

    /// Kept agent standard error lines, oldest first.
    pub fn errors(&self) -> &VecDeque<String> {
        &self.errors
    }

    /// Active section of the protocol log overlay.
    pub fn section(&self) -> LogSection {
        self.section
    }

    /// Cursor index in the active section.
    pub fn cursor(&self) -> usize {
        match self.section {
            LogSection::Messages => self.message_cursor,
            LogSection::ErrorOutput => self.error_cursor,
        }
    }

    /// Whether the active section currently follows new entries.
    pub fn is_following(&self) -> bool {
        match self.section {
            LogSection::Messages => self.message_follow,
            LogSection::ErrorOutput => self.error_follow,
        }
    }

    /// Top visual row index in the active section when not following.
    pub fn scroll_top(&self) -> usize {
        match self.section {
            LogSection::Messages => self.message_scroll,
            LogSection::ErrorOutput => self.error_scroll,
        }
    }

    /// Whether the entry with `seq` is currently expanded.
    pub fn is_expanded(&self, seq: u64) -> bool {
        self.expanded.contains(&seq)
    }

    /// Whether the search input bar is currently active.
    pub fn is_searching(&self) -> bool {
        self.searching
    }

    /// Current text typed in the search input bar.
    pub fn search_input(&self) -> &str {
        &self.search_input
    }

    /// Last confirmed search query.
    pub fn search_query(&self) -> Option<&str> {
        self.search_query.as_deref()
    }

    /// Append one entry, dropping the oldest if at capacity (2000).
    pub(crate) fn push_entry(&mut self, mut entry: LogEntry, ascii: bool) {
        self.next_seq += 1;
        entry.seq = self.next_seq;
        if self.entries.len() == MAX_LOG_ENTRIES
            && let Some(dropped) = self.entries.pop_front()
        {
            let dropped_lines = if self.expanded.remove(&dropped.seq) {
                1 + dropped.detail_lines(ascii).len()
            } else {
                1
            };
            if !self.message_follow {
                self.message_cursor = self.message_cursor.saturating_sub(1);
                self.message_scroll = self.message_scroll.saturating_sub(dropped_lines);
            }
        }
        self.entries.push_back(entry);
        if self.message_follow {
            self.message_cursor = self.entries.len().saturating_sub(1);
        }
    }

    /// Append one standard error line (truncated to 10 000 characters), dropping
    /// the oldest if at capacity (200).
    pub(crate) fn push_error(&mut self, line: String) {
        let kept: String = line.chars().take(MAX_ERROR_LINE_CHARS).collect();
        if self.errors.len() == MAX_ERROR_LINES {
            self.errors.pop_front();
            if !self.error_follow {
                self.error_cursor = self.error_cursor.saturating_sub(1);
                self.error_scroll = self.error_scroll.saturating_sub(1);
            }
        }
        self.errors.push_back(kept);
        if self.error_follow {
            self.error_cursor = self.errors.len().saturating_sub(1);
        }
    }

    /// Reset view focus when opening the protocol log overlay.
    pub(crate) fn open(&mut self) {
        self.section = LogSection::Messages;
        self.searching = false;
        self.search_input.clear();
        self.message_follow = true;
        self.message_cursor = self.entries.len().saturating_sub(1);
        self.error_follow = true;
        self.error_cursor = self.errors.len().saturating_sub(1);
    }

    /// Switch between `Messages` and `Agent error output`.
    pub(crate) fn next_section(&mut self) {
        self.searching = false;
        self.search_input.clear();
        self.section = self.section.next();
        match self.section {
            LogSection::Messages if self.message_follow => {
                self.message_cursor = self.entries.len().saturating_sub(1);
            }
            LogSection::ErrorOutput if self.error_follow => {
                self.error_cursor = self.errors.len().saturating_sub(1);
            }
            _ => {}
        }
    }

    /// Move cursor up by `steps` items in the active section.
    pub(crate) fn move_up(&mut self, steps: usize, viewport_rows: usize, ascii: bool) {
        let len = self.active_len();
        if len == 0 {
            return;
        }
        self.anchor_scroll_if_following(viewport_rows, ascii);
        let cursor = self.active_cursor_mut();
        *cursor = cursor.saturating_sub(steps);
        let new_cursor = *cursor;
        self.set_active_follow(new_cursor + 1 >= len);
        self.ensure_cursor_visible(viewport_rows, ascii);
    }

    /// Move cursor down by `steps` items in the active section.
    pub(crate) fn move_down(&mut self, steps: usize, viewport_rows: usize, ascii: bool) {
        let len = self.active_len();
        if len == 0 {
            return;
        }
        self.anchor_scroll_if_following(viewport_rows, ascii);
        let cursor = self.active_cursor_mut();
        *cursor = (*cursor + steps).min(len - 1);
        let new_cursor = *cursor;
        self.set_active_follow(new_cursor + 1 >= len);
        self.ensure_cursor_visible(viewport_rows, ascii);
    }

    /// Move cursor to the first item of the active section.
    pub(crate) fn move_top(&mut self, viewport_rows: usize, ascii: bool) {
        let len = self.active_len();
        if len == 0 {
            return;
        }
        *self.active_cursor_mut() = 0;
        *self.active_scroll_mut() = 0;
        self.set_active_follow(len <= 1);
        self.ensure_cursor_visible(viewport_rows, ascii);
    }

    /// Move cursor to the last item and resume follow.
    pub(crate) fn move_bottom(&mut self, viewport_rows: usize, ascii: bool) {
        let len = self.active_len();
        if len == 0 {
            self.set_active_follow(true);
            return;
        }
        *self.active_cursor_mut() = len - 1;
        self.set_active_follow(true);
        let total = self.total_visual_lines(ascii);
        *self.active_scroll_mut() = total.saturating_sub(viewport_rows);
    }

    /// Toggle detail expansion for the entry at the cursor in `Messages`.
    pub(crate) fn toggle_item(&mut self, viewport_rows: usize, ascii: bool) {
        if self.section != LogSection::Messages {
            return;
        }
        let Some(entry) = self.entries.get(self.message_cursor) else {
            return;
        };
        let seq = entry.seq;
        if !self.expanded.remove(&seq) {
            self.expanded.insert(seq);
        }
        self.ensure_cursor_visible(viewport_rows, ascii);
    }

    /// Enter search input mode.
    pub(crate) fn start_search(&mut self) {
        self.searching = true;
        self.search_input.clear();
    }

    /// Append a character to the search input.
    pub(crate) fn search_push(&mut self, ch: char) {
        if self.searching {
            self.search_input.push(ch);
        }
    }

    /// Remove the last character from the search input.
    pub(crate) fn search_backspace(&mut self) {
        if self.searching {
            self.search_input.pop();
        }
    }

    /// Cancel search input mode without changing cursor.
    pub(crate) fn cancel_search(&mut self) {
        self.searching = false;
        self.search_input.clear();
    }

    /// Confirm the search input and move to the next matching item.
    ///
    /// Returns `Ok(true)` if matched, `Ok(false)` if empty query (cancelled),
    /// or `Err(())` when no item matches.
    pub(crate) fn confirm_search(&mut self, viewport_rows: usize, ascii: bool) -> Result<bool, ()> {
        self.searching = false;
        let query = std::mem::take(&mut self.search_input);
        if query.is_empty() {
            return Ok(false);
        }
        self.search_query = Some(query);
        if self.find_match(true, viewport_rows, ascii) {
            Ok(true)
        } else {
            Err(())
        }
    }

    /// Jump to the next or previous match for the last search query.
    ///
    /// Returns `Some(true)` if matched, `Some(false)` if no match, `None` if no query.
    pub(crate) fn search_step(
        &mut self,
        forward: bool,
        viewport_rows: usize,
        ascii: bool,
    ) -> Option<bool> {
        self.search_query.as_ref()?;
        Some(self.find_match(forward, viewport_rows, ascii))
    }

    fn find_match(&mut self, forward: bool, viewport_rows: usize, ascii: bool) -> bool {
        let Some(query) = &self.search_query else {
            return false;
        };
        let needle = query.to_lowercase();
        let len = self.active_len();
        if len == 0 {
            return false;
        }
        let cursor = self.cursor().min(len - 1);
        let found = (1..=len).find_map(|offset| {
            let index = if forward {
                (cursor + offset) % len
            } else {
                (cursor + len - (offset % len)) % len
            };
            self.item_matches(index, &needle).then_some(index)
        });
        let Some(index) = found else {
            return false;
        };
        self.anchor_scroll_if_following(viewport_rows, ascii);
        *self.active_cursor_mut() = index;
        self.set_active_follow(index + 1 >= len);
        self.ensure_cursor_visible(viewport_rows, ascii);
        true
    }

    fn item_matches(&self, index: usize, needle_lower: &str) -> bool {
        match self.section {
            LogSection::Messages => self
                .entries
                .get(index)
                .is_some_and(|e| e.matches_query(needle_lower)),
            LogSection::ErrorOutput => self
                .errors
                .get(index)
                .is_some_and(|line| line.to_lowercase().contains(needle_lower)),
        }
    }

    /// Build the copy payload for `view.copy_item` in the active section.
    pub(crate) fn copy_item(&self, ascii: bool) -> Option<CopyRequest> {
        match self.section {
            LogSection::Messages => {
                let entry = self.entries.get(self.message_cursor)?;
                Some(CopyRequest {
                    text: entry.detail_for_copy(ascii),
                    label: "Copied 1 message".to_owned(),
                })
            }
            LogSection::ErrorOutput => {
                let line = self.errors.get(self.error_cursor)?;
                Some(CopyRequest {
                    text: clean_for_copy(line, TextPlace::Plain),
                    label: "Copied 1 line".to_owned(),
                })
            }
        }
    }

    /// Visible rows for rendering the active section in a viewport of `columns x height`.
    pub fn visible_rows(&self, columns: u16, height: usize, ascii: bool) -> Vec<DisplayRow> {
        if height == 0 {
            return Vec::new();
        }
        let all = self.all_display_rows(columns, ascii);
        if all.is_empty() {
            return Vec::new();
        }
        let start = if self.is_following() {
            all.len().saturating_sub(height)
        } else {
            self.scroll_top().min(all.len().saturating_sub(1))
        };
        let end = (start + height).min(all.len());
        all[start..end].to_vec()
    }

    fn all_display_rows(&self, columns: u16, ascii: bool) -> Vec<DisplayRow> {
        let width = usize::from(columns);
        let opts = DisplayOptions { ascii };
        match self.section {
            LogSection::Messages => {
                let mut rows = Vec::with_capacity(self.entries.len());
                for (index, entry) in self.entries.iter().enumerate() {
                    rows.push(DisplayRow {
                        text: entry.format_row(columns, ascii),
                        selected: index == self.message_cursor,
                        is_detail: false,
                    });
                    if self.expanded.contains(&entry.seq) {
                        for detail in entry.detail_lines(ascii) {
                            rows.push(DisplayRow {
                                text: truncate_to_width(&detail, width),
                                selected: false,
                                is_detail: true,
                            });
                        }
                    }
                }
                rows
            }
            LogSection::ErrorOutput => self
                .errors
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let clean = clean_single_line_with(line, TextPlace::Plain, opts);
                    DisplayRow {
                        text: truncate_to_width(&clean, width),
                        selected: index == self.error_cursor,
                        is_detail: false,
                    }
                })
                .collect(),
        }
    }

    fn active_len(&self) -> usize {
        match self.section {
            LogSection::Messages => self.entries.len(),
            LogSection::ErrorOutput => self.errors.len(),
        }
    }

    fn active_cursor_mut(&mut self) -> &mut usize {
        match self.section {
            LogSection::Messages => &mut self.message_cursor,
            LogSection::ErrorOutput => &mut self.error_cursor,
        }
    }

    fn active_scroll_mut(&mut self) -> &mut usize {
        match self.section {
            LogSection::Messages => &mut self.message_scroll,
            LogSection::ErrorOutput => &mut self.error_scroll,
        }
    }

    fn set_active_follow(&mut self, follow: bool) {
        match self.section {
            LogSection::Messages => self.message_follow = follow,
            LogSection::ErrorOutput => self.error_follow = follow,
        }
    }

    fn anchor_scroll_if_following(&mut self, viewport_rows: usize, ascii: bool) {
        if self.is_following() {
            let total = self.total_visual_lines(ascii);
            *self.active_scroll_mut() = total.saturating_sub(viewport_rows);
        }
    }

    fn total_visual_lines(&self, ascii: bool) -> usize {
        match self.section {
            LogSection::Messages => self
                .entries
                .iter()
                .map(|entry| {
                    if self.expanded.contains(&entry.seq) {
                        1 + entry.detail_lines(ascii).len()
                    } else {
                        1
                    }
                })
                .sum(),
            LogSection::ErrorOutput => self.errors.len(),
        }
    }

    fn cursor_visual_line(&self, ascii: bool) -> usize {
        match self.section {
            LogSection::Messages => self
                .entries
                .iter()
                .take(self.message_cursor)
                .map(|entry| {
                    if self.expanded.contains(&entry.seq) {
                        1 + entry.detail_lines(ascii).len()
                    } else {
                        1
                    }
                })
                .sum(),
            LogSection::ErrorOutput => self.error_cursor,
        }
    }

    fn ensure_cursor_visible(&mut self, viewport_rows: usize, ascii: bool) {
        if viewport_rows == 0 || self.active_len() == 0 {
            return;
        }
        let line = self.cursor_visual_line(ascii);
        let scroll = self.active_scroll_mut();
        if line < *scroll {
            *scroll = line;
        } else if line >= *scroll + viewport_rows {
            *scroll = line + 1 - viewport_rows;
        }
    }
}
