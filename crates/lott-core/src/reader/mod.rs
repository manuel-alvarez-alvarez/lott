//! The screen reader mode of the capability `accessibility` (decision D21).
//!
//! The mode is a second front end. It reads the same [`State`] as the full
//! screen UI and runs the same actions. This module holds what the state does
//! different in the mode: the keys of the input line and the commands of the
//! mode. It also gives the plain text that the front end prints.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::action::{self, Action};
use crate::keymap::Dispatch;
use crate::model::{
    Diff, EntryStatus, Item, ItemKey, Message, MessageKind, PatchDiff, Plan, RequestId,
    RequestKind, Session, ToolCall, ToolContent,
};
use crate::safety::DisplayOptions;
use crate::shell::{Dialog, Focus, Overlay};
use crate::transcript::{markdown, source};
use crate::{Context, Exit, Key, KeyCode, State, composer};

pub use crate::elicitation::{FormPrompt, REQUIRED};
pub use crate::transcript::markdown::PlainBlock;
pub use menu::{MENU_PAGE, Menu, MenuKind, NO_MATCH};
pub use views::{NO_CHANGES, NO_LOG, NO_PLAN, QUEUE_EMPTY};

mod menu;
mod views;

/// The text of an action that has no effect in the mode.
pub const NOT_AVAILABLE: &str = "Not available in the screen reader mode.";

/// The text of `/decline` and `/cancel` when no form is open.
pub const NO_FORM: &str = "No form is open.";

/// The text after the first `Ctrl+C` that arms the quit.
pub const QUIT_AGAIN: &str = "Press Ctrl+C again to quit.";

/// The text of `/commands` when the agent offers no command.
pub const NO_AGENT_COMMANDS: &str = "The agent has no commands.";

/// The longest output that the mode prints before a cut, in lines. It is the
/// diff limit of the full screen UI.
pub const OUTPUT_LINES: usize = 40;

/// The actions of the table of actions without effect.
pub const WITHOUT_EFFECT: [&str; 16] = [
    "app.redraw",
    "app.palette",
    "theme.pick",
    "transcript.detail_toggle",
    "transcript.scroll_up",
    "transcript.scroll_down",
    "transcript.top",
    "transcript.bottom",
    "plan.toggle",
    "prompt.submit",
    "prompt.newline",
    "prompt.stash",
    "prompt.history_search",
    "prompt.accept_suggestion",
    "prompt.expand_paste",
    "prompt.paste_image",
];

/// The commands of the mode that are not actions, with their descriptions.
const MODE_COMMANDS: [(&str, &str); 4] = [
    ("/commands", "List the commands of the agent"),
    ("/full", "Print all lines of the last output that lott cut"),
    ("/decline", "Decline the open form"),
    ("/cancel", "Cancel the open form"),
];

/// The last line of a menu.
pub const MENU_HINT: &str = "Select with a number, then Enter. 0 cancels.";

/// A permission request as the mode prints it: a menu of its options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionMenu {
    pub id: RequestId,
    /// The place of the request and the count of the open requests, when
    /// more than one request is open.
    pub position: Option<(usize, usize)>,
    pub title: String,
    /// The text lines of the subject.
    pub text: Vec<String>,
    /// Each diff of the subject: its path line and its `+` and `-` lines.
    pub diffs: Vec<(String, Vec<String>)>,
    /// The names of the options, in the order of the agent.
    pub options: Vec<String>,
}

/// What the input line asks the front end to print.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReaderRequest {
    /// Print these lines.
    Lines(Vec<String>),
    /// Print all lines of the last output that the front end cut.
    Full,
    /// Print each item of the session on the screen again, with its label.
    Transcript,
    /// Print each line of the transcript that has this text.
    Find(String),
    /// Print each diff: its path line, then its `+` and `-` lines under the
    /// limit of the long output.
    Diffs(Vec<(String, Vec<String>)>),
}

/// The blocks of the Markdown `raw` as plain text.
pub fn plain_blocks(raw: &str, ascii: bool) -> Vec<PlainBlock> {
    let display = if ascii {
        DisplayOptions::ascii()
    } else {
        DisplayOptions::unicode()
    };
    markdown::plain_blocks(raw, display)
}

