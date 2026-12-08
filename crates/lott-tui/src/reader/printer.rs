//! The printer of the screen reader mode: it reads the state and gives the
//! lines that the terminal did not receive yet.
//!
//! The printer does not change the state. It keeps only the memory of what
//! it printed, as the painter of the full screen UI keeps its last frame.

use std::collections::{HashMap, HashSet};

use lott_core::model::{
    CompactionStatus, Item, Message, MessageKind, NoteKind, Plan, PlanId, ReportedState, RequestId,
    Session, SessionId, SessionMark, SessionMessage, Severity, ShellState, StopReason, ToolStatus,
};
use lott_core::reader::{
    MENU_HINT, MENU_PAGE, Menu, NO_MATCH, OUTPUT_LINES, dash, message_source, plain_blocks,
    plan_lines, separator, spoken_duration, tool_output,
};
use lott_core::safety::DisplayOptions;
use lott_core::session_list::session_title;
use lott_core::settings::Thoughts;
use lott_core::{Connection, State};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The text of `/full` when no output was cut.
const NOTHING_TO_PRINT: &str = "Nothing to print.";

/// What the printer printed of one item.
#[derive(Clone, Debug, Default)]
struct ItemSeen {
    /// The label line of the item.
    label: bool,
    /// The count of the printed blocks of a message.
    blocks: usize,
    /// The item printed all that it prints.
    done: bool,
    /// The last printed state: the status of a tool call, the mark of a
    /// subagent, or the status of a compaction.
    state: Option<String>,
}

/// What the printer printed of one session.
#[derive(Clone, Debug, Default)]
struct SessionSeen {
    items: Vec<ItemSeen>,
    /// A turn of the session runs.
    running: bool,
    /// The requests that wait for the user.
    requests: HashSet<RequestId>,
    /// The plans at the start of the turn that runs.
    plans: Vec<(PlanId, Plan)>,
}

/// The state of the connection that the printer printed last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum ConnectionSeen {
    #[default]
    None,
    Connecting,
    Connected,
    Failed,
}

/// The printer of the screen reader mode, with the memory of the printed
/// lines.
#[derive(Debug, Default)]
pub struct Printer {
    started: bool,
    connection: ConnectionSeen,
    footer_count: u64,
    visible: Option<SessionId>,
    sessions: HashMap<SessionId, SessionSeen>,
    /// All lines of the last output that the printer cut.
    last_cut: Option<Vec<String>>,
    /// The permission request of the menu that the printer printed last.
    menu: Option<RequestId>,
    /// The printer printed `Starting session` and not its end.
    starting: bool,
    /// The printer printed the failure of the session setup.
    setup_failed: bool,
    /// The session that became visible and waits for its catch-up: its line,
    /// the count of its earlier items and its new items.
    catch_up: Option<SessionId>,
    /// The menu that the printer printed last.
    shown_menu: Option<Menu>,
    /// The field of a form that the printer asked last.
    shown_form: Option<(RequestId, usize, u64)>,
    /// The printer prints the transcript again: a prompt that the user typed
    /// prints too.
    again: bool,
}

impl Printer {
    /// The new lines of `state`, in order.
    pub fn lines(&mut self, state: &State) -> Vec<String> {
        let mut out = Vec::new();
        if !self.started {
            self.started = true;
            self.footer_count = state.footer_count();
            out.push(format!("lott {VERSION}"));
            for note in state.notes() {
                out.push(format!("Note (warning): {}", note.text));
            }
        }
        self.connection(state, &mut out);
        self.session_start(state, &mut out);
        self.sessions(state, &mut out);
        if state.footer_count() != self.footer_count {
            self.footer_count = state.footer_count();
            if let Some(message) = state.footer_message() {
                out.push(message.to_owned());
            }
        }
        out
    }

    /// The lines of `/full`: all lines of the last output that the printer
    /// cut.
    pub fn full_lines(&self) -> Vec<String> {
        self.last_cut
            .clone()
            .unwrap_or_else(|| vec![NOTHING_TO_PRINT.to_owned()])
    }

