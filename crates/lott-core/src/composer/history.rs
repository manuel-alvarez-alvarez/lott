//! The prompt history.
//!
//! The `composer` capability owns the rules. The host layer reads and writes
//! the file `history.jsonl`.

use std::time::{SystemTime, UNIX_EPOCH};

/// The kind of an entry that a sent prompt makes.
pub const KIND_PROMPT: &str = "prompt";

/// The kind of an entry that a `!` command makes.
pub const KIND_SHELL: &str = "shell";

/// One entry of the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub kind: String,
    pub text: String,
    /// The working directory at the time of the entry.
    pub cwd: String,
    /// The time of the entry in UTC, in the RFC 3339 form.
    pub time: String,
}

impl HistoryEntry {
    /// A prompt entry for `text`, with the time `time`.
    pub fn prompt(text: &str, cwd: &str, time: SystemTime) -> Self {
        Self::of_kind(KIND_PROMPT, text, cwd, time)
    }

    /// An entry of a `!` command.
    pub fn shell(text: &str, cwd: &str, time: SystemTime) -> Self {
        Self::of_kind(KIND_SHELL, text, cwd, time)
    }

    fn of_kind(kind: &str, text: &str, cwd: &str, time: SystemTime) -> Self {
        HistoryEntry {
            kind: kind.to_owned(),
            text: text.to_owned(),
            cwd: cwd.to_owned(),
            time: rfc3339_utc(time),
        }
    }
}

/// The entries of all directories, the oldest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    entries: Vec<HistoryEntry>,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History::new(1000)
    }
}

impl History {
    /// An empty history that holds at most `limit` entries.
    pub fn new(limit: usize) -> Self {
        History {
            entries: Vec::new(),
            limit,
        }
    }

    /// A history of `entries`, the oldest first. Only the newest `limit`
    /// entries stay.
    pub fn from_entries(limit: usize, mut entries: Vec<HistoryEntry>) -> Self {
        let extra = entries.len().saturating_sub(limit);
        entries.drain(..extra);
        History { entries, limit }
    }

    /// Add `entry`. Return `false` when a rule refuses it: the history is
    /// off, the text is only white space, or the newest entry of the same
    /// kind has the same text.
    pub fn add(&mut self, entry: HistoryEntry) -> bool {
        if self.limit == 0 || entry.text.trim().is_empty() {
            return false;
        }
        let newest = self.entries.iter().rev().find(|e| e.kind == entry.kind);
        if newest.is_some_and(|newest| newest.text == entry.text) {
            return false;
        }
        self.entries.push(entry);
        let extra = self.entries.len().saturating_sub(self.limit);
        self.entries.drain(..extra);
        true
    }

    /// Every entry, the oldest first.
    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    /// The texts of the entries of the kind `prompt`, the newest first.
    pub fn prompts(&self) -> Vec<&str> {
        self.of_kind(KIND_PROMPT)
    }

    /// The texts of the entries of the kind `shell`, the newest first.
    pub fn shells(&self) -> Vec<&str> {
        self.of_kind(KIND_SHELL)
    }

    fn of_kind(&self, kind: &str) -> Vec<&str> {
        self.entries
            .iter()
            .rev()
            .filter(|entry| entry.kind == kind)
            .map(|entry| entry.text.as_str())
            .collect()
    }
}

/// `time` in UTC, in the RFC 3339 form with whole seconds.
pub fn rfc3339_utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let rest = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The date of a day count since 1970-01-01, in the proleptic Gregorian
/// calendar.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}