/// The source text of a message: the Markdown text of an agent message or a
/// thought, and the text and the chips of a user message.
pub fn message_source(message: &Message, session: &Session) -> String {
    let text = match message.kind {
        MessageKind::User => source::user_source(message, session.cwd.as_deref()),
        MessageKind::Agent | MessageKind::Thought => source::blocks_source(&message.content),
    };
    source::sanitize(&text)
}

/// The output of a tool call as plain lines.
pub fn tool_output(call: &ToolCall, session: &Session) -> Vec<String> {
    source::output_text(call, session)
}

/// The lines of a plan after its `Plan:` line: one line for each entry of an
/// items plan, the plain text of a Markdown plan, or one line for a plan of
/// an unknown kind.
pub fn plan_lines(plan: &Plan, ascii: bool) -> Vec<String> {
    match plan {
        Plan::Items(entries) => entries
            .iter()
            .map(|entry| {
                let mark = match entry.status {
                    EntryStatus::InProgress => "[>]",
                    EntryStatus::Completed => "[x]",
                    EntryStatus::Cancelled => "[-]",
                    EntryStatus::Pending | EntryStatus::Unknown(_) => "[ ]",
                };
                format!("{mark} {}", crate::safe_text(&entry.content))
            })
            .collect(),
        Plan::Markdown { content, .. } => plain_blocks(content, ascii)
            .into_iter()
            .flat_map(|block| block.lines)
            .collect(),
        Plan::Unknown { type_name } => vec![format!(
            "Plan of type {} is not shown",
            crate::safe_text(type_name)
        )],
    }
}

/// The separator `·` of the text of `lott`, or its ASCII form.
pub fn separator(ascii: bool) -> &'static str {
    if ascii { " - " } else { " \u{b7} " }
}

/// The dash `—` of the text of `lott`, or its ASCII form.
pub fn dash(ascii: bool) -> &'static str {
    if ascii { " - " } else { " \u{2014} " }
}

/// A time in words: `<s> seconds` under one minute, and `<m> minutes <s>
/// seconds` from one minute. One unit has no `s`.
pub fn spoken_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    let unit = |count: u64, name: &str| {
        if count == 1 {
            format!("1 {name}")
        } else {
            format!("{count} {name}s")
        }
    };
    if total < 60 {
        unit(total, "second")
    } else {
        format!(
            "{} {}",
            unit(total / 60, "minute"),
            unit(total % 60, "second")
        )
    }
}

/// The diffs of a tool call: the path line, then a `-` line for each old
/// line and a `+` line for each new line. A v2 diff takes the path of its
/// path line of each file of its `git_patch` text, with the `+` and `-` lines
/// of that file.
fn diffs(call: &ToolCall, session: &Session) -> Vec<(String, Vec<String>)> {
    call.content
        .iter()
        .flat_map(|content| match content {
            ToolContent::Diff(diff) => vec![text_diff(diff, session)],
            ToolContent::Patch(diff) => patch_diff(diff, session),
            _ => Vec::new(),
        })
        .collect()
}

fn text_diff(diff: &Diff, session: &Session) -> (String, Vec<String>) {
    let path = crate::transcript::diff::display_path(&diff.path, session.cwd.as_deref());
    let old = diff.old_text.as_deref().unwrap_or_default();
    let lines = similar::TextDiff::from_lines(old, diff.new_text.as_str())
        .iter_all_changes()
        .filter_map(|change| {
            let sign = match change.tag() {
                similar::ChangeTag::Delete => '-',
                similar::ChangeTag::Insert => '+',
                similar::ChangeTag::Equal => return None,
            };
            let text = source::sanitize(change.value().trim_end_matches('\n'));
            Some(format!("{sign}{text}"))
        })
        .collect();
    (crate::safe_text(&path), lines)
}

