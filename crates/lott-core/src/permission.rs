//! The permission dialog: the queue of the requests, the key guard, the
//! selection, the answer and the layout of the rows.
//!
//! The `permissions` capability owns the rules.

use std::time::{Duration, Instant};

use crate::action::Context;
use crate::agent::ModelCommand;
use crate::icons::Icon;
use crate::keymap::Hint;
use crate::model::{
    ItemKey, OptionKind, PendingRequest, PermissionOption, PermissionOutcome, RequestId,
    RequestKind, SessionId, ToolCall, ToolKind,
};
use crate::safety::{TextPlace, clean_single_line_with, display_width};
use crate::shell::{Dialog, Focus};
use crate::transcript::markdown::render_markdown;
use crate::transcript::style::{RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use crate::transcript::tool::request_rows;
use crate::transcript::wrap::{wrap_code_line, wrap_words_prefixed};
use crate::{Key, State};

/// For this time after a dialog shows, a key that answers has no effect.
/// A key that the user typed for the composer must not answer a request.
pub const KEY_GUARD: Duration = Duration::from_millis(400);

/// The text of the composer rows while an overlay sets the dialog aside.
pub const ASIDE_TEXT: &str = "A request waits. Close this view to answer.";

/// The footer text for a request that the agent ended.
pub const WITHDRAWN: &str = "The agent withdrew the request";

/// The text that replaces the option rows of a request with no option.
const NO_OPTION: &str = "The agent gave no option";

/// An event that a session raised for the notifications of the terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub event: crate::settings::NotifyEvent,
    /// The session of the request. A question of the connection has none.
    pub session: Option<SessionId>,
}

/// The dialog that shows now.
#[derive(Clone, Debug, Default)]
pub(crate) struct PermissionState {
    /// The session and the ID of the request that the dialog shows.
    shown: Option<(Option<SessionId>, RequestId)>,
    /// The shown request is a question.
    question: bool,
    /// The time when the dialog showed. The key guard counts from it.
    since: Option<Instant>,
    pub(crate) selected: usize,
    full: bool,
    /// The first row of the subject that the full view shows.
    scroll: usize,
}

impl PermissionState {
    /// Whether a dialog shows.
    pub(crate) fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// Whether the dialog shows a question.
    pub(crate) fn is_question(&self) -> bool {
        self.shown.is_some() && self.question
    }

    /// Whether the dialog shows a question of the connection.
    pub(crate) fn is_connection_question(&self) -> bool {
        self.is_question() && self.shown.as_ref().is_some_and(|(s, _)| s.is_none())
    }
}

/// The rows of the dialog, from the top. The border is not in them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionLayout {
    pub rows: Vec<TranscriptRow>,
    /// The full view takes the whole screen above the footer.
    pub full: bool,
    /// The most that the subject can scroll, in the full view.
    max_scroll: usize,
    /// The rows that the subject has in the full view.
    viewport: usize,
    /// The first row and the count of the rows of each option that the window
    /// shows, as rows of `rows`. An option that is cut keeps its visible rows.
    /// An option that does not show has none.
    pub options: Vec<Option<(usize, usize)>>,
    /// The row of `rows` and the cell of the caret of a focused text field.
    /// The cursor of the terminal goes there.
    pub caret: Option<(usize, usize)>,
    /// The first row of the title row of the band, without the position fact.
    /// The rows of a title that wraps are the first rows of `rows`.
    pub title: String,
    /// The position fact at the right edge of the title row, such as `1 of 1`.
    pub fact: Option<String>,
    /// The icon of the title row.
    pub icon: Icon,
    /// The hints of the footer while the band has the keys.
    pub hints: Vec<Hint>,
    /// The spans of `rows` with the role `attention`: the row, the index of
    /// the span and whether it is a button that has the focus.
    pub attention: Vec<(usize, usize, bool)>,
    /// The rows with the plane `selection_background`.
    pub planes: Vec<usize>,
    /// The rows of a label that has the focus. They have `❯` in column 2.
    pub marks: Vec<usize>,
}

