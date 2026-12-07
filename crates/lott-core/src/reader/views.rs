//! The views of the full screen UI as printed text, and the mentions of the
//! input line, in the screen reader mode.

use crate::State;
use crate::composer::Chip;
use crate::model::{Item, ToolStatus};

use super::{ReaderRequest, diffs, plan_lines};

/// The text of `/plan` with no plan.
pub const NO_PLAN: &str = "No plan.";
/// The text of `/diff` with no file change.
pub const NO_CHANGES: &str = "No changes.";
/// The text of `/queue` with no queued prompt.
pub const QUEUE_EMPTY: &str = "The queue is empty.";
/// The text of `/log` with no log file.
pub const NO_LOG: &str = "No log file. Start lott with --log <file>.";

impl State {
    /// An action that the mode prints in place of its view. Return `false`
    /// for each other action.
    pub(crate) fn reader_action(&mut self, id: &str, argument: &str) -> bool {
        let request = match id {
            "app.help" => ReaderRequest::Lines(self.reader_help()),
            "app.status" => ReaderRequest::Lines(self.reader_status()),
            "transcript.view" => ReaderRequest::Transcript,
            "transcript.find" => ReaderRequest::Find(argument.to_owned()),
            "plan.view" => ReaderRequest::Lines(self.reader_plans()),
            "diff.review" => self.reader_diffs(),
            "app.protocol_log" => ReaderRequest::Lines(vec![match &self.settings.log.file {
                Some(path) => crate::safe_text(&path.to_string_lossy()),
                None => NO_LOG.to_owned(),
            }]),
            "queue.open" if self.on_screen().is_none_or(|s| s.queue.is_empty()) => {
                ReaderRequest::Lines(vec![QUEUE_EMPTY.to_owned()])
            }
            _ => return false,
        };
        self.reader_requests.push(request);
        true
    }

    /// The lines of `/plan`: each plan of the session, or [`NO_PLAN`].
    fn reader_plans(&self) -> Vec<String> {
        let ascii = self.settings.ui.ascii;
        let mut lines = Vec::new();
        for (_, plan) in self
            .on_screen()
            .map(|s| s.plans.as_slice())
            .unwrap_or_default()
        {
            lines.push("Plan:".to_owned());
            lines.extend(plan_lines(plan, ascii));
        }
        if lines.is_empty() {
            lines.push(NO_PLAN.to_owned());
        }
        lines
    }

    /// The request of `/diff`: the file changes of the completed tool calls
    /// of the session, as the diff review builds them, or [`NO_CHANGES`]. The
    /// front end cuts each diff at the limit of the long output.
    fn reader_diffs(&self) -> ReaderRequest {
        let mut changes = Vec::new();
        if let Some(session) = self.on_screen() {
            for item in session.timeline.items() {
                if let Item::ToolCall(call) = item
                    && call.status == ToolStatus::Completed
                {
                    changes.extend(diffs(call, session));
                }
            }
        }
        if changes.is_empty() {
            ReaderRequest::Lines(vec![NO_CHANGES.to_owned()])
        } else {
            ReaderRequest::Diffs(changes)
        }
    }

    /// Make each word `@<path>` of the input a mention. At the submit, a
    /// mention that names no file stays text.
    pub(crate) fn reader_mentions(&mut self) {
        let text = self.composer().text().to_owned();
        let has_mention = text
            .split_whitespace()
            .any(|word| word.len() > 1 && word.starts_with('@'));
        if !has_mention || !self.composer().chips().is_empty() {
            return;
        }
        self.composer_mut().clear();
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let at = rest
                .char_indices()
                .find(|&(i, c)| c == '@' && (i == 0 || rest[..i].ends_with(char::is_whitespace)))
                .map(|(i, _)| i);
            let Some(at) = at else {
                self.edit_composer(|draft, _| draft.paste(rest, u32::MAX, u32::MAX));
                break;
            };
            let end = rest[at..]
                .find(char::is_whitespace)
                .map_or(rest.len(), |len| at + len);
            if at > 0 {
                let before = &rest[..at];
                self.edit_composer(|draft, _| draft.paste(before, u32::MAX, u32::MAX));
            }
            let word = &rest[at..end];
            if word.len() > 1 {
                self.insert_chip(Chip::mention(word));
            } else {
                self.edit_composer(|draft, _| draft.paste(word, u32::MAX, u32::MAX));
            }
            rest = &rest[end..];
        }
    }
}