/// The path lines and the changed lines of a v2 diff. With a `git_patch`
/// text, each file of the patch gives one entry. Else each change gives a
/// path line with no lines.
fn patch_diff(diff: &PatchDiff, session: &Session) -> Vec<(String, Vec<String>)> {
    let shown = |path: &Path| {
        let path = crate::transcript::diff::display_path(path, session.cwd.as_deref());
        crate::safe_text(&path)
    };
    let patch = diff
        .patch
        .as_ref()
        .filter(|patch| patch.format == "git_patch");
    let Some(patch) = patch else {
        return diff
            .changes
            .iter()
            .map(|change| (shown(&change.path), Vec::new()))
            .collect();
    };
    patch_files(&patch.text)
        .into_iter()
        .map(|(name, lines)| {
            let path = change_path(diff, &name).unwrap_or_else(|| PathBuf::from(&name));
            let lines = lines.iter().map(|line| source::sanitize(line)).collect();
            (shown(&path), lines)
        })
        .collect()
}

/// The path of the change that the patch file `name` names. A patch can
/// name a file with the prefix `a/` or `b/`, and relative to the directory.
fn change_path(diff: &PatchDiff, name: &str) -> Option<PathBuf> {
    let bare = name
        .strip_prefix("a/")
        .or_else(|| name.strip_prefix("b/"))
        .unwrap_or(name);
    [name, bare].into_iter().find_map(|candidate| {
        diff.changes
            .iter()
            .find(|change| change.path.ends_with(candidate))
            .map(|change| change.path.clone())
    })
}

/// The files of a unified patch: the name of each file and its `+` and `-`
/// lines. Outside a hunk, a line is a header. In a hunk, the line counts of
/// the `@@` line tell where the hunk ends, so a changed line that starts
/// with `---` or `+++` stays a changed line.
fn patch_files(text: &str) -> Vec<(String, Vec<String>)> {
    let mut files: Vec<(String, Vec<String>)> = Vec::new();
    let (mut old, mut new) = (0usize, 0usize);
    let mut removed: Option<String> = None;
    for line in text.lines() {
        if old > 0 || new > 0 {
            match line.chars().next() {
                Some('-') => old = old.saturating_sub(1),
                Some('+') => new = new.saturating_sub(1),
                // A note such as `\ No newline at end of file`.
                Some('\\') => continue,
                _ => {
                    old = old.saturating_sub(1);
                    new = new.saturating_sub(1);
                    continue;
                }
            }
            if let Some((_, lines)) = files.last_mut() {
                lines.push(line.to_owned());
            }
        } else if let Some(name) = line.strip_prefix("--- ") {
            removed = Some(file_name(name));
        } else if let Some(name) = line.strip_prefix("+++ ") {
            let mut name = file_name(name);
            if name == "/dev/null" {
                name = removed.take().unwrap_or(name);
            }
            files.push((name, Vec::new()));
        } else if let Some((from, to)) = hunk_counts(line) {
            (old, new) = (from, to);
        }
    }
    files
}

/// The name of a file in a `---` or `+++` line, without a time stamp.
fn file_name(text: &str) -> String {
    text.split('\t')
        .next()
        .unwrap_or(text)
        .trim_end()
        .to_owned()
}

/// The old and the new line counts of a `@@ -a,b +c,d @@` line. An absent
/// count is 1.
fn hunk_counts(line: &str) -> Option<(usize, usize)> {
    let mut parts = line.strip_prefix("@@ ")?.split_whitespace();
    let count = |range: &str| -> Option<usize> {
        match range.split_once(',') {
            Some((_, count)) => count.parse().ok(),
            None => range.parse::<usize>().ok().map(|_| 1),
        }
    };
    let old = count(parts.next()?.strip_prefix('-')?)?;
    let new = count(parts.next()?.strip_prefix('+')?)?;
    Some((old, new))
}

impl State {
    /// Whether the run uses the screen reader mode.
    pub fn screen_reader(&self) -> bool {
        self.settings.ui.screen_reader
    }

