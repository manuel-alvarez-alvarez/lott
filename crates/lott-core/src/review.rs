//! The diff review: the file changes that the agent reported, the line
//! comments and their submit into the draft.
//!
//! The review builds its content only from the diffs of completed tool calls
//! in the timeline (decision D23). It reads no file and no version control.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use similar::TextDiff;

use crate::composer::Draft;
use crate::diagnostics::CopyRequest;
use crate::key::{Key, KeyCode};
use crate::keymap::Dispatch;
use crate::model::{Item, Patch, Session, SessionId, ToolCallId, ToolContent, ToolStatus};
use crate::safety::{
    DisplayOptions, TextPlace, clean_single_line_with, display_width, truncate_start_ellipsis,
    truncate_to_width_ellipsis,
};
use crate::shell::Overlay;
use crate::transcript::diff::{
    Anchor, DiffStyle, ReviewLine, Side, display_path, review_patch, review_text_diff, text_counts,
};
use crate::transcript::style::{RenderOptions, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use crate::transcript::wrap::wrap_code_line;
use crate::{Context, State};

/// The text of the review when no change counts.
pub const NO_CHANGE: &str = "The agent reported no file change";
/// The first words of the header.
pub const TITLE: &str = "Changes that the agent reported";
/// The dim help text of the second row.
pub const HELP: &str = "lott does not read your files";
/// The footer message of a row that takes no comment.
pub const NO_COMMENT_HERE: &str = "No comment on this line";
/// The footer message of a submit with no comment.
pub const NO_COMMENT_TO_SUBMIT: &str = "No comment to submit";
/// The footer message of a copy with no text.
pub const NO_TEXT_TO_COPY: &str = "No text to copy";
/// The reason of an action that a child session does not have.
pub const NOT_FOR_SUBAGENT: &str = "Not possible for a subagent";
/// The first line of the submitted text.
pub const SUBMIT_TITLE: &str = "Review comments:";

/// The width of the gutter of a diff row: the cursor mark, the comment mark
/// and a space.
const GUTTER: usize = 3;
/// The most rows of the comment input.
const INPUT_ROWS: usize = 5;

/// The identity of a row of the file list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EntryKey {
    /// All the diffs of one path, joined.
    Path(PathBuf),
    /// One change of a change list of ACP v2.
    Change {
        call: ToolCallId,
        content: usize,
        change: usize,
    },
}

/// A comment on one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Comment {
    entry: EntryKey,
    path: PathBuf,
    side: Side,
    number: usize,
    line_text: String,
    text: String,
}

impl Comment {
    fn matches(&self, anchor: &Anchor) -> bool {
        self.side == anchor.side && self.number == anchor.number && self.line_text == anchor.text
    }
}

/// What a session remembers of its review.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReviewMemory {
    comments: Vec<Comment>,
    /// The row that was selected at the last change of the selection.
    last: Option<EntryKey>,
}

/// The text of a row of the file list.
#[derive(Clone, Debug)]
enum Kind {
    Text {
        base: Option<String>,
        current: String,
    },
    Change {
        operation: String,
        old_path: Option<PathBuf>,
        patch: Option<Patch>,
    },
}

#[derive(Clone, Debug)]
struct Entry {
    key: EntryKey,
    path: PathBuf,
    kind: Kind,
}

/// The line of the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CursorId {
    Line(Side, usize),
    Outdated(Side, usize, String),
}

#[derive(Debug)]
struct ReviewInput {
    draft: Draft,
    at: CursorId,
}

/// The state of the open review.
#[derive(Debug, Default)]
pub(crate) struct ReviewState {
    session: Option<SessionId>,
    selected: Option<EntryKey>,
    index: usize,
    cursor: Option<CursorId>,
    /// The position among the targets at the last move.
    hint: usize,
    top: usize,
    input: Option<ReviewInput>,
}

/// One line that the cursor reaches.
#[derive(Debug)]
struct Target {
    id: CursorId,
    anchor: Anchor,
    hunk: Option<usize>,
    row: usize,
    height: usize,
    comment: Option<usize>,
}

struct Built {
    rows: Vec<TranscriptRow>,
    targets: Vec<Target>,
    /// The row and column of the cursor of the input.
    input_cursor: Option<(usize, usize)>,
}

/// One row of the file list as it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewFile {
    pub text: String,
    pub selected: bool,
}

