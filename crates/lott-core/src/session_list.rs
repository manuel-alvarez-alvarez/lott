//! The session list overlay: rows, titles, relative times, scope, pagination,
//! filtering and narrow-width row formatting.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::agent::StoredSession;
use crate::model::{
    ContentBlock, Item, MessageKind, Place, Session, SessionId, SessionMark, Sessions,
};
use crate::safety::{
    DisplayOptions, TextPlace, clean_path, clean_single_line_with, display_width,
    truncate_start_ellipsis, truncate_to_width_ellipsis,
};
use crate::session_index::SessionIndex;

/// Maximum column width for a title derived from the first user message.
const FIRST_MESSAGE_TITLE_WIDTH: usize = 60;

/// Request the next page when the selection is this many rows or fewer from the end.
pub(crate) const PAGE_PREFETCH_THRESHOLD: usize = 5;

/// Which directories the session list shows for stored sessions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionScope {
    #[default]
    ThisDirectory,
    AllDirectories,
    Archived,
}

impl SessionScope {
    /// The scope after this one. The scope `Archived` needs the archive
    /// capability.
    pub(crate) fn next(self, archive: bool) -> Self {
        match self {
            SessionScope::ThisDirectory => SessionScope::AllDirectories,
            SessionScope::AllDirectories if archive => SessionScope::Archived,
            SessionScope::AllDirectories | SessionScope::Archived => SessionScope::ThisDirectory,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SessionScope::ThisDirectory => "this directory",
            SessionScope::AllDirectories => "all directories",
            SessionScope::Archived => "archived",
        }
    }
}

/// One row of the session list overlay (below the header).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionListRow {
    Live {
        place: Place,
        id: SessionId,
        mark: SessionMark,
        title: String,
        directory: Option<String>,
        time: Option<String>,
        /// The text of the second row: the first prompt and the message count.
        detail: Option<String>,
    },
    Stored {
        id: SessionId,
        cwd: PathBuf,
        title: String,
        directory: Option<String>,
        time: Option<String>,
        /// The text of the second row: the first prompt and the message count.
        detail: Option<String>,
    },
    Loading,
    Error(String),
    Disconnected,
    Empty,
}

impl SessionListRow {
    /// The text of the second row of a session: the first prompt, ` · ` and
    /// the message count. `None`: the session has one row.
    pub fn detail(&self) -> Option<&str> {
        match self {
            SessionListRow::Live { detail, .. } | SessionListRow::Stored { detail, .. } => {
                detail.as_deref()
            }
            _ => None,
        }
    }

    /// Whether this row represents an actual session (live or stored).
    pub fn is_session(&self) -> bool {
        matches!(
            self,
            SessionListRow::Live { .. } | SessionListRow::Stored { .. }
        )
    }
}

/// The view model of the session list overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionListView {
    pub header: String,
    pub filter: String,
    pub scope: SessionScope,
    pub rows: Vec<SessionListRow>,
    pub selected: usize,
}

/// A failed `session/list` request that `list.accept` can retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListError {
    pub cursor: Option<String>,
    pub text: String,
}

/// Internal session list state kept by [`crate::State`].
#[derive(Debug, Default)]
pub(crate) struct SessionListState {
    pub scope: SessionScope,
    pub filter: String,
    pub selected: usize,
    pub stored: Vec<StoredSession>,
    pub next_cursor: Option<String>,
    /// `Some(cursor)` while a `session/list` request with `cursor` is pending.
    pub loading: Option<Option<String>>,
    pub error: Option<ListError>,
}

impl SessionListState {
    /// Reset when the overlay opens.
    pub(crate) fn reset(&mut self) {
        self.scope = SessionScope::ThisDirectory;
        self.filter.clear();
        self.selected = 0;
        self.stored.clear();
        self.next_cursor = None;
        self.loading = None;
        self.error = None;
    }

    /// Drop stored rows and pagination state when changing scope.
    pub(crate) fn clear_stored(&mut self) {
        self.stored.clear();
        self.next_cursor = None;
        self.loading = None;
        self.error = None;
        self.selected = 0;
    }

    /// Append a page of stored sessions, deduplicating by ID.
    pub(crate) fn append_page(
        &mut self,
        sessions: Vec<StoredSession>,
        next_cursor: Option<String>,
    ) {
        self.loading = None;
        self.error = None;
        self.next_cursor = next_cursor;
        for entry in sessions {
            if !self.stored.iter().any(|existing| existing.id == entry.id) {
                self.stored.push(entry);
            }
        }
    }
}