    /// One line at the start of the connection and the lines of its end.
    fn connection(&mut self, state: &State, out: &mut Vec<String>) {
        let seen = match state.connection() {
            Connection::Unselected => ConnectionSeen::None,
            Connection::Connecting => ConnectionSeen::Connecting,
            Connection::Connected { .. } => ConnectionSeen::Connected,
            Connection::Failed(_) => ConnectionSeen::Failed,
        };
        if seen == self.connection {
            return;
        }
        self.connection = seen;
        match state.connection() {
            Connection::Unselected => {}
            Connection::Connecting => match state.package_start_text() {
                Some(text) => out.push(text),
                None => out.push("Connecting".to_owned()),
            },
            Connection::Connected { name } => out.push(format!("Connected: {name}")),
            Connection::Failed(failure) => {
                out.push(failure.kind.to_string());
                out.extend(state.failure_hints());
                if !failure.error_output.is_empty() {
                    out.push("Agent error output:".to_owned());
                    out.extend(failure.error_output.iter().cloned());
                }
                out.push(String::new());
            }
        }
    }

    /// One line at the start of a session and one line at its end, as the
    /// start view of the full screen UI tells them.
    fn session_start(&mut self, state: &State, out: &mut Vec<String>) {
        let starting = state.visible().is_some_and(Session::is_starting);
        if starting && !self.starting {
            self.starting = true;
            out.push("Starting session".to_owned());
        } else if !starting && self.starting && state.visible().is_some() {
            self.starting = false;
            out.push("Session ready".to_owned());
        }
        if let Some(error) = state.setup_failure()
            && !self.setup_failed
        {
            self.setup_failed = true;
            self.starting = false;
            out.push("Session failed".to_owned());
            out.push(error.to_owned());
        }
    }

    fn sessions(&mut self, state: &State, out: &mut Vec<String>) {
        let options = display_options(state);
        // The session on the screen: the visible session or its child view.
        let visible = state.on_screen().map(|session| session.id.clone());
        let root = state.visible().map(|session| session.id.clone());
        if visible != self.visible {
            // A session that starts gets its ID from the agent: that is no
            // change of the visible session.
            let switched = self
                .visible
                .as_ref()
                .is_some_and(|before| state.sessions().get(before).is_some());
            self.visible.clone_from(&visible);
            if switched {
                self.catch_up.clone_from(&visible);
            }
        }
        // A live session that is not the visible session prints only its news.
        for session in state.sessions().live() {
            if Some(&session.id) == root.as_ref() {
                continue;
            }
            let seen = self.sessions.entry(session.id.clone()).or_default();
            let running = session.reported != ReportedState::Idle;
            let requests: HashSet<RequestId> =
                session.requests.iter().map(|r| r.id.clone()).collect();
            let title = session_title(session, options);
            if requests.iter().any(|id| !seen.requests.contains(id)) {
                out.push(format!("Session {title} needs you."));
            }
            if seen.running && !running {
                out.push(format!("Session {title} is done."));
            }
            seen.running = running;
            seen.requests = requests;
        }
        if let Some(session) = state.on_screen() {
            if self.catch_up.as_ref() == Some(&session.id) {
                // A stored session prints after its replay.
                if session.is_loading() || session.is_starting() {
                    return;
                }
                self.catch_up = None;
                out.push(format!("Session {}.", session_title(session, options)));
                self.earlier_items(session, out);
            }
            self.visible_session(state, session, out);
        }
        self.permission(state, out);
        self.menu(state, out);
        self.form(state, out);
    }

    /// A menu, each time that its choices, its page or its filter change.
    fn menu(&mut self, state: &State, out: &mut Vec<String>) {
        let menu = state.reader_menu();
        if menu == self.shown_menu {
            return;
        }
        self.shown_menu.clone_from(&menu);
        let Some(menu) = menu else {
            return;
        };
        out.extend(menu.lines.iter().cloned());
        if menu.choices.is_empty() && !menu.filter.is_empty() {
            out.push(NO_MATCH.to_owned());
        }
        let end = (menu.first + MENU_PAGE).min(menu.choices.len());
        for (index, choice) in menu.choices[menu.first..end].iter().enumerate() {
            out.push(format!("{}. {choice}", menu.first + index + 1));
        }
        if end < menu.choices.len() {
            out.push(format!(
                "{} more. Press Enter for more.",
                menu.choices.len() - end
            ));
        }
        out.push(MENU_HINT.to_owned());
        out.push(String::new());
    }