    /// The permission request that waits for an answer, as a menu. A
    /// question is not a permission request.
    pub fn reader_permission(&self) -> Option<PermissionMenu> {
        if self.focus() != Focus::Dialog(Dialog::Permission) {
            return None;
        }
        let (Some(session_id), request) = self.shown_request()? else {
            return None;
        };
        let RequestKind::Permission {
            tool_call,
            options,
            details,
        } = &request.kind
        else {
            return None;
        };
        let session = self.sessions.get(&session_id)?;
        let call = tool_call.as_ref().and_then(|id| {
            match session.timeline.get(&ItemKey::ToolCall(id.clone()))? {
                Item::ToolCall(call) => Some(call),
                _ => None,
            }
        });
        let title = details
            .as_ref()
            .map(|details| details.title.clone())
            .or_else(|| call.map(|call| call.label().to_owned()))
            .unwrap_or_else(|| "Permission request".to_owned());
        let mut text = Vec::new();
        if let Some(details) = details {
            if let Some((command, _)) = &details.command {
                text.push(crate::safe_text(command));
            }
            if let Some(description) = &details.description {
                for block in plain_blocks(description, self.settings.ui.ascii) {
                    text.extend(block.lines);
                }
            }
        }
        let queue = self.permission_queue();
        let position = (queue.len() > 1)
            .then(|| queue.iter().position(|(_, r)| r.id == request.id))
            .flatten()
            .map(|place| (place + 1, queue.len()));
        Some(PermissionMenu {
            id: request.id.clone(),
            position,
            title: crate::safe_text(&title),
            text,
            diffs: call.map(|call| diffs(call, session)).unwrap_or_default(),
            options: options
                .iter()
                .map(|option| crate::safe_text(&option.name))
                .collect(),
        })
    }

    /// The input line while a permission menu waits: a number answers it, a
    /// slash command runs, and a different text is no prompt.
    fn reader_menu_answer(&mut self, menu: &PermissionMenu, text: &str, now: Instant) {
        let count = menu.options.len();
        let trimmed = text.trim();
        if self.reader_menu_slash(trimmed, now) {
            return;
        }
        self.composer_mut().clear();
        match trimmed.parse::<usize>() {
            Ok(0) => self.interrupt_turn(),
            Ok(number) if number <= count => {
                if let Some((Some(session), request)) = self.shown_request() {
                    self.answer_permission(&session, &request, number - 1);
                }
            }
            _ => self.say(format!("Enter a number from 0 to {count}.")),
        }
    }

    /// Take the requests of the input line for the front end.
    pub fn take_reader_requests(&mut self) -> Vec<ReaderRequest> {
        std::mem::take(&mut self.reader_requests)
    }

    /// A key of the input line. The key map of the full screen UI is off:
    /// only the keys of the input line and the quit keys have an effect.
    pub(crate) fn reader_key(&mut self, key: Key, now: Instant) {
        let plain = !key.modifiers.ctrl && !key.modifiers.alt;
        match key.code {
            KeyCode::Char(_) | KeyCode::Space if plain => {
                if let Some(c) = key.text() {
                    self.reader_insert(c);
                }
            }
            KeyCode::Backspace if plain => {
                self.edit_composer(|draft, _| draft.delete_back());
            }
            KeyCode::Left if plain => self.edit_composer(|draft, _| draft.char_left()),
            KeyCode::Right if plain => self.edit_composer(|draft, _| draft.char_right()),
            KeyCode::Home if plain => self.edit_composer(|draft, _| draft.line_start()),
            KeyCode::End if plain => self.edit_composer(|draft, _| draft.line_end()),
            // A wide line keeps the cursor on its row, so the keys read the history.
            KeyCode::Up if plain => self.up(usize::from(u16::MAX)),
            KeyCode::Down if plain => self.down(usize::from(u16::MAX)),
            KeyCode::Enter if plain => self.reader_enter(now),
            _ => match self.keymap.dispatch(Context::Composer, key) {
                Dispatch::Action(action) if action.id == action::CANCEL_OR_QUIT => {
                    self.reader_cancel_or_quit(now);
                }
                Dispatch::Action(action) if action.id == "edit.delete_forward_or_quit" => {
                    self.quit_armed = None;
                    if self.composer().is_empty() {
                        self.end(Exit::Quit);
                    } else {
                        self.edit_composer(|draft, _| draft.delete_forward());
                    }
                }
                _ => {}
            },
        }
    }