/// The display title of a live session.
pub fn session_title(session: &Session, options: DisplayOptions) -> String {
    if let Some(title) = session.title.as_deref().filter(|t| !t.is_empty()) {
        return clean_single_line_with(title, TextPlace::Plain, options);
    }
    if let Some(first_line) = first_user_message_line(session) {
        let cleaned = clean_single_line_with(&first_line, TextPlace::Plain, options);
        if !cleaned.is_empty() {
            return truncate_to_width_ellipsis(&cleaned, FIRST_MESSAGE_TITLE_WIDTH, options);
        }
    }
    "New session".to_owned()
}

pub(crate) fn first_user_message_line(session: &Session) -> Option<String> {
    let message = session
        .timeline
        .items()
        .iter()
        .find_map(|item| match item {
            Item::Message(msg) if msg.kind == MessageKind::User => Some(msg),
            _ => None,
        })?;
    let mut text = String::new();
    for block in &message.content {
        if let ContentBlock::Text(part) = block {
            text.push_str(part);
        }
    }
    let line = text.lines().next()?.trim_end_matches('\r');
    (!line.is_empty()).then(|| line.to_owned())
}

/// The display title of a stored session.
pub fn stored_session_title(stored: &StoredSession, options: DisplayOptions) -> String {
    if let Some(title) = stored.title.as_deref().filter(|t| !t.is_empty()) {
        return clean_single_line_with(title, TextPlace::Plain, options);
    }
    let prefix: String = stored.id.0.chars().take(8).collect();
    format!(
        "Session {}",
        clean_single_line_with(&prefix, TextPlace::Plain, options)
    )
}

/// Format the relative age of `time` at `now`, rounding down.
pub fn format_relative_time(time: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(time).unwrap_or(Duration::ZERO).as_secs();
    if secs < 60 {
        "now".to_owned()
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86_400 {
        format!("{}h", secs / 3600)
    } else {
        format!("{}d", secs / 86_400)
    }
}

/// Format a session directory for display, replacing `home` with `~`.
pub fn format_directory(cwd: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home.filter(|h| !h.as_os_str().is_empty()) {
        if cwd == home {
            return "~".to_owned();
        }
        if let Ok(rel) = cwd.strip_prefix(home) {
            return format!("~/{}", clean_path(rel));
        }
    }
    clean_path(cwd)
}

fn matches_filter(needle: &str, title: &str, cwd: Option<&Path>, home: Option<&Path>) -> bool {
    if needle.is_empty() {
        return true;
    }
    if title.to_lowercase().contains(needle) {
        return true;
    }
    if let Some(cwd) = cwd {
        let raw = clean_path(cwd);
        if raw.to_lowercase().contains(needle) {
            return true;
        }
        let short = format_directory(cwd, home);
        if short.to_lowercase().contains(needle) {
            return true;
        }
    }
    false
}

/// The text of the second row of the session `id` of `agent`, from the local
/// index: `<first prompt> · <N> messages`. `None`: the entry has no first prompt.
fn detail_of(
    index: &SessionIndex,
    agent: Option<&str>,
    id: &SessionId,
    options: DisplayOptions,
) -> Option<String> {
    let entry = index.entry(agent?, id)?;
    let prompt = clean_single_line_with(entry.first_prompt.as_deref()?, TextPlace::Plain, options);
    if prompt.is_empty() {
        return None;
    }
    let dot = if options.ascii { " - " } else { " · " };
    Some(match entry.messages {
        Some(1) => format!("{prompt}{dot}1 message"),
        Some(count) => format!("{prompt}{dot}{count} messages"),
        None => prompt,
    })
}

/// Build the session list view for the current state and clock `now`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_view(
    list: &SessionListState,
    index: &SessionIndex,
    agent: Option<&str>,
    sessions: &Sessions,
    home: Option<&Path>,
    can_list: bool,
    connected: bool,
    now: SystemTime,
    options: DisplayOptions,
) -> SessionListView {
    let archived = list.scope == SessionScope::Archived;
    let prefix = if archived {
        "Archived sessions"
    } else if can_list {
        "Sessions"
    } else {
        "Sessions known to lott"
    };
    let header =
        crate::safety::ascii_form(&format!("{prefix} · {}", list.scope.label()), options.ascii);
    let needle = list.filter.to_lowercase();
    let show_dir = list.scope != SessionScope::ThisDirectory;

    let mut rows = Vec::new();
    let mut live_ids: HashSet<&SessionId> = HashSet::new();

    // The archived scope shows only the sessions of the responses.
    let live_entries = if archived {
        Vec::new()
    } else {
        sessions.live_entries().collect()
    };
    for (place, session) in live_entries {
        if !session.id.0.is_empty() {
            live_ids.insert(&session.id);
        }
        let title = session_title(session, options);
        let cwd = session.cwd.as_deref();
        if !matches_filter(&needle, &title, cwd, home) {
            continue;
        }
        let directory = show_dir
            .then(|| cwd.map(|path| format_directory(path, home)))
            .flatten();
        let time = session.last_activity.map(|t| format_relative_time(t, now));
        rows.push(SessionListRow::Live {
            place: place.clone(),
            id: session.id.clone(),
            mark: sessions.mark_of_place(place),
            title,
            directory,
            time,
            detail: detail_of(index, agent, &session.id, options),
        });
    }

    let mut stored_sorted: Vec<&StoredSession> = list
        .stored
        .iter()
        .filter(|entry| !live_ids.contains(&entry.id))
        .collect();
    stored_sorted.sort_by(|a, b| match (a.updated_at, b.updated_at) {
        (Some(ta), Some(tb)) => tb.cmp(&ta),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    });

    for entry in stored_sorted {
        let title = stored_session_title(entry, options);
        if !matches_filter(&needle, &title, Some(&entry.cwd), home) {
            continue;
        }
        let directory = show_dir.then(|| format_directory(&entry.cwd, home));
        let time = entry.updated_at.map(|t| format_relative_time(t, now));
        rows.push(SessionListRow::Stored {
            id: entry.id.clone(),
            cwd: entry.cwd.clone(),
            title,
            directory,
            time,
            detail: detail_of(index, agent, &entry.id, options),
        });
    }

    if !connected {
        rows.push(SessionListRow::Disconnected);
    } else if list.loading.is_some() {
        rows.push(SessionListRow::Loading);
    } else if let Some(error) = &list.error {
        rows.push(SessionListRow::Error(error.text.clone()));
    } else if rows.is_empty() {
        rows.push(SessionListRow::Empty);
    }

    let selected = list.selected.min(rows.len().saturating_sub(1));
    SessionListView {
        header,
        filter: list.filter.clone(),
        scope: list.scope,
        rows,
        selected,
    }
}