    /// The field that a form asks, each time that it asks.
    fn form(&mut self, state: &State, out: &mut Vec<String>) {
        let prompt = state.reader_form();
        let key = prompt.as_ref().map(|p| (p.id.clone(), p.field, p.asks));
        if key == self.shown_form {
            return;
        }
        let first = self
            .shown_form
            .as_ref()
            .is_none_or(|(id, _, _)| prompt.as_ref().is_none_or(|p| p.id != *id));
        self.shown_form = key;
        let Some(prompt) = prompt else {
            return;
        };
        if first {
            out.extend(prompt.heading);
        }
        out.push(prompt.label);
        out.extend(prompt.description);
        if prompt.required {
            out.push("(required)".to_owned());
        }
        if let Some(default) = prompt.default {
            out.push(format!("Default: {default}"));
        }
        for (index, choice) in prompt.choices.iter().enumerate() {
            out.push(format!("{}. {choice}", index + 1));
        }
        if prompt.multi {
            out.push("Enter one or more numbers, with spaces between them.".to_owned());
        }
    }

    /// The lines of `/diff`: the path line of each diff, then its `+` and
    /// `-` lines under the limit of the long output. `/full` prints all lines
    /// of the last diff that the printer cut.
    pub fn diff_lines(&mut self, diffs: Vec<(String, Vec<String>)>) -> Vec<String> {
        let mut out = Vec::new();
        for (path, lines) in diffs {
            out.push(path);
            self.cut(lines, &mut out);
        }
        out
    }

    /// The lines of `/transcript`: each item of the session on the screen
    /// again, with its label.
    pub fn transcript_lines(&mut self, state: &State) -> Vec<String> {
        let mut out = Vec::new();
        let Some(session) = state.on_screen() else {
            return out;
        };
        self.again = true;
        for item in session.timeline.items() {
            let mut seen = ItemSeen::default();
            self.item(state, session, item, true, &mut seen, &mut out);
        }
        self.again = false;
        out
    }

    /// The lines of `/find <text>`: each line of the transcript that has the
    /// text, with no case, or `No match.`.
    pub fn find_lines(&mut self, state: &State, text: &str) -> Vec<String> {
        let wanted = text.to_lowercase();
        let found: Vec<String> = if wanted.is_empty() {
            Vec::new()
        } else {
            self.transcript_lines(state)
                .into_iter()
                .filter(|line| line.to_lowercase().contains(&wanted))
                .collect()
        };
        if found.is_empty() {
            vec![NO_MATCH.to_owned()]
        } else {
            found
        }
    }

    /// The menu of a permission request, one time when it shows.
    fn permission(&mut self, state: &State, out: &mut Vec<String>) {
        let menu = state.reader_permission();
        let id = menu.as_ref().map(|menu| menu.id.clone());
        if id == self.menu {
            return;
        }
        self.menu = id;
        let Some(menu) = menu else {
            return;
        };
        if let Some((place, count)) = menu.position {
            out.push(format!("Request {place} of {count}"));
        }
        out.push(menu.title);
        out.extend(menu.text);
        for (path, lines) in menu.diffs {
            out.push(path);
            self.cut(lines, out);
        }
        for (index, option) in menu.options.iter().enumerate() {
            out.push(format!("{}. {option}", index + 1));
        }
        out.push(MENU_HINT.to_owned());
        out.push(String::new());
    }

    /// The count line of the items before the last user message that the
    /// printer did not print. The visible session prints the other items.
    fn earlier_items(&mut self, session: &Session, out: &mut Vec<String>) {
        let items = session.timeline.items();
        let start = items
            .iter()
            .rposition(|item| matches!(item, Item::Message(m) if m.kind == MessageKind::User))
            .unwrap_or(0);
        let seen = self.sessions.entry(session.id.clone()).or_default();
        seen.items.resize(items.len(), ItemSeen::default());
        let earlier = seen.items[..start].iter().filter(|item| !item.done).count();
        for item in &mut seen.items[..start] {
            item.done = true;
        }
        if earlier > 0 {
            out.push(format!("{earlier} earlier items. /transcript prints all."));
        }
    }