impl PermissionLayout {
    /// Set the scroll limits of a layout that the question dialog scrolls.
    pub(crate) fn set_scroll(&mut self, max_scroll: usize, viewport: usize) {
        self.max_scroll = max_scroll;
        self.viewport = viewport;
    }

    /// The most that the dialog can scroll.
    pub(crate) fn max_scroll(&self) -> usize {
        self.max_scroll
    }

    /// The rows that the scrolling region shows.
    pub(crate) fn viewport(&self) -> usize {
        self.viewport
    }

    /// A layout of rows with no option and no scroll.
    pub(crate) fn of_rows(rows: Vec<TranscriptRow>) -> Self {
        PermissionLayout {
            rows,
            full: false,
            max_scroll: 0,
            viewport: 0,
            options: Vec::new(),
            caret: None,
            title: String::new(),
            fact: None,
            icon: Icon::Question,
            hints: Vec::new(),
            attention: Vec::new(),
            planes: Vec::new(),
            marks: Vec::new(),
        }
    }

    /// The plain text of each row.
    pub fn lines(&self) -> Vec<String> {
        self.rows.iter().map(TranscriptRow::plain_text).collect()
    }
}

fn kind_action(kind: &OptionKind) -> Option<&'static str> {
    match kind {
        OptionKind::AllowOnce => Some("permission.allow_once"),
        OptionKind::AllowAlways => Some("permission.allow_always"),
        OptionKind::RejectOnce => Some("permission.reject_once"),
        OptionKind::RejectAlways => Some("permission.reject_always"),
        OptionKind::Unknown(_) => None,
    }
}

impl State {
    /// Whether a request of `session` belongs to the view on the main screen:
    /// the session on screen, or one of its descendants.
    fn permission_in_view(&self, session: &SessionId) -> bool {
        let Some(root) = self.on_screen().map(|s| s.id.clone()) else {
            return false;
        };
        let mut current = Some(session.clone());
        while let Some(id) = current {
            if id == root {
                return true;
            }
            current = self.sessions.get(&id).and_then(|s| s.parent.clone());
        }
        false
    }

    /// The requests that wait for the view on the main screen and the
    /// questions of the connection, oldest first. A question that `lott`
    /// cannot show is not in the queue.
    pub(crate) fn permission_queue(&self) -> Vec<(Option<SessionId>, PendingRequest)> {
        self.arrivals
            .iter()
            .filter(|(session, _)| session.as_ref().is_none_or(|s| self.permission_in_view(s)))
            .filter_map(|(session, id)| {
                let request = match session {
                    Some(session) => self
                        .sessions
                        .get(session)?
                        .requests
                        .iter()
                        .find(|request| request.id == *id)?,
                    None => self.requests.iter().find(|request| request.id == *id)?,
                };
                if matches!(&request.kind, RequestKind::Question(q) if crate::elicitation::unshowable(q))
                {
                    return None;
                }
                Some((session.clone(), request.clone()))
            })
            .collect()
    }

    /// The oldest request of a session of the view.
    fn permission_head(&self) -> Option<(Option<SessionId>, PendingRequest)> {
        self.permission_queue()
            .into_iter()
            .find(|(session, _)| session.is_some())
    }

    /// The oldest question of the connection.
    fn connection_head(&self) -> Option<(Option<SessionId>, PendingRequest)> {
        self.permission_queue()
            .into_iter()
            .find(|(session, _)| session.is_none())
    }

    /// Note a request that the state applies now.
    pub(crate) fn track_request(&mut self, session: Option<&SessionId>, id: &RequestId) {
        if !self.arrivals.iter().any(|(_, known)| known == id) {
            self.arrivals.push((session.cloned(), id.clone()));
        }
    }