/// Format one row of the session list to fit in `width` terminal columns.
///
/// The mark and the relative time always show. When wider than `width`, the
/// directory is cut at its start first, and if still too wide the title is cut
/// at its end.
pub fn format_row(row: &SessionListRow, width: usize, options: DisplayOptions) -> String {
    if width == 0 {
        return String::new();
    }
    match row {
        SessionListRow::Loading => truncate_to_width_ellipsis("Loading", width, options),
        SessionListRow::Error(text) => truncate_to_width_ellipsis(text, width, options),
        SessionListRow::Disconnected => {
            truncate_to_width_ellipsis("The agent is not connected", width, options)
        }
        SessionListRow::Empty => truncate_to_width_ellipsis("No sessions", width, options),
        SessionListRow::Live {
            mark,
            title,
            directory,
            time,
            ..
        } => format_session_row(
            Some(*mark),
            title,
            directory.as_deref(),
            time.as_deref(),
            width,
            options,
        ),
        SessionListRow::Stored {
            title,
            directory,
            time,
            ..
        } => format_session_row(
            None,
            title,
            directory.as_deref(),
            time.as_deref(),
            width,
            options,
        ),
    }
}

fn format_session_row(
    mark: Option<SessionMark>,
    title: &str,
    directory: Option<&str>,
    time: Option<&str>,
    width: usize,
    options: DisplayOptions,
) -> String {
    let prefix = match mark {
        Some(mark) => format!("{} ", mark.symbol(options.ascii)),
        None => String::new(),
    };
    let prefix_w = display_width(&prefix);
    let time_str = time.unwrap_or("");
    let time_w = display_width(time_str);
    let time_reserve = if time_w > 0 { time_w + 1 } else { 0 };
    let avail = width.saturating_sub(prefix_w + time_reserve);

    let middle = match directory {
        None => truncate_to_width_ellipsis(title, avail, options),
        Some(dir) => {
            let title_w = display_width(title);
            let dir_w = display_width(dir);
            let sep_w = 2;
            if title_w + sep_w + dir_w <= avail {
                format!("{title}  {dir}")
            } else {
                let min_cut = if options.ascii { 4 } else { 2 };
                if avail >= title_w + sep_w + min_cut {
                    let dir_budget = avail - title_w - sep_w;
                    let cut_dir = truncate_start_ellipsis(dir, dir_budget, options);
                    format!("{title}  {cut_dir}")
                } else if avail >= min_cut + sep_w + min_cut {
                    let cut_dir = truncate_start_ellipsis(dir, min_cut, options);
                    let title_budget = avail - sep_w - display_width(&cut_dir);
                    let cut_title = truncate_to_width_ellipsis(title, title_budget, options);
                    format!("{cut_title}  {cut_dir}")
                } else {
                    truncate_to_width_ellipsis(title, avail, options)
                }
            }
        }
    };

    let left = format!("{prefix}{middle}");
    if time_w == 0 {
        left
    } else {
        let left_w = display_width(&left);
        let pad = width.saturating_sub(left_w + time_w);
        format!("{left}{}{time_str}", " ".repeat(pad))
    }
}