    fn visible_session(&mut self, state: &State, session: &Session, out: &mut Vec<String>) {
        let mut seen = self.sessions.remove(&session.id).unwrap_or_default();
        let items = session.timeline.items();
        seen.items.resize(items.len(), ItemSeen::default());
        let running = session.reported != ReportedState::Idle;
        let started = !seen.running && running;
        // The items of the turn come before its status line. A new user
        // message comes before `Working.` too.
        for (place, item) in items.iter().enumerate() {
            let complete = place + 1 < items.len() || !running;
            let mut item_seen = std::mem::take(&mut seen.items[place]);
            self.item(state, session, item, complete, &mut item_seen, out);
            seen.items[place] = item_seen;
        }
        if started {
            seen.plans.clone_from(&session.plans);
            out.push("Working.".to_owned());
        }
        if seen.running && !running {
            // Each plan that changed in the turn prints at its end.
            for (id, plan) in &session.plans {
                if seen
                    .plans
                    .iter()
                    .any(|(old, before)| old == id && before == plan)
                {
                    continue;
                }
                out.push("Plan:".to_owned());
                out.extend(plan_lines(plan, state.settings().ui.ascii));
                out.push(String::new());
            }
            let reason = session
                .last_turn
                .as_ref()
                .and_then(|t| t.stop_reason.as_ref());
            if matches!(reason, None | Some(StopReason::EndTurn)) {
                let elapsed = session.last_turn_elapsed.unwrap_or_default();
                out.push(format!("Done in {}.", spoken_duration(elapsed)));
            }
        }
        seen.running = running;
        let requests: HashSet<RequestId> = session.requests.iter().map(|r| r.id.clone()).collect();
        if requests.iter().any(|id| !seen.requests.contains(id)) {
            out.push("Waiting for you.".to_owned());
        }
        seen.requests = requests;
        self.sessions.insert(session.id.clone(), seen);
    }

    /// The lines of one item that the terminal did not receive yet.
    fn item(
        &mut self,
        state: &State,
        session: &Session,
        item: &Item,
        complete: bool,
        seen: &mut ItemSeen,
        out: &mut Vec<String>,
    ) {
        if seen.done {
            return;
        }
        let ascii = state.settings().ui.ascii;
        match item {
            Item::Message(message) => {
                self.message(state, session, message, complete, seen, out);
            }
            Item::ToolCall(call) => {
                let status = match call.status {
                    ToolStatus::Completed => "completed",
                    ToolStatus::Failed => "failed",
                    ToolStatus::Cancelled => "cancelled",
                    ToolStatus::Stopped => "stopped",
                    ToolStatus::Pending | ToolStatus::InProgress | ToolStatus::Paused => return,
                };
                if seen.state.as_deref() == Some(status) {
                    return;
                }
                seen.state = Some(status.to_owned());
                out.push(format!("Tool: {}{}{status}", call.label(), dash(ascii)));
                if call.status == ToolStatus::Failed {
                    let output = tool_output(call, session);
                    self.cut(output, out);
                }
                out.push(String::new());
            }
            Item::Subagent(child) => {
                let summary = session.child_summaries.get(child);
                let mark = summary.map_or(SessionMark::Unknown, |s| s.mark);
                let word = match mark {
                    SessionMark::Working => "working",
                    SessionMark::NeedsUser => "needs the user",
                    SessionMark::Failed => "failed",
                    SessionMark::Idle | SessionMark::Unread => "idle",
                    SessionMark::Unknown => "state unknown",
                };
                if seen.state.as_deref() == Some(word) {
                    return;
                }
                seen.state = Some(word.to_owned());
                let title = summary
                    .and_then(|s| s.title.clone())
                    .or_else(|| state.sessions().get(child).and_then(|c| c.title.clone()))
                    .unwrap_or_else(|| child.0.clone());
                out.push(format!("Subagent {}: {word}", lott_core::safe_text(&title)));
                out.push(String::new());
            }
            Item::SessionMessage(message) if complete => {
                seen.done = true;
                let label = message_label(state, session, message);
                out.push(format!("{label}:"));
                let text = message_text(&message.content);
                for block in plain_blocks(&text, ascii) {
                    out.extend(block.lines);
                }
                out.push(String::new());
            }
            Item::SessionMessage(_) => {}
            Item::Compaction(compaction) => {
                let line = match &compaction.status {
                    CompactionStatus::InProgress | CompactionStatus::Unknown(_) => {
                        if seen.state.is_none() {
                            seen.state = Some("started".to_owned());
                            out.push("Compacting context".to_owned());
                            out.push(String::new());
                        }
                        return;
                    }
                    CompactionStatus::Completed => "Context compacted".to_owned(),
                    CompactionStatus::Failed => {
                        match compaction.error.as_deref().filter(|e| !e.is_empty()) {
                            Some(error) => format!("Compaction failed: {error}"),
                            None => "Compaction failed".to_owned(),
                        }
                    }
                    CompactionStatus::Cancelled => "Compaction cancelled".to_owned(),
                };
                seen.done = true;
                out.push(line);
                if compaction.status == CompactionStatus::Completed
                    && !compaction.summary.is_empty()
                {
                    out.push("Summary:".to_owned());
                    let text = message_text(&compaction.summary);
                    for block in plain_blocks(&text, ascii) {
                        out.extend(block.lines);
                    }
                }
                out.push(String::new());
            }
            Item::Notice(notice) => {
                seen.done = true;
                let severity = match notice.severity {
                    Severity::Warning => "warning",
                    Severity::Error => "error",
                    Severity::Info | Severity::Unknown(_) => "info",
                };
                out.push(format!("Notice ({severity}): {}", notice.title));
                if let Some(description) = &notice.description {
                    for block in plain_blocks(description, ascii) {
                        out.extend(block.lines);
                    }
                }
                out.push(String::new());
            }
            Item::ShellCommand(command) => {
                let state_text = match &command.state {
                    ShellState::Running => return,
                    ShellState::Exited(code) => format!("exit {code}"),
                    _ => command.state_text(ascii).unwrap_or_default(),
                };
                seen.done = true;
                out.push(format!(
                    "Shell: {}{}{state_text}",
                    command.first_line(),
                    dash(ascii)
                ));
                let output = command
                    .output
                    .lines()
                    .iter()
                    .map(|line| line.plain_text())
                    .collect();
                self.cut(output, out);
                out.push(String::new());
            }
            Item::Note(note) => {
                seen.done = true;
                let word = match note.kind {
                    // The status line of the mode tells the end of a turn.
                    NoteKind::Summary => return,
                    NoteKind::Information | NoteKind::Question => "Note:",
                    NoteKind::Warning => "Note (warning):",
                    NoteKind::Error => "Note (error):",
                };
                out.push(format!("{word} {}", note.text));
                out.push(String::new());
            }
        }
    }