/// What the review shows at a size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewView {
    /// The first row: the title and the number of files.
    pub header: String,
    /// The second row.
    pub help: &'static str,
    /// The text that shows in place of the list and the diff.
    pub message: Option<&'static str>,
    /// The rows of the file list that show.
    pub files: Vec<ReviewFile>,
    /// The rows of the diff region.
    pub rows: Vec<TranscriptRow>,
    /// The row of `rows` and the column of the cursor of the comment input.
    pub input_cursor: Option<(usize, usize)>,
}

fn rejected(call: &crate::model::ToolCall) -> bool {
    call.permission
        .as_ref()
        .is_some_and(|outcome| outcome.is_rejection())
}

/// The changes that count, in the order of their first change.
fn collect(session: &Session) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut at: HashMap<PathBuf, usize> = HashMap::new();
    for item in session.timeline.items() {
        let Item::ToolCall(call) = item else { continue };
        if call.status != ToolStatus::Completed || rejected(call) {
            continue;
        }
        for (content_index, content) in call.content.iter().enumerate() {
            match content {
                ToolContent::Diff(diff) => match at.get(&diff.path) {
                    Some(&place) => {
                        if let Kind::Text { current, .. } = &mut out[place].kind {
                            current.clone_from(&diff.new_text);
                        }
                    }
                    None => {
                        at.insert(diff.path.clone(), out.len());
                        out.push(Entry {
                            key: EntryKey::Path(diff.path.clone()),
                            path: diff.path.clone(),
                            kind: Kind::Text {
                                base: diff.old_text.clone(),
                                current: diff.new_text.clone(),
                            },
                        });
                    }
                },
                ToolContent::Patch(patch) => {
                    for (change_index, change) in patch.changes.iter().enumerate() {
                        out.push(Entry {
                            key: EntryKey::Change {
                                call: call.id.clone(),
                                content: content_index,
                                change: change_index,
                            },
                            path: change.path.clone(),
                            kind: Kind::Change {
                                operation: change.operation.clone(),
                                old_path: change.old_path.clone(),
                                patch: patch.patch.clone(),
                            },
                        });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The rows of the file list: the changes that count, and the paths that
/// have a comment.
fn list(session: &Session) -> Vec<Entry> {
    let comments = &session.review.comments;
    let mut entries: Vec<Entry> = collect(session)
        .into_iter()
        .filter(|entry| match &entry.kind {
            Kind::Text { base, current } if base.as_deref() == Some(current.as_str()) => {
                comments.iter().any(|comment| comment.entry == entry.key)
            }
            _ => true,
        })
        .collect();
    for comment in comments {
        if entries.iter().all(|entry| entry.key != comment.entry) {
            entries.push(Entry {
                key: comment.entry.clone(),
                path: comment.path.clone(),
                kind: Kind::Text {
                    base: Some(String::new()),
                    current: String::new(),
                },
            });
        }
    }
    entries
}

fn options(width: usize, ascii: bool, highlight: bool) -> RenderOptions {
    RenderOptions {
        width,
        ascii,
        icons: crate::icons::IconForm::plain(ascii),
        show_time: false,
        utc_offset: 0,
        syntax_highlight: highlight,
        diff_lines: usize::MAX,
        tool_output_lines: 0,
        failed_output_lines: 0,
        shell_output_lines: 0,
        review_key: None,
        spinner: None,
    }
}

fn plain(text: impl Into<String>, style: SpanStyle) -> TranscriptSpan {
    TranscriptSpan::new(text, style)
}

fn dim_row(text: &str, width: usize) -> Vec<TranscriptRow> {
    let (rows, _) = wrap_code_line(&[plain(text, SpanStyle::dim())], width, 0);
    rows
}

/// The operation row of a change of ACP v2: the words before its path, and
/// whether it is a status letter.
fn change_head(operation: &str, old: Option<&Path>, cwd: Option<&Path>, ascii: bool) -> String {
    let arrow = if ascii { "->" } else { "→" };
    match (operation, old) {
        ("add", _) => "A ".to_owned(),
        ("modify", _) => "M ".to_owned(),
        ("delete", _) => "delete ".to_owned(),
        ("move" | "copy", Some(old)) => {
            format!("{operation} {} {arrow} ", display_path(old, cwd))
        }
        (other, _) => format!("{other} "),
    }
}

/// The text of a row of the file list, cut to `width` columns.
fn file_row(
    entry: &Entry,
    cwd: Option<&Path>,
    width: usize,
    selected: bool,
    ascii: bool,
) -> String {
    let display = DisplayOptions { ascii };
    let mark = if selected { "> " } else { "  " };
    let path = clean_single_line_with(&display_path(&entry.path, cwd), TextPlace::Path, display);
    let (head, tail) = match &entry.kind {
        Kind::Text { base, current } => {
            let letter = if base.is_none() { "A " } else { "M " };
            let tail = text_counts(base.as_deref(), current)
                .map(|(added, removed)| format!(" +{added} -{removed}"))
                .unwrap_or_default();
            (letter.to_owned(), tail)
        }
        Kind::Change {
            operation,
            old_path,
            ..
        } => (
            change_head(operation, old_path.as_deref(), cwd, ascii),
            String::new(),
        ),
    };
    let fixed = display_width(mark) + display_width(&head) + display_width(&tail);
    let room = width.saturating_sub(fixed).max(1);
    let path = truncate_start_ellipsis(&path, room, display);
    truncate_to_width_ellipsis(&format!("{mark}{head}{path}{tail}"), width, display)
}

/// The text of the patch of a change that the review shows.
fn change_patch_text(entry: &Entry) -> Option<String> {
    let Kind::Change {
        old_path, patch, ..
    } = &entry.kind
    else {
        return None;
    };
    let patch = patch.as_ref().filter(|p| p.format == "git_patch")?;
    let mut paths = vec![entry.path.as_path()];
    paths.extend(old_path.as_deref());
    let lines = crate::transcript::diff::patch_text_lines(&patch.text, &paths);
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn with_newline(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    }
}

/// The copy text of a row: a unified diff, or the shown patch.
fn copy_text(entry: &Entry, cwd: Option<&Path>) -> Option<String> {
    match &entry.kind {
        Kind::Text { base, current } => {
            if base.as_deref() == Some(current.as_str()) {
                return None;
            }
            let path = display_path(&entry.path, cwd);
            let old_name = if base.is_none() {
                "/dev/null".to_owned()
            } else {
                path.clone()
            };
            let old = with_newline(base.as_deref().unwrap_or(""));
            let new = with_newline(current);
            let diff = TextDiff::from_lines(old.as_str(), new.as_str());
            let text = diff
                .unified_diff()
                .context_radius(3)
                .header(&old_name, &path)
                .to_string();
            Some(text)
        }
        Kind::Change { .. } => change_patch_text(entry),
    }
}

fn comment_rows(text: &str, width: usize, prefix: &str) -> Vec<TranscriptRow> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let (wrapped, _) = wrap_code_line(
            &[plain(line, SpanStyle::role(SpanRole::Info))],
            width.saturating_sub(GUTTER + 2).max(1),
            0,
        );
        for mut row in wrapped {
            row.spans.insert(
                0,
                plain(
                    format!("{}{prefix}", " ".repeat(GUTTER)),
                    SpanStyle::default(),
                ),
            );
            rows.push(row);
        }
    }
    rows
}

impl State {
    fn review_ascii(&self) -> bool {
        self.settings.ui.ascii
    }

    fn review_cwd(&self, session: &Session) -> Option<PathBuf> {
        session.cwd.clone().or_else(|| {
            session
                .parent
                .as_ref()
                .and_then(|parent| self.sessions.get(parent))
                .and_then(|parent| parent.cwd.clone())
        })
    }

    fn review_target_session(&self) -> Option<&Session> {
        let id = self.review.session.as_ref()?;
        self.sessions.get(id)
    }

    /// The rows of the overlay, as far as the state knows.
    fn review_rows(&self) -> usize {
        usize::from(self.screen.rows.saturating_sub(2)).max(1)
    }

    fn review_width(&self) -> usize {
        usize::from(self.screen.columns).max(1)
    }

    /// The rows of the file list for `count` files in `rows` rows.
    fn review_list_rows(rows: usize, count: usize) -> usize {
        count.clamp(1, (rows / 3).max(1))
    }

    fn review_diff_height(&self, count: usize) -> usize {
        let rows = self.review_rows();
        rows.saturating_sub(2 + Self::review_list_rows(rows, count))
            .max(1)
    }

    /// The lines of the diff of `entry`.
    fn review_entry_lines(
        &self,
        entry: &Entry,
        cwd: Option<&Path>,
        width: usize,
    ) -> Vec<ReviewLine> {
        let style = DiffStyle {
            options: options(
                width,
                self.review_ascii(),
                self.settings.transcript.syntax_highlight,
            ),
            cwd,
            dim: false,
        };
        let message = |text: String| {
            vec![ReviewLine {
                rows: dim_row(&text, width),
                anchor: None,
                hunk: 0,
            }]
        };
        match &entry.kind {
            Kind::Text { base, current } => {
                if base.as_deref() == Some(current.as_str()) {
                    return message("No change".to_owned());
                }
                review_text_diff(base.as_deref(), current, &entry.path, style)
            }
            Kind::Change {
                old_path, patch, ..
            } => match patch {
                None => message("No text for this change".to_owned()),
                Some(patch) if patch.format == "git_patch" => {
                    let mut paths = vec![entry.path.as_path()];
                    paths.extend(old_path.as_deref());
                    let lines = review_patch(&patch.text, &paths, style);
                    if lines.is_empty() {
                        message("No text for this change".to_owned())
                    } else {
                        lines
                    }
                }
                Some(patch) => {
                    let name = clean_single_line_with(
                        &patch.format,
                        TextPlace::Plain,
                        style.options.display(),
                    );
                    message(format!("Patch format {name} is not shown"))
                }
            },
        }
    }

    /// The rows and the targets of the diff of `entry`.
    fn review_build(&self, session: &Session, entry: &Entry, width: usize) -> Built {
        let cwd = self.review_cwd(session);
        let ascii = self.review_ascii();
        let inner = width.saturating_sub(GUTTER).max(1);
        let lines = self.review_entry_lines(entry, cwd.as_deref(), inner);
        let comments = &session.review.comments;
        let mine: Vec<usize> = comments
            .iter()
            .enumerate()
            .filter(|(_, comment)| comment.entry == entry.key)
            .map(|(index, _)| index)
            .collect();
        let mut used = vec![false; comments.len()];
        let mut rows: Vec<TranscriptRow> = Vec::new();
        let mut targets: Vec<Target> = Vec::new();
        let mut input_cursor = None;
        let mark = if ascii { "|" } else { "▎" };

        let emit =
            |rows: &mut Vec<TranscriptRow>,
             targets: &mut Vec<Target>,
             input_cursor: &mut Option<(usize, usize)>,
             mut body: Vec<TranscriptRow>,
             target: Option<(CursorId, Anchor, Option<usize>, Option<usize>)>| {
                let start = rows.len();
                let Some((id, anchor, hunk, comment)) = target else {
                    for row in &mut body {
                        row.spans
                            .insert(0, plain(" ".repeat(GUTTER), SpanStyle::default()));
                    }
                    rows.extend(body);
                    return;
                };
                let at_cursor = self.review.cursor.as_ref() == Some(&id);
                let gutter = |first: bool| {
                    let cursor = match (first && at_cursor, self.review_ascii()) {
                        (true, true) => "|",
                        (true, false) => "▌",
                        (false, _) => " ",
                    };
                    let flag = if first && comment.is_some() {
                        mark
                    } else {
                        " "
                    };
                    vec![
                        plain(cursor, SpanStyle::role(SpanRole::Accent).with_bold()),
                        plain(flag, SpanStyle::role(SpanRole::Accent)),
                        plain(" ", SpanStyle::default()),
                    ]
                };
                for (index, mut row) in body.into_iter().enumerate() {
                    let mut spans = gutter(index == 0);
                    spans.append(&mut row.spans);
                    row.spans = spans;
                    rows.push(row);
                }
                let input = self.review.input.as_ref().filter(|input| input.at == id);
                if let Some(input) = input {
                    let text_width = inner.saturating_sub(2).max(1);
                    let layout = input.draft.layout(text_width);
                    let top = layout.scroll_top(input.draft.scroll_top(), INPUT_ROWS);
                    let end = (top + INPUT_ROWS).min(layout.rows.len());
                    for row in top..end {
                        let text = layout.display_row(&input.draft, row, DisplayOptions { ascii });
                        let out = TranscriptRow {
                            spans: vec![
                                plain(" ".repeat(GUTTER), SpanStyle::default()),
                                plain(format!("{mark} "), SpanStyle::role(SpanRole::Accent)),
                                plain(text, SpanStyle::default()),
                            ],
                            ..TranscriptRow::default()
                        };
                        if row == layout.cursor_row {
                            *input_cursor = Some((rows.len(), GUTTER + 2 + layout.cursor_col));
                        }
                        rows.push(out);
                    }
                } else if let Some(index) = comment {
                    rows.extend(comment_rows(&comments[index].text, width, "  "));
                }
                targets.push(Target {
                    id,
                    anchor,
                    hunk,
                    row: start,
                    height: rows.len() - start,
                    comment,
                });
            };

        for line in lines {
            let Some(anchor) = line.anchor.clone() else {
                emit(&mut rows, &mut targets, &mut input_cursor, line.rows, None);
                continue;
            };
            let comment = mine
                .iter()
                .copied()
                .find(|&index| comments[index].matches(&anchor));
            if let Some(index) = comment {
                used[index] = true;
            }
            let id = CursorId::Line(anchor.side, anchor.number);
            emit(
                &mut rows,
                &mut targets,
                &mut input_cursor,
                line.rows,
                Some((id, anchor, Some(line.hunk), comment)),
            );
        }
        let mut outdated: Vec<usize> = mine.into_iter().filter(|&index| !used[index]).collect();
        outdated.sort_by_key(|&index| comments[index].number);
        for index in outdated {
            let comment = &comments[index];
            let anchor = Anchor {
                side: comment.side,
                number: comment.number,
                text: comment.line_text.clone(),
                changed: false,
            };
            let id = CursorId::Outdated(comment.side, comment.number, comment.line_text.clone());
            let label = format!("outdated {}: {}", comment.number, comment.line_text);
            let body = dim_row(&label, inner);
            emit(
                &mut rows,
                &mut targets,
                &mut input_cursor,
                body,
                Some((id, anchor, None, Some(index))),
            );
        }
        Built {
            rows,
            targets,
            input_cursor,
        }
    }

    /// The place of the selected row in `entries`.
    fn review_selected(&self, entries: &[Entry]) -> Option<usize> {
        if entries.is_empty() {
            return None;
        }
        let found = self
            .review
            .selected
            .as_ref()
            .and_then(|key| entries.iter().position(|entry| &entry.key == key));
        Some(found.unwrap_or_else(|| self.review.index.min(entries.len() - 1)))
    }

    /// The target of the cursor: its own line, or the nearest.
    fn review_cursor_place(&self, targets: &[Target]) -> Option<usize> {
        if targets.is_empty() {
            return None;
        }
        let exact = self
            .review
            .cursor
            .as_ref()
            .and_then(|id| targets.iter().position(|target| &target.id == id));
        Some(exact.unwrap_or_else(|| self.review.hint.min(targets.len() - 1)))
    }

    fn review_first_change(targets: &[Target]) -> Option<usize> {
        targets.iter().position(|target| target.anchor.changed)
    }

    /// Select the row `entry` and put the cursor on its first change.
    fn review_select(&mut self, entry: &Entry, index: usize) {
        self.review.selected = Some(entry.key.clone());
        self.review.index = index;
        if let Some(id) = self.review.session.clone()
            && let Some(session) = self.sessions.get_mut(&id)
        {
            session.review.last = Some(entry.key.clone());
        }
        self.review.top = 0;
        let width = self.review_width();
        let place = self.review_target_session().map(|session| {
            let built = self.review_build(session, entry, width);
            let first = Self::review_first_change(&built.targets);
            first.map(|first| (built.targets[first].id.clone(), first))
        });
        match place.flatten() {
            Some((id, first)) => {
                self.review.cursor = Some(id);
                self.review.hint = first;
            }
            None => {
                self.review.cursor = None;
                self.review.hint = 0;
            }
        }
    }

    /// `diff.review`.
    pub(crate) fn open_review(&mut self) {
        if self.views.overlay() == Some(Overlay::Review) {
            return;
        }
        let Some(session) = self.on_screen() else {
            return;
        };
        let id = session.id.clone();
        let entries = list(session);
        let last = session.review.last.clone();
        let index = last
            .and_then(|key| entries.iter().position(|entry| entry.key == key))
            .unwrap_or(0);
        self.review = ReviewState {
            session: Some(id),
            ..ReviewState::default()
        };
        if let Some(entry) = entries.get(index) {
            self.review_select(entry, index);
        }
        self.views.open_overlay(Overlay::Review);
    }

    /// Close the review when the session on screen is not the reviewed one.
    pub(crate) fn sync_review(&mut self) {
        if self.views.overlay() != Some(Overlay::Review) {
            return;
        }
        let current = self.on_screen().map(|session| session.id.clone());
        if current != self.review.session {
            self.review.input = None;
            self.views.close_overlay();
        }
    }

    /// Whether the comment input is open.
    pub(crate) fn review_input_open(&self) -> bool {
        self.views.overlay() == Some(Overlay::Review) && self.review.input.is_some()
    }

    /// The review at a size of `width` columns and `height` rows.
    pub fn review_view(&self, width: u16, height: u16) -> ReviewView {
        let Some(session) = self.review_target_session() else {
            return ReviewView::default();
        };
        let entries = list(session);
        let width = usize::from(width).max(1);
        let height = usize::from(height);
        let noun = if entries.len() == 1 { "file" } else { "files" };
        let mut view = ReviewView {
            header: format!("{TITLE} ({} {noun})", entries.len()),
            help: HELP,
            ..ReviewView::default()
        };
        let Some(selected) = self.review_selected(&entries) else {
            view.message = Some(NO_CHANGE);
            return view;
        };
        let cwd = self.review_cwd(session);
        let ascii = self.review_ascii();
        let list_rows = Self::review_list_rows(height, entries.len());
        let list_rows = list_rows
            .min(height.saturating_sub(2))
            .max(usize::from(height > 2));
        let first = (selected + 1).saturating_sub(list_rows);
        view.files = entries
            .iter()
            .enumerate()
            .skip(first)
            .take(list_rows)
            .map(|(index, entry)| ReviewFile {
                text: file_row(entry, cwd.as_deref(), width, index == selected, ascii),
                selected: index == selected,
            })
            .collect();
        let region = height.saturating_sub(2 + view.files.len());
        let built = self.review_build(session, &entries[selected], width);
        let total = built.rows.len();
        let mut top = self.review.top;
        if let Some(place) = self.review_cursor_place(&built.targets) {
            let target = &built.targets[place];
            let end = target.row + target.height;
            if target.row < top {
                top = target.row;
            } else if end > top + region {
                top = end.saturating_sub(region).min(target.row);
            }
        }
        top = top.min(total.saturating_sub(region));
        let end = (top + region).min(total);
        view.rows = built.rows[top.min(end)..end].to_vec();
        view.input_cursor = built
            .input_cursor
            .filter(|(row, _)| *row >= top && *row < end)
            .map(|(row, col)| (row - top, col));
        view
    }

    /// Keep the cursor line in view, with the stored scroll.
    fn review_follow(&mut self, built: &Built, count: usize) {
        let region = self.review_diff_height(count);
        let Some(place) = self.review_cursor_place(&built.targets) else {
            self.review.top = 0;
            return;
        };
        let target = &built.targets[place];
        let end = target.row + target.height;
        let mut top = self.review.top;
        if target.row < top {
            top = target.row;
        } else if end > top + region {
            top = end.saturating_sub(region).min(target.row);
        }
        self.review.top = top.min(built.rows.len().saturating_sub(region));
    }

    fn review_move_to(&mut self, built: &Built, count: usize, place: usize) {
        let target = &built.targets[place];
        self.review.cursor = Some(target.id.clone());
        self.review.hint = place;
        self.review_follow(built, count);
    }

    /// A key action of the review.
    pub(crate) fn run_review(&mut self, id: &str) {
        if self.review_input_open() {
            return;
        }
        let Some(session) = self.review_target_session() else {
            return;
        };
        let entries = list(session);
        let selected = self.review_selected(&entries);
        let cwd = self.review_cwd(session);
        let width = self.review_width();
        match id {
            "review.close" => {
                self.close_overlay();
                return;
            }
            "review.next_file" | "review.previous_file" => {
                let Some(selected) = selected else { return };
                let count = entries.len();
                let next = if id == "review.next_file" {
                    (selected + 1) % count
                } else {
                    (selected + count - 1) % count
                };
                let entry = entries[next].clone();
                self.review_select(&entry, next);
                let session = self.review_target_session().expect("the session is open");
                let built = self.review_build(session, &entry, width);
                self.review_follow(&built, count);
                return;
            }
            "review.submit" => {
                self.review_submit(&entries, cwd.as_deref());
                return;
            }
            _ => {}
        }
        let Some(selected) = selected else {
            if id == "review.copy" {
                self.say(NO_TEXT_TO_COPY.to_owned());
            }
            return;
        };
        if self.review.selected.as_ref() != Some(&entries[selected].key) {
            // The selected row went away: the next row takes its place.
            let entry = entries[selected].clone();
            self.review_select(&entry, selected);
        }
        let entry = &entries[selected];
        let session = self.review_target_session().expect("the session is open");
        let built = self.review_build(session, entry, width);
        let count = entries.len();
        let place = self.review_cursor_place(&built.targets);
        let region = self.review_diff_height(count);
        let half = (region / 2).max(1);
        match id {
            "review.down" => {
                if let Some(place) = place
                    && place + 1 < built.targets.len()
                {
                    self.review_move_to(&built, count, place + 1);
                }
            }
            "review.up" => {
                if let Some(place) = place
                    && place > 0
                {
                    self.review_move_to(&built, count, place - 1);
                }
            }
            "review.half_down" | "review.half_up" => {
                let down = id == "review.half_down";
                let max_top = built.rows.len().saturating_sub(region);
                self.review.top = if down {
                    (self.review.top + half).min(max_top)
                } else {
                    self.review.top.saturating_sub(half)
                };
                if let Some(place) = place {
                    let row = built.targets[place].row;
                    let wanted = if down {
                        row + half
                    } else {
                        row.saturating_sub(half)
                    };
                    let next = if down {
                        built
                            .targets
                            .iter()
                            .position(|target| target.row >= wanted)
                            .unwrap_or(built.targets.len() - 1)
                    } else {
                        built
                            .targets
                            .iter()
                            .rposition(|target| target.row <= wanted)
                            .unwrap_or(0)
                    };
                    let top = self.review.top;
                    self.review_move_to(&built, count, next);
                    // The view moved by the half page; the cursor follows it.
                    self.review.top = if down {
                        top.max(self.review.top)
                    } else {
                        top.min(self.review.top)
                    };
                }
            }
            "review.next_hunk" | "review.previous_hunk" => {
                let Some(place) = place else { return };
                let current = built.targets[place].hunk;
                let wanted = if id == "review.next_hunk" {
                    current.and_then(|hunk| {
                        built
                            .targets
                            .iter()
                            .position(|target| target.hunk.is_some_and(|other| other > hunk))
                    })
                } else {
                    let before = current.map_or_else(
                        || built.targets.iter().filter_map(|t| t.hunk).max(),
                        |hunk| hunk.checked_sub(1),
                    );
                    before.and_then(|hunk| {
                        built
                            .targets
                            .iter()
                            .position(|target| target.hunk == Some(hunk))
                    })
                };
                if let Some(next) = wanted {
                    self.review_move_to(&built, count, next);
                }
            }
            "review.comment" => {
                let Some(place) = place else {
                    self.say(NO_COMMENT_HERE.to_owned());
                    return;
                };
                let target = &built.targets[place];
                let mut draft = Draft::default();
                if let Some(index) = target.comment {
                    let text = session.review.comments[index].text.clone();
                    draft.replace_text(&text);
                }
                let at = target.id.clone();
                self.review.cursor = Some(at.clone());
                self.review.hint = place;
                self.review.input = Some(ReviewInput { draft, at });
                let session = self.review_target_session().expect("the session is open");
                let built = self.review_build(session, &entries[selected], width);
                self.review_follow(&built, count);
            }
            "review.delete_comment" => {
                let Some(place) = place else { return };
                let Some(index) = built.targets[place].comment else {
                    return;
                };
                self.review_memory_mut(|memory| {
                    memory.comments.remove(index);
                });
            }
            "review.copy" => match copy_text(entry, cwd.as_deref()) {
                Some(text) => {
                    let lines = text.lines().count();
                    let noun = if lines == 1 { "line" } else { "lines" };
                    self.pending_copy = Some(CopyRequest {
                        text,
                        label: format!("Copied {lines} {noun}"),
                    });
                }
                None => self.say(NO_TEXT_TO_COPY.to_owned()),
            },
            _ => {}
        }
    }

    fn review_memory_mut(&mut self, change: impl FnOnce(&mut ReviewMemory)) {
        if let Some(id) = self.review.session.clone()
            && let Some(session) = self.sessions.get_mut(&id)
        {
            change(&mut session.review);
        }
    }

    /// The text of all comments, in the order of the file list.
    fn review_submit_text(
        &self,
        session: &Session,
        entries: &[Entry],
        cwd: Option<&Path>,
    ) -> Option<String> {
        let width = self.review_width();
        let mut parts = Vec::new();
        for entry in entries {
            let built = self.review_build(session, entry, width);
            let shown = display_path(&entry.path, cwd);
            for target in &built.targets {
                let Some(index) = target.comment else {
                    continue;
                };
                let comment = &session.review.comments[index];
                let removed = if comment.side == Side::Base {
                    " (removed line)"
                } else {
                    ""
                };
                parts.push(format!(
                    "{shown}:{}{removed}\n> {}\n{}",
                    comment.number, comment.line_text, comment.text
                ));
            }
        }
        (!parts.is_empty()).then(|| format!("{SUBMIT_TITLE}\n\n{}", parts.join("\n\n")))
    }

    fn review_submit(&mut self, entries: &[Entry], cwd: Option<&Path>) {
        let Some(session) = self.review_target_session() else {
            return;
        };
        let Some(text) = self.review_submit_text(session, entries, cwd) else {
            self.say(NO_COMMENT_TO_SUBMIT.to_owned());
            return;
        };
        self.review_memory_mut(|memory| memory.comments.clear());
        self.close_overlay();
        let draft = self.composer_mut();
        let existing = draft.text().trim_end_matches('\n').len();
        let end = draft.text().len();
        let addition = if existing == 0 {
            text
        } else {
            format!("\n\n{text}")
        };
        draft.replace_range_with_text(existing, end, &addition);
    }

    /// The key that the comment input takes.
    pub(crate) fn review_input_key(&mut self, key: Key, now: Instant) {
        if key == Key::plain(KeyCode::Esc) {
            self.review.input = None;
            return;
        }
        match self.keymap.dispatch(Context::Composer, key) {
            Dispatch::Text(c) => self.review_edit(now, |draft| draft.insert_char(c)),
            Dispatch::Action(action) => match action.id {
                "prompt.submit" => self.review_save(),
                "prompt.newline" => self.review_edit(now, Draft::insert_newline),
                "app.cancel_or_quit" => self.review.input = None,
                "edit.char_left" => self.review_edit(now, Draft::char_left),
                "edit.char_right" => self.review_edit(now, Draft::char_right),
                "edit.word_left" => self.review_edit(now, Draft::word_left),
                "edit.word_right" => self.review_edit(now, Draft::word_right),
                "edit.line_start" => self.review_edit(now, Draft::line_start),
                "edit.line_end" => self.review_edit(now, Draft::line_end),
                "edit.up" => {
                    let width = self.review_input_width();
                    self.review_edit(now, |draft| draft.move_up(width));
                }
                "edit.down" => {
                    let width = self.review_input_width();
                    self.review_edit(now, |draft| draft.move_down(width));
                }
                "edit.delete_back" => self.review_edit(now, Draft::delete_back),
                "edit.delete_forward" | "edit.delete_forward_or_quit" => {
                    self.review_edit(now, Draft::delete_forward);
                }
                "edit.delete_word_back" => self.review_kill(now, Draft::delete_word_back),
                "edit.delete_word_forward" => self.review_kill(now, Draft::delete_word_forward),
                "edit.kill_line_end" => self.review_kill(now, Draft::kill_line_end),
                "edit.kill_line_start" => self.review_kill(now, Draft::kill_line_start),
                "edit.yank" => {
                    if let Some(entry) = self.kill_ring.get(0).cloned() {
                        self.review_edit(now, |draft| {
                            draft.insert_fragment(&entry);
                        });
                    }
                }
                "edit.undo" => self.review_edit(now, Draft::undo),
                "edit.redo" => self.review_edit(now, Draft::redo),
                _ => {}
            },
            Dispatch::Unbound => {}
        }
    }

    /// The text of a paste into the comment input.
    pub(crate) fn review_input_paste(&mut self, text: &str, now: Instant) {
        self.review_edit(now, |draft| draft.paste(text, u32::MAX, u32::MAX));
    }

    fn review_input_width(&self) -> usize {
        self.review_width().saturating_sub(GUTTER + 2).max(1)
    }

    fn review_edit(&mut self, now: Instant, edit: impl FnOnce(&mut Draft)) {
        let width = self.review_input_width();
        if let Some(input) = self.review.input.as_mut() {
            input.draft.set_time(now);
            edit(&mut input.draft);
            input.draft.keep_cursor_in_view(width, INPUT_ROWS);
        }
    }

    fn review_kill(
        &mut self,
        now: Instant,
        kill: impl FnOnce(&mut Draft) -> Option<crate::composer::Fragment>,
    ) {
        let mut killed = None;
        self.review_edit(now, |draft| killed = kill(draft));
        if let Some(killed) = killed {
            self.kill_ring.push(killed);
        }
    }

    /// `Enter` in the comment input: save the comment, or remove it for a
    /// text that is empty.
    fn review_save(&mut self) {
        let Some(input) = self.review.input.take() else {
            return;
        };
        let text = input.draft.text().trim().to_owned();
        let Some(session) = self.review_target_session() else {
            return;
        };
        let entries = list(session);
        let Some(selected) = self.review_selected(&entries) else {
            return;
        };
        let entry = &entries[selected];
        let built = self.review_build(session, entry, self.review_width());
        let Some(target) = built.targets.iter().find(|target| target.id == input.at) else {
            return;
        };
        let existing = target.comment;
        let anchor = target.anchor.clone();
        let entry_key = entry.key.clone();
        let path = entry.path.clone();
        self.review_memory_mut(|memory| match (existing, text.is_empty()) {
            (Some(index), true) => {
                memory.comments.remove(index);
            }
            (Some(index), false) => memory.comments[index].text = text,
            (None, true) => {}
            (None, false) => memory.comments.push(Comment {
                entry: entry_key,
                path,
                side: anchor.side,
                number: anchor.number,
                line_text: anchor.text,
                text,
            }),
        });
    }
}