    /// Choose the dialog that shows at `now`. A dialog that shows for a new
    /// request, or shows again, starts its key guard.
    pub(crate) fn sync_permission(&mut self, now: Instant) {
        let sessions = &self.sessions;
        let connection = &self.requests;
        self.arrivals.retain(|(session, id)| match session {
            Some(session) => sessions
                .get(session)
                .is_some_and(|s| s.requests.iter().any(|request| request.id == *id)),
            None => connection.iter().any(|request| request.id == *id),
        });
        let free = self.views.overlay().is_none() && self.views.dialog().is_none();
        // A question of the connection shows over each view, but not over a dialog.
        let next = if self.views.dialog().is_some() {
            None
        } else if free {
            self.permission_queue().into_iter().next()
        } else {
            self.connection_head()
        };
        let next = next.map(|(session, request)| (session, request.id));
        if next != self.permission.shown {
            let question = next
                .as_ref()
                .and_then(|(_, id)| {
                    self.permission_queue()
                        .into_iter()
                        .find(|(_, r)| r.id == *id)
                })
                .is_some_and(|(_, r)| matches!(r.kind, RequestKind::Question(_)));
            self.permission = PermissionState {
                shown: next,
                question,
                since: Some(now),
                ..PermissionState::default()
            };
        }
        self.sync_questions();
    }

    /// The request that the dialog shows, and its session.
    pub(crate) fn shown_request(&self) -> Option<(Option<SessionId>, PendingRequest)> {
        let (session, id) = self.permission.shown.as_ref()?;
        let request = match session {
            Some(session) => self
                .sessions
                .get(session)?
                .requests
                .iter()
                .find(|request| request.id == *id)?,
            None => self.requests.iter().find(|request| request.id == *id)?,
        };
        Some((session.clone(), request.clone()))
    }

    /// The ID of the request that the dialog shows.
    pub fn permission_request(&self) -> Option<&RequestId> {
        self.permission.shown.as_ref().map(|(_, id)| id)
    }

    /// Whether the full view of the dialog shows.
    pub fn permission_full(&self) -> bool {
        self.permission.shown.is_some() && self.permission.full
    }