    /// A message: each paragraph when its end arrives, after one label line.
    fn message(
        &mut self,
        state: &State,
        session: &Session,
        message: &Message,
        complete: bool,
        seen: &mut ItemSeen,
        out: &mut Vec<String>,
    ) {
        let label = match message.kind {
            MessageKind::User => {
                // A prompt that the user typed is on the input line already.
                if !self.again
                    && message
                        .prompt
                        .is_some_and(|prompt| state.typed_prompt(prompt.id))
                {
                    seen.done = true;
                    return;
                }
                "You:"
            }
            MessageKind::Agent => "Agent:",
            MessageKind::Thought if session.thoughts() == Thoughts::Shown => "Thought:",
            MessageKind::Thought => {
                seen.done = complete;
                return;
            }
        };
        if message.kind != MessageKind::Agent && !complete {
            return;
        }
        let source = message_source(message, session);
        let blocks = plain_blocks(&source, state.settings().ui.ascii);
        for block in blocks.iter().skip(seen.blocks) {
            if !block.closed && !complete {
                break;
            }
            if !seen.label {
                seen.label = true;
                out.push(label.to_owned());
            }
            out.extend(block.lines.iter().cloned());
            seen.blocks += 1;
        }
        if complete {
            seen.done = true;
            if seen.label {
                out.push(String::new());
            }
        }
    }

    /// Print at most [`OUTPUT_LINES`] lines of `lines`, and keep all of them
    /// for `/full` after a cut.
    fn cut(&mut self, lines: Vec<String>, out: &mut Vec<String>) {
        if lines.len() <= OUTPUT_LINES {
            out.extend(lines);
            return;
        }
        out.extend(lines[..OUTPUT_LINES].iter().cloned());
        out.push(format!(
            "{} more lines. /full prints all.",
            lines.len() - OUTPUT_LINES
        ));
        self.last_cut = Some(lines);
    }
}

/// The label of a session message. With no sender, the sender part is
/// `From another session`.
fn message_label(state: &State, session: &Session, message: &SessionMessage) -> String {
    let separator = separator(state.settings().ui.ascii);
    let label = state
        .sessions()
        .message_label(&session.id, message)
        .replace(" \u{b7} ", separator);
    if message.sender.is_some() {
        return label;
    }
    match label.strip_prefix("To ") {
        Some(_) => format!("From another session{separator}{label}"),
        None => "From another session".to_owned(),
    }
}

/// The text of content blocks: each text block, one after the other.
fn message_text(blocks: &[lott_core::model::ContentBlock]) -> String {
    blocks
        .iter()
        .filter_map(|block| match block {
            lott_core::model::ContentBlock::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn display_options(state: &State) -> DisplayOptions {
    if state.settings().ui.ascii {
        DisplayOptions::ascii()
    } else {
        DisplayOptions::unicode()
    }
}