    fn reader_insert(&mut self, c: char) {
        self.quit_armed = None;
        self.edit_composer(|draft, _| draft.insert_char(c));
    }

    /// A paste: each line break continues the input, and nothing sends.
    pub(crate) fn reader_paste(&mut self, text: &str) {
        self.quit_armed = None;
        self.edit_composer(|draft, _| draft.paste(text, u32::MAX, u32::MAX));
    }

    /// `Enter`: continue the input after a `\`, or send the input.
    fn reader_enter(&mut self, now: Instant) {
        self.quit_armed = None;
        if self.edit_composer(|draft, _| draft.continue_backslash()) {
            return;
        }
        let text = self.composer().entry_text();
        if let Some(menu) = self.reader_permission() {
            self.reader_menu_answer(&menu, &text, now);
            return;
        }
        if self.reader_form().is_some() {
            self.reader_form_answer(&text, now);
            return;
        }
        if self.focus() == Focus::Dialog(Dialog::Rename) {
            self.reader_rename(&text, now);
            return;
        }
        if let Some(menu) = self.reader_menu() {
            self.reader_choose(&menu, &text, now);
            return;
        }
        if text.trim().is_empty() {
            return;
        }
        if let Some(rest) = text.strip_prefix('/')
            && self.reader_command(rest, now)
        {
            return;
        }
        if let Some(command) = text.strip_prefix('!')
            && self.settings.shell.enabled
            && self.visible().is_some()
        {
            let command = command.to_owned();
            self.edit_composer(|draft, _| draft.replace_text(&command));
            self.composer_mut().set_shell_mode(true);
            self.run_shell_draft(now);
            // A command that did not start leaves its text: the line stays plain.
            if self.composer().shell_mode() {
                self.composer_mut().set_shell_mode(false);
                self.edit_composer(|draft, _| draft.replace_text(&text));
            }
            return;
        }
        self.reader_mentions();
        self.submit(now);
    }

    /// Run the command of the mode or the action that `rest`, the text after
    /// the `/`, names. Return `false` for a different text.
    fn reader_command(&mut self, rest: &str, now: Instant) -> bool {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (name, argument) = (&rest[..end], rest[end..].trim().to_owned());
        let request = match name {
            "full" => Some(ReaderRequest::Full),
            "commands" => Some(ReaderRequest::Lines(self.reader_agent_commands())),
            "decline" | "cancel" => {
                let answer = if name == "decline" {
                    crate::agent::QuestionAnswer::Decline
                } else {
                    crate::agent::QuestionAnswer::Cancel
                };
                if self.reader_end_question(answer) {
                    self.composer_mut().clear();
                    return true;
                }
                Some(ReaderRequest::Lines(vec![NO_FORM.to_owned()]))
            }
            _ => None,
        };
        if let Some(request) = request {
            self.composer_mut().clear();
            self.reader_requests.push(request);
            return true;
        }
        let Some(action) = action::action(name).filter(|action| action.command) else {
            return false;
        };
        self.composer_mut().clear();
        if action.id == "prompt.send_now" && !argument.is_empty() {
            self.edit_composer(|draft, _| draft.replace_text(&argument));
            self.send_now(now);
        } else {
            self.run_with(action, &argument, now);
        }
        true
    }

    /// `Ctrl+C` in the mode: interrupt the `!` command, else clear the line,
    /// else interrupt the turn, else arm the quit. A second `Ctrl+C` in 2
    /// seconds quits.
    fn reader_cancel_or_quit(&mut self, now: Instant) {
        let armed = self.quit_armed.take();
        if armed.is_some_and(|armed| now.saturating_duration_since(armed) < crate::SECOND_CTRL_C) {
            self.end(Exit::Quit);
            return;
        }
        if let Some(id) = self.visible().and_then(|s| s.running_shell()).map(|c| c.id) {
            self.interrupt_shell(id);
            return;
        }
        if !self.composer().is_empty() {
            let (text, _) = composer::remove_invisible(&self.composer().entry_text());
            self.add_history(&text);
            self.composer_mut().clear();
            return;
        }
        let busy = self
            .visible()
            .is_some_and(|s| !s.is_starting() && s.activity() != crate::model::Activity::Idle);
        if busy {
            self.interrupt_turn();
            return;
        }
        self.quit_armed = Some(now);
        self.say(QUIT_AGAIN.to_owned());
    }