    /// The tool call whose diff the open band shows. The transcript MUST NOT
    /// show the lines of that diff until the request ends.
    pub fn band_diff_call(&self) -> Option<&crate::model::ToolCallId> {
        if !self.permission.is_shown() || self.permission.is_question() {
            return None;
        }
        let (session, request) = self.shown_request()?;
        match &request.kind {
            RequestKind::Permission { tool_call, .. } => {
                let id = tool_call.as_ref()?;
                let session = self.sessions.get(&session?)?;
                let place = session.timeline.place_of(&ItemKey::ToolCall(id.clone()))?;
                match &session.timeline.items()[place] {
                    crate::model::Item::ToolCall(call)
                        if call
                            .content
                            .iter()
                            .any(|c| matches!(c, crate::model::ToolContent::Diff(_))) =>
                    {
                        Some(&call.id)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether an overlay sets a request aside. The composer rows then show
    /// [`ASIDE_TEXT`].
    pub fn permission_aside(&self) -> bool {
        self.views.overlay().is_some() && self.permission_head().is_some()
    }

    /// The letter of the option at `index`: a letter key works only when one
    /// option has its kind.
    fn option_letter(&self, options: &[PermissionOption], index: usize) -> Option<String> {
        let action = kind_action(&options[index].kind)?;
        if options
            .iter()
            .filter(|o| o.kind == options[index].kind)
            .count()
            != 1
        {
            return None;
        }
        let key = self.keymap.hint_key(Context::Dialog, action, |_| false)?;
        Some(key.hint_label())
    }

    /// The key guard is over at `now`.
    pub(crate) fn permission_guard_over(&self, now: Instant) -> bool {
        self.permission
            .since
            .is_none_or(|since| now.saturating_duration_since(since) >= KEY_GUARD)
    }

    /// The rows that the band may take: its title row and its last empty row
    /// are in the count. The smallest screen takes each row above the footer,
    /// and the full view each row above the footer rule. Another band leaves
    /// the composer row, the empty row before the band, one row of the
    /// transcript and the footer rule.
    pub fn band_room(&self, full: bool) -> usize {
        let rows = usize::from(self.screen.rows);
        if crate::is_smallest_screen(self.screen.columns, self.screen.rows) {
            rows.saturating_sub(1)
        } else if full {
            rows.saturating_sub(2)
        } else {
            rows.saturating_sub(5)
        }
        .max(3)
    }

    /// The width of a row of the band: from column 4 to the column before the last.
    pub fn band_width(&self) -> usize {
        usize::from(self.screen.columns.saturating_sub(5)).max(1)
    }

    /// The key of the action `id` in the hints of the dialog.
    fn dialog_key(&self, context: Context, id: &str) -> Option<String> {
        self.keymap
            .hint_key(context, id, |_| false)
            .map(|key| key.hint_label())
    }

    /// The lead line of a request: the agent, `asks to` and the phrase of the
    /// kind of the tool call.
    fn lead_phrase(&self, kind: Option<&ToolKind>) -> String {
        let phrase = match kind {
            Some(ToolKind::Edit) => "change a file",
            Some(ToolKind::Delete) => "delete a file",
            Some(ToolKind::Move) => "move a file",
            Some(ToolKind::Read) => "read a file",
            Some(ToolKind::Search) => "search the files",
            Some(ToolKind::Execute) => "run a command",
            Some(ToolKind::Fetch) => "fetch a page",
            _ => "use a tool",
        };
        format!("{} asks to {phrase}.", self.agent_name())
    }

    /// The layout of the dialog, or `None` when no dialog shows.
    pub fn permission_layout(&self) -> Option<PermissionLayout> {
        let (session_id, request) = self.shown_request()?;
        if let RequestKind::Question(question) = &request.kind {
            return self.question_layout(session_id.as_ref(), &request, question);
        }
        let session_id = session_id?;
        let session = self.sessions.get(&session_id)?;
        let RequestKind::Permission {
            tool_call,
            options: choices,
            details,
        } = &request.kind
        else {
            return None;
        };
        let ascii = self.settings.ui.ascii;
        let screen_rows = usize::from(self.screen.rows);
        let width = self.band_width();
        let render = crate::transcript::style::RenderOptions {
            width,
            ..self.transcript_render_options(self.screen.columns)
        };
        let display = render.display();
        let full = self.permission.full;
        let call: Option<&ToolCall> = tool_call.as_ref().and_then(|id| {
            let place = session.timeline.place_of(&ItemKey::ToolCall(id.clone()))?;
            match &session.timeline.items()[place] {
                crate::model::Item::ToolCall(call) => Some(call),
                _ => None,
            }
        });
        let sep = if ascii { " - " } else { " · " };

        // The title row: `Permission · ` and the title, with the position fact.
        let queued = self.permission_queue().len();
        let fact = format!("{} of {}", 1, queued.max(1));
        let title = match details {
            Some(details) => details.title.as_str(),
            None => call.map_or("Tool call", ToolCall::label),
        };
        let title = clean_single_line_with(title, TextPlace::PermissionDialog, display);
        let title_width = width.saturating_sub(display_width(&fact) + 2).max(1);
        let mut title_rows = wrap_code_line(
            &[span(
                &format!("Permission{sep}{title}"),
                SpanStyle::default().with_bold(),
            )],
            title_width,
            0,
        )
        .0;
        let first_title = if title_rows.is_empty() {
            String::new()
        } else {
            title_rows.remove(0).plain_text()
        };

        // The lead line, the description and the child session.
        let mut head: Vec<TranscriptRow> = title_rows;
        if session.parent.is_some() {
            let name = session
                .title
                .as_deref()
                .map(|t| clean_single_line_with(t, TextPlace::Plain, display))
                .filter(|t| !t.is_empty());
            let text = name.map_or_else(|| "Subagent".to_owned(), |t| format!("Subagent {t}"));
            head.extend(
                wrap_code_line(&[span(&text, SpanStyle::role(SpanRole::Accent))], width, 0).0,
            );
        }
        let command = details.as_ref().and_then(|d| d.command.as_ref());
        let lead = match (details, call) {
            (None, call) => Some(self.lead_phrase(call.map(|c| &c.kind))),
            (Some(_), _) if command.is_some() => Some(self.lead_phrase(Some(&ToolKind::Execute))),
            (Some(_), Some(call)) => Some(self.lead_phrase(Some(&call.kind))),
            (Some(_), None) => None,
        };
        if let Some(lead) = lead {
            head.extend(
                wrap_words_prefixed(
                    &[span(&lead, SpanStyle::default())],
                    width,
                    &[],
                    &[],
                    RowBg::None,
                    0,
                    false,
                )
                .0,
            );
        }
        if let Some(description) = details.as_ref().and_then(|d| d.description.as_deref()) {
            head.extend(render_markdown(description, SpanStyle::role(SpanRole::Text), render, 0).0);
        }

        // The subject and the detail.
        let cwd = self.sessions.working_directory(&session_id);
        let rows = request_rows(call, command, cwd, &session.terminals, render);
        let mut body = rows.subject;
        if full {
            body.extend(rows.detail);
        }

        // The option rows, with the first row of each option.
        let mut option_rows: Vec<TranscriptRow> = Vec::new();
        let mut firsts = Vec::new();
        let mut key_rows: Vec<usize> = Vec::new();
        let mut selected_rows: Vec<usize> = Vec::new();
        for (index, option) in choices.iter().enumerate() {
            let selected = index == self.permission.selected;
            let key = self
                .option_letter(choices, index)
                .or_else(|| (index < 9).then(|| (index + 1).to_string()))
                .unwrap_or_else(|| " ".to_owned());
            let key_width = display_width(&key);
            let style = if selected {
                SpanStyle::default().with_bold()
            } else {
                SpanStyle::default()
            };
            let name = clean_single_line_with(&option.name, TextPlace::PermissionDialog, display);
            let (wrapped, _) = wrap_words_prefixed(
                &[span(&name, style)],
                width,
                &[span(&key, style), span("  ", style)],
                &[span(&" ".repeat(key_width + 2), style)],
                RowBg::None,
                0,
                true,
            );
            firsts.push((option_rows.len(), wrapped.len().max(1)));
            key_rows.push(option_rows.len());
            if selected {
                selected_rows.extend(option_rows.len()..option_rows.len() + wrapped.len().max(1));
            }
            if wrapped.is_empty() {
                option_rows.push(TranscriptRow::from_spans(
                    vec![span(&key, style), span("  ", style)],
                    RowBg::None,
                    0,
                ));
            } else {
                option_rows.extend(wrapped);
            }
        }
        if choices.is_empty() {
            option_rows.push(TranscriptRow::from_spans(
                vec![span(NO_OPTION, SpanStyle::dim())],
                RowBg::None,
                0,
            ));
        }

        // The hints of the footer.
        let mut hints = Vec::new();
        let mut hint = |id: &str, verb: &str, context: Context| {
            if let Some(key) = self.dialog_key(context, id) {
                hints.push(Hint {
                    key,
                    verb: verb.to_owned(),
                });
            }
        };
        if full {
            hint("app.interrupt", "back", Context::Dialog);
        } else {
            hint("list.accept", "answer", Context::Dialog);
            hint("permission.full_view", "full request", Context::Dialog);
            hint("app.interrupt", "interrupt", Context::Dialog);
        }
        let full_key = self
            .dialog_key(Context::Dialog, "permission.full_view")
            .unwrap_or_default();

        // The budget of the rows under the title row. The last row is empty.
        let inside = self.band_room(full).saturating_sub(2);
        let blanks = usize::from(!head.is_empty() && !body.is_empty())
            + usize::from(!head.is_empty() || !body.is_empty());
        let option_room = inside.saturating_sub(head.len().min(1)).max(1);
        let option_shown = option_rows.len().min(option_room);
        let mut left = inside.saturating_sub(head.len() + blanks + option_shown);
        // A short screen gives up the empty rows and the head, in this order.
        let mut use_blanks = true;
        if inside < head.len() + blanks + option_shown + usize::from(!body.is_empty()) {
            use_blanks = false;
            left = inside.saturating_sub(head.len() + option_shown);
            if left == 0 && !body.is_empty() {
                let keep = inside.saturating_sub(option_shown + 1);
                head.truncate(keep);
                left = inside.saturating_sub(head.len() + option_shown);
            }
        }

        let has_body = !body.is_empty();
        let mut out = head;
        let mut max_scroll = 0;
        let mut viewport = 0;
        if use_blanks && !out.is_empty() {
            out.push(TranscriptRow::empty());
        }
        if full {
            viewport = left.max(usize::from(!body.is_empty()));
            max_scroll = body.len().saturating_sub(viewport);
            let start = self.permission.scroll.min(max_scroll);
            let before = out.len();
            out.extend(body.into_iter().skip(start).take(viewport));
            // The options stay at the bottom of the band.
            while out.len() < before + viewport {
                out.push(TranscriptRow::empty());
            }
        } else if !body.is_empty() {
            let budget = left.min(screen_rows / 2).max(1);
            if body.len() <= budget {
                out.extend(body);
            } else {
                let shown = budget - 1;
                let hidden = body.len() - shown;
                out.extend(body.into_iter().take(shown));
                let ellipsis = if ascii { "..." } else { "…" };
                let mut text = format!("{ellipsis} +{hidden} lines");
                if !full_key.is_empty() {
                    text = format!("{text}{sep}{full_key} full request");
                }
                out.push(TranscriptRow::from_spans(
                    vec![span(&text, SpanStyle::dim())],
                    RowBg::None,
                    0,
                ));
            }
        }
        if use_blanks && has_body {
            out.push(TranscriptRow::empty());
        }
        // The window of the option rows keeps the selected option in view.
        let start = match firsts.get(self.permission.selected) {
            Some(&(first, count)) => {
                let end = first + count;
                if end > option_shown {
                    (end - option_shown).min(first)
                } else {
                    0
                }
            }
            None => 0,
        };
        let base = out.len();
        out.extend(option_rows.into_iter().skip(start).take(option_shown));
        let options: Vec<Option<(usize, usize)>> = if choices.is_empty() {
            Vec::new()
        } else {
            firsts
                .iter()
                .map(|&(first, count)| {
                    // The rows of the option that the window shows.
                    let from = first.max(start);
                    let to = (first + count).min(start + option_shown);
                    (from < to).then(|| (base + from - start, to - from))
                })
                .collect()
        };
        let shift =
            |row: usize| (row >= start && row - start < option_shown).then(|| base + row - start);
        let attention = key_rows
            .iter()
            .filter_map(|&row| shift(row))
            .map(|row| (row, 0, false))
            .collect();
        let planes = selected_rows.iter().filter_map(|&row| shift(row)).collect();
        Some(PermissionLayout {
            rows: out,
            full,
            max_scroll,
            viewport,
            options,
            caret: None,
            title: first_title,
            fact: Some(fact),
            icon: Icon::Permission,
            hints,
            attention,
            planes,
            marks: Vec::new(),
        })
    }

    /// Run a key action in the dialog. Return `false` for an action that the
    /// dialog does not own: the `global` actions then run as usual.
    pub(crate) fn run_permission(&mut self, id: &str, now: Instant) -> bool {
        if self.focus() != Focus::Dialog(Dialog::Permission) {
            return false;
        }
        let Some((Some(session), request)) = self.shown_request() else {
            return false;
        };
        let RequestKind::Permission { options, .. } = &request.kind else {
            return false;
        };
        match id {
            "list.up" => {
                self.permission.selected = self.permission.selected.saturating_sub(1);
            }
            "list.down" => {
                let last = options.len().saturating_sub(1);
                self.permission.selected = (self.permission.selected + 1).min(last);
            }
            "list.accept" => {
                if self.permission_guard_over(now) {
                    self.answer_permission(&session, &request, self.permission.selected);
                }
            }
            "permission.full_view" => {
                self.permission.full = !self.permission.full;
                self.permission.scroll = 0;
            }
            "app.interrupt" => {
                if self.permission.full {
                    self.permission.full = false;
                    self.permission.scroll = 0;
                } else {
                    self.interrupt_turn();
                }
            }
            id if id.starts_with("permission.option_") => {
                let number = id["permission.option_".len()..]
                    .parse::<usize>()
                    .unwrap_or(0);
                if number >= 1 && self.permission_guard_over(now) {
                    self.answer_permission(&session, &request, number - 1);
                }
            }
            id if id.starts_with("permission.") => {
                let wanted = options.iter().position(|option| {
                    kind_action(&option.kind) == Some(id)
                        && options.iter().filter(|o| o.kind == option.kind).count() == 1
                });
                if let Some(index) = wanted
                    && self.permission_guard_over(now)
                {
                    self.answer_permission(&session, &request, index);
                }
            }
            _ => return false,
        }
        true
    }

    /// A click on the option `index` of the dialog: select it and answer with
    /// it. The key guard of the dialog also applies to a click.
    pub(crate) fn click_permission_option(&mut self, index: usize, now: Instant) {
        if self.focus() != Focus::Dialog(Dialog::Permission) || !self.permission_guard_over(now) {
            return;
        }
        let Some((Some(session), request)) = self.shown_request() else {
            return;
        };
        self.permission.selected = index;
        self.answer_permission(&session, &request, index);
    }

    /// Answer `request` with the option at `index`. An index with no option
    /// has no effect.
    pub(crate) fn answer_permission(
        &mut self,
        session: &SessionId,
        request: &PendingRequest,
        index: usize,
    ) {
        let RequestKind::Permission { options, .. } = &request.kind else {
            return;
        };
        let Some(option) = options.get(index) else {
            return;
        };
        let outcome = PermissionOutcome::Selected {
            name: crate::safety::clean_single_line(&option.name, TextPlace::Plain),
            kind: option.kind.clone(),
        };
        let now = self.clock();
        if let Some(target) = self.sessions.get_mut(session) {
            target.answer_request(&request.id, outcome, now);
        }
        self.commands.push(ModelCommand::AnswerPermission {
            request: request.id.clone(),
            option: Some(option.id.clone()),
        });
    }

    /// Scroll the subject of the full view with a `view.*` action. Return
    /// `false` when the action is not a scroll of the full view.
    pub(crate) fn scroll_permission(&mut self, id: &str) -> bool {
        if !self.permission_full() {
            return false;
        }
        let Some(layout) = self.permission_layout() else {
            return false;
        };
        let max = layout.max_scroll;
        let page = (layout.viewport / 2).max(1);
        let now = self.permission.scroll.min(max);
        self.permission.scroll = match id {
            "view.down" => (now + 1).min(max),
            "view.up" => now.saturating_sub(1),
            "view.half_down" => (now + page).min(max),
            "view.half_up" => now.saturating_sub(page),
            "view.top" => 0,
            "view.bottom" => max,
            _ => return false,
        };
        true
    }

    /// The `view.*` action that `key` has in the viewer context, when the full
    /// view shows and the `dialog` context does not bind the key.
    pub(crate) fn full_view_scroll_action(&self, key: Key) -> Option<&'static str> {
        const SCROLLS: [&str; 6] = [
            "view.down",
            "view.up",
            "view.half_down",
            "view.half_up",
            "view.top",
            "view.bottom",
        ];
        if !self.permission_full() || self.focus() != Focus::Dialog(Dialog::Permission) {
            return None;
        }
        if self.keymap.action_in(Context::Dialog, key).is_some() {
            return None;
        }
        self.keymap
            .action_in(Context::Viewer, key)
            .map(|action| action.id)
            .filter(|id| SCROLLS.contains(id))
    }
}

fn span(text: &str, style: SpanStyle) -> TranscriptSpan {
    TranscriptSpan::new(text, style)
}