    /// The views that show: the overlay and the dialog.
    pub(crate) fn reader_views(&self) -> (Option<Overlay>, Option<Dialog>) {
        (self.views.overlay(), self.views.dialog())
    }

    /// The lines of `/status`: one line for each row of the status line
    /// table, then the footer messages under `Messages`.
    pub(crate) fn reader_status(&self) -> Vec<String> {
        const NOT_REPORTED: &str = "not reported";
        let session = self.on_screen();
        let option = |category: &str| {
            self.footer_option(category)
                .map_or_else(|| NOT_REPORTED.to_owned(), |(value, _)| value)
        };
        let title = session.map_or_else(
            || NOT_REPORTED.to_owned(),
            |s| crate::session_list::session_title(s, self.display_options()),
        );
        let context = session.and_then(|s| s.context).map_or_else(
            || NOT_REPORTED.to_owned(),
            |c| {
                let percent = (c.used * 100).checked_div(c.size).unwrap_or(0);
                format!("{} of {} tokens ({percent} %)", c.used, c.size)
            },
        );
        let cost = session.and_then(|s| s.cost.as_ref()).map_or_else(
            || NOT_REPORTED.to_owned(),
            |c| format!("{:.2} {}", c.amount, crate::safe_text(&c.currency)),
        );
        let queue = session.map_or(0, |s| s.queue.len());
        let entries: Vec<&crate::model::PlanEntry> = session
            .map(|s| {
                s.plans
                    .iter()
                    .filter_map(|(_, plan)| match plan {
                        crate::model::Plan::Items(entries) => Some(entries),
                        _ => None,
                    })
                    .flatten()
                    .collect()
            })
            .unwrap_or_default();
        let plan = if entries.is_empty() {
            NOT_REPORTED.to_owned()
        } else {
            let done = entries
                .iter()
                .filter(|e| e.status == crate::model::EntryStatus::Completed)
                .count();
            format!("{done} of {} entries completed", entries.len())
        };
        let mut lines = vec![
            format!("Agent: {}", self.agent_name()),
            format!("Session: {title}"),
            format!("Mode: {}", option("mode")),
            format!("Model: {}", option("model")),
            format!("Thought level: {}", option("thought_level")),
            format!("Context: {context}"),
            format!("Cost: {cost}"),
            format!("Queue: {queue} prompts"),
            format!("Plan: {plan}"),
            "Messages".to_owned(),
        ];
        let messages = self.footer_messages();
        if messages.is_empty() {
            lines.push("No messages".to_owned());
        }
        lines.extend(messages);
        lines
    }

    /// The lines of `/help`: each action with an effect in the mode, then the
    /// commands of the mode.
    pub(crate) fn reader_help(&self) -> Vec<String> {
        let agent = self.agent_commands();
        let mut lines: Vec<String> = action::actions()
            .iter()
            .filter(|action| action.command && !WITHOUT_EFFECT.contains(&action.id))
            .map(|action: &Action| {
                let name = crate::commands::client_name(action, agent)
                    .unwrap_or_else(|| format!("/{}", action.id));
                format!("{name} {}", action.description)
            })
            .collect();
        lines.extend(
            MODE_COMMANDS
                .iter()
                .map(|(name, description)| format!("{name} {description}")),
        );
        lines
    }

    /// The lines of `/commands`: each agent command of the visible session.
    fn reader_agent_commands(&self) -> Vec<String> {
        let commands = self.agent_commands();
        if commands.is_empty() {
            return vec![NO_AGENT_COMMANDS.to_owned()];
        }
        commands
            .iter()
            .map(|command| crate::safe_text(&format!("/{} {}", command.name, command.description)))
            .collect()
    }
}
