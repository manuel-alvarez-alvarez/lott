//! The questions of the agent: the form and the URL dialog, the checks at
//! submit, the key guard and the browser step.
//!
//! The `elicitation` capability owns the rules. The queue and the key guard
//! are those of the `permission` module.

mod checks;
mod host;
mod layout;
mod reader;

pub use reader::{FormPrompt, REQUIRED};

use std::time::Instant;

use crate::action::Context;
use crate::agent::{ModelCommand, QuestionAnswer};
use crate::model::{
    FieldKind, FormValue, Item, Note, NoteKind, PendingRequest, Question, QuestionMode, RequestId,
    RequestKind, SessionId,
};
use crate::shell::{Dialog, Focus};
use crate::{CopyRequest, Key, KeyCode, State};

use checks::FieldState;

/// The footer text for a question that the agent ended.
pub const WITHDRAWN: &str = "The agent withdrew the question";

/// The note for a question with a field that `lott` cannot show.
pub const CANNOT_SHOW: &str = "The agent asked a question that lott cannot show";

/// The note after the user accepted a URL question.
pub const BROWSER_WAIT: &str = "Waiting for the browser step";

/// The note after the agent completed a URL question.
pub const BROWSER_DONE: &str = "Browser step done";

/// The footer message of the copy of a URL.
pub const COPIED: &str = "Copied the URL";

/// The line that asks the user to open a URL by hand.
pub const OPEN_BY_HAND: &str = "Open it in your browser";

/// The result of the system opener, as the host reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenOutcome {
    /// The opener started and did not fail in 2 seconds.
    Started,
    /// The opener is missing, did not start or failed.
    Failed,
}

/// A URL that the host opens with the system opener, for a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRequest {
    /// The question. The result of the opener carries it back.
    pub request: RequestId,
    pub url: String,
}

/// The state of one question that the user sees.
#[derive(Clone, Debug)]
pub(crate) enum QuestionState {
    Form(FormState),
    Url(UrlState),
}

/// The state of a form.
#[derive(Clone, Debug)]
pub(crate) struct FormState {
    /// The first row of the heading that shows, when the heading scrolls.
    scroll: usize,
    fields: Vec<FieldState>,
    /// A field, then `Submit`, then `Decline`.
    focus: usize,
    faults: Vec<Option<String>>,
}

/// The state of a URL question.
#[derive(Clone, Debug, Default)]
pub(crate) struct UrlState {
    focus: usize,
    /// The first row of the message and the URL that shows, when they scroll.
    scroll: usize,
    /// The opener runs. A key that opens has no effect then.
    opening: bool,
    /// The user must open the URL by hand: `Continue` replaces `Open`.
    by_hand: bool,
}

/// Whether the question has a field that `lott` cannot show.
pub(crate) fn unshowable(question: &Question) -> bool {
    match &question.mode {
        QuestionMode::Form(schema) => schema
            .fields
            .iter()
            .any(|field| matches!(field.kind, FieldKind::Unsupported { .. })),
        QuestionMode::Url { .. } => false,
    }
}

/// Whether `url` has the scheme `https` or `http` and a host.
fn is_web(url: &str) -> bool {
    host::scheme(url).is_some_and(|s| s == "https" || s == "http") && host::host(url).is_some()
}

/// The buttons of a URL question, from the left.
pub(crate) fn url_buttons(url: &str, by_hand: bool) -> Vec<&'static str> {
    if !is_web(url) {
        return vec!["Copy URL", "Decline"];
    }
    vec![
        if by_hand { "Continue" } else { "Open" },
        "Copy URL",
        "Decline",
    ]
}

impl QuestionState {
    fn new(question: &Question) -> Self {
        match &question.mode {
            QuestionMode::Form(schema) => {
                let fields: Vec<FieldState> = schema.fields.iter().map(checks::initial).collect();
                QuestionState::Form(FormState {
                    scroll: 0,
                    focus: 0,
                    faults: vec![None; fields.len()],
                    fields,
                })
            }
            QuestionMode::Url { .. } => QuestionState::Url(UrlState::default()),
        }
    }
}

impl State {
    /// Make the state of the question that shows, when it has none.
    pub(crate) fn sync_questions(&mut self) {
        let arrivals = &self.arrivals;
        self.questions
            .retain(|id, _| arrivals.iter().any(|(_, known)| known == id));
        let Some((_, request)) = self.shown_request() else {
            return;
        };
        if let RequestKind::Question(question) = &request.kind
            && !self.questions.contains_key(&request.id)
        {
            self.questions
                .insert(request.id.clone(), QuestionState::new(question));
        }
    }

    /// The question that shows: its session, its request and its text.
    fn shown_question(&self) -> Option<(Option<SessionId>, RequestId, Question)> {
        let (session, request) = self.shown_request()?;
        match request.kind {
            RequestKind::Question(question) => Some((session, request.id, *question)),
            RequestKind::Permission { .. } => None,
        }
    }

    /// The name of the part of the question that has the focus: a field, or
    /// a button. `None` when no question shows.
    pub fn question_focus(&self) -> Option<String> {
        let (_, id, question) = self.shown_question()?;
        match (self.questions.get(&id)?, &question.mode) {
            (QuestionState::Form(form), QuestionMode::Form(schema)) => {
                let count = schema.fields.len();
                Some(match form.focus {
                    at if at < count => schema.fields[at].name.clone(),
                    at if at == count => "Submit".to_owned(),
                    _ => "Decline".to_owned(),
                })
            }
            (QuestionState::Url(url), QuestionMode::Url { url: target, .. }) => {
                url_buttons(target, url.by_hand)
                    .get(url.focus)
                    .map(|b| (*b).to_owned())
            }
            _ => None,
        }
    }

    /// Whether a question has the keys.
    pub(crate) fn question_focused(&self) -> bool {
        self.focus() == Focus::Dialog(Dialog::Question)
    }

    /// Take the URL that the host must open with the system opener.
    pub fn take_open_request(&mut self) -> Option<OpenRequest> {
        self.open_request.take()
    }

    /// The result of the system opener for the question `id`. The result of
    /// a question that is gone, or that does not wait for it, has no effect.
    pub(crate) fn url_opened(&mut self, id: RequestId, outcome: OpenOutcome) {
        if !matches!(self.questions.get(&id), Some(QuestionState::Url(u)) if u.opening) {
            return;
        }
        match outcome {
            OpenOutcome::Started => {
                if let Some((session, request)) = self.request_of(&id) {
                    self.answer_question(session, &request, QuestionAnswer::AcceptUrl);
                }
            }
            OpenOutcome::Failed => {
                if let Some(QuestionState::Url(url)) = self.questions.get_mut(&id) {
                    url.opening = false;
                    url.by_hand = true;
                }
            }
        }
    }

    /// The request `id` and its session, while it waits.
    fn request_of(&self, id: &RequestId) -> Option<(Option<SessionId>, PendingRequest)> {
        if let Some(request) = self.requests.iter().find(|r| r.id == *id) {
            return Some((None, request.clone()));
        }
        self.sessions.all().find_map(|session| {
            session
                .requests
                .iter()
                .find(|r| r.id == *id)
                .map(|r| (Some(session.id.clone()), r.clone()))
        })
    }

    /// Run a key in a question. Return `false` for a key that the question
    /// does not take: the `global` actions then run as usual.
    pub(crate) fn question_key(&mut self, key: Key, now: Instant) -> bool {
        if !self.question_focused() {
            return false;
        }
        let Some((session, id, question)) = self.shown_question() else {
            return false;
        };
        // The actions `form.scroll_down` and `form.scroll_up` scroll the
        // heading. They do not depend on the keys of another context.
        let scroll = self.keymap.action_in(Context::Form, key).map(|a| a.id);
        if let Some(down) = match scroll {
            Some("form.scroll_down") => Some(true),
            Some("form.scroll_up") => Some(false),
            _ => None,
        } {
            self.question_scroll(&id, down);
            return true;
        }
        let Some(mut state) = self.questions.remove(&id) else {
            return false;
        };
        let action = self.keymap.action_in(Context::Form, key).map(|a| a.id);
        let guard = self.permission_guard_over(now);
        let taken = match (&mut state, &question.mode) {
            (QuestionState::Form(form), QuestionMode::Form(schema)) => {
                self.form_key(form, schema, key, action, guard, (&session, &id))
            }
            (QuestionState::Url(url), QuestionMode::Url { url: target, .. }) => {
                self.url_key(url, target, action, guard, (&session, &id))
            }
            _ => false,
        };
        // The answer removed the question: its state goes away with it.
        if self.request_of(&id).is_some() {
            self.questions.insert(id, state);
        }
        taken
    }

    /// Scroll the heading of a question by a page less one row.
    fn question_scroll(&mut self, id: &RequestId, down: bool) {
        let Some(layout) = self.permission_layout() else {
            return;
        };
        let page = layout.viewport().saturating_sub(1).max(1);
        let scroll = match self.questions.get_mut(id) {
            Some(QuestionState::Url(url)) => &mut url.scroll,
            Some(QuestionState::Form(form)) => &mut form.scroll,
            None => return,
        };
        let now = (*scroll).min(layout.max_scroll());
        *scroll = if down {
            (now + page).min(layout.max_scroll())
        } else {
            now.saturating_sub(page)
        };
    }

    fn form_key(
        &mut self,
        form: &mut FormState,
        schema: &crate::model::FormSchema,
        key: Key,
        action: Option<&'static str>,
        guard: bool,
        (_, id): (&Option<SessionId>, &RequestId),
    ) -> bool {
        let count = schema.fields.len();
        let on_field = form.focus < count;
        let change = |form: &mut FormState| {
            if let Some(fault) = form.faults.get_mut(form.focus) {
                *fault = None;
            }
        };
        let request = || self.request_of(id);
        match action {
            Some("form.cancel") => {
                if let Some((session, request)) = request() {
                    self.answer_question(session, &request, QuestionAnswer::Cancel);
                }
                return true;
            }
            Some("form.accept") => {
                if !guard {
                    return true;
                }
                if form.focus < count {
                    form.focus += 1;
                } else if form.focus == count {
                    self.submit_form(form, schema, id);
                } else if let Some((session, request)) = request() {
                    self.answer_question(session, &request, QuestionAnswer::Decline);
                }
                return true;
            }
            _ => {}
        }
        let total = count + 2;
        // A choice list moves its cursor with `up` and `down`.
        if on_field
            && let FieldState::Choice {
                cursor, selected, ..
            } = &mut form.fields[form.focus]
        {
            let last = selected.len().saturating_sub(1);
            match key {
                k if k == Key::plain(KeyCode::Down) => {
                    if *cursor < last {
                        *cursor += 1;
                    } else {
                        form.focus += 1;
                    }
                    return true;
                }
                k if k == Key::plain(KeyCode::Up) => {
                    if *cursor > 0 {
                        *cursor -= 1;
                    } else {
                        form.focus = (form.focus + total - 1) % total;
                    }
                    return true;
                }
                _ => {}
            }
        }
        match action {
            Some("form.next") => {
                form.focus = (form.focus + 1) % total;
                true
            }
            Some("form.previous") => {
                form.focus = (form.focus + total - 1) % total;
                true
            }
            Some("form.toggle") if on_field => {
                if let FieldState::Choice {
                    cursor,
                    selected,
                    multi,
                } = &mut form.fields[form.focus]
                {
                    // A list with no entry has nothing to select.
                    if selected.is_empty() {
                        return true;
                    }
                    let on = !selected[*cursor];
                    if !*multi {
                        selected.iter_mut().for_each(|s| *s = false);
                    }
                    selected[*cursor] = on;
                    change(form);
                    return true;
                }
                self.field_text_key(form, key, &change)
            }
            Some(_) => false,
            None => self.field_text_key(form, key, &change),
        }
    }

    /// A key that edits the text of the field that has the focus.
    fn field_text_key(
        &mut self,
        form: &mut FormState,
        key: Key,
        change: &dyn Fn(&mut FormState),
    ) -> bool {
        let Some(FieldState::Text { text, caret }) = form.fields.get_mut(form.focus) else {
            return false;
        };
        let chars = text.chars().count();
        let byte = |text: &str, at: usize| text.char_indices().nth(at).map_or(text.len(), |c| c.0);
        let plain = key.modifiers == crate::Modifiers::NONE;
        match key.code {
            KeyCode::Backspace if plain => {
                if *caret > 0 {
                    let at = byte(text, *caret - 1);
                    text.remove(at);
                    *caret -= 1;
                }
            }
            KeyCode::Delete if plain => {
                if *caret < chars {
                    let at = byte(text, *caret);
                    text.remove(at);
                }
            }
            KeyCode::Left if plain => *caret = caret.saturating_sub(1),
            KeyCode::Right if plain => *caret = (*caret + 1).min(chars),
            KeyCode::Home if plain => *caret = 0,
            KeyCode::End if plain => *caret = chars,
            _ => {
                let Some(typed) = key.text().filter(|c| !c.is_control()) else {
                    return false;
                };
                let at = byte(text, *caret);
                text.insert(at, typed);
                *caret += 1;
            }
        }
        change(form);
        true
    }

    /// Check each field. With no fault, answer. With a fault, show it.
    fn submit_form(
        &mut self,
        form: &mut FormState,
        schema: &crate::model::FormSchema,
        id: &RequestId,
    ) {
        let version_one = true;
        let faults: Vec<Option<String>> = schema
            .fields
            .iter()
            .zip(&form.fields)
            .map(|(field, state)| checks::fault(field, state, version_one))
            .collect();
        if let Some(first) = faults.iter().position(Option::is_some) {
            form.faults = faults;
            form.focus = first;
            return;
        }
        let values: Vec<(String, FormValue)> = schema
            .fields
            .iter()
            .zip(&form.fields)
            .filter_map(|(field, state)| Some((field.name.clone(), checks::value(field, state)?)))
            .collect();
        if let Some((session, request)) = self.request_of(id) {
            self.answer_question(session, &request, QuestionAnswer::Form(values));
        }
    }

    fn url_key(
        &mut self,
        url: &mut UrlState,
        target: &str,
        action: Option<&'static str>,
        guard: bool,
        (_, id): (&Option<SessionId>, &RequestId),
    ) -> bool {
        let buttons = url_buttons(target, url.by_hand);
        let total = buttons.len();
        match action {
            Some("form.cancel") => {
                if let Some((session, request)) = self.request_of(id) {
                    self.answer_question(session, &request, QuestionAnswer::Cancel);
                }
                true
            }
            Some("form.next") => {
                url.focus = (url.focus + 1) % total;
                true
            }
            Some("form.previous") => {
                url.focus = (url.focus + total - 1) % total;
                true
            }
            Some("form.toggle") => true,
            Some("form.accept") => {
                if !guard || url.opening {
                    return true;
                }
                let button = buttons.get(url.focus).copied().unwrap_or("Decline");
                match button {
                    "Open" => {
                        url.opening = true;
                        self.open_request = Some(OpenRequest {
                            request: id.clone(),
                            url: target.to_owned(),
                        });
                    }
                    "Copy URL" => {
                        self.pending_copy = Some(CopyRequest {
                            text: target.to_owned(),
                            label: COPIED.to_owned(),
                        });
                        if is_web(target) {
                            url.by_hand = true;
                        }
                    }
                    "Continue" => {
                        if let Some((session, request)) = self.request_of(id) {
                            self.answer_question(session, &request, QuestionAnswer::AcceptUrl);
                        }
                    }
                    _ => {
                        if let Some((session, request)) = self.request_of(id) {
                            self.answer_question(session, &request, QuestionAnswer::Decline);
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// A paste in a question: into the text field that has the focus, with
    /// each line break as a space.
    pub(crate) fn question_paste(&mut self, text: &str) {
        let Some((_, id, question)) = self.shown_question() else {
            return;
        };
        let (Some(QuestionState::Form(form)), QuestionMode::Form(_)) =
            (self.questions.get_mut(&id), &question.mode)
        else {
            return;
        };
        let Some(FieldState::Text { text: field, caret }) = form.fields.get_mut(form.focus) else {
            return;
        };
        let clean: String = text
            .replace("\r\n", " ")
            .replace(['\n', '\r'], " ")
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let at = field
            .char_indices()
            .nth(*caret)
            .map_or(field.len(), |c| c.0);
        field.insert_str(at, &clean);
        *caret += clean.chars().count();
        if let Some(fault) = form.faults.get_mut(form.focus) {
            *fault = None;
        }
    }

    /// Answer a question. The request leaves its list at once.
    pub(crate) fn answer_question(
        &mut self,
        session: Option<SessionId>,
        request: &PendingRequest,
        answer: QuestionAnswer,
    ) {
        match &session {
            Some(id) => {
                if let Some(target) = self.sessions.get_mut(id) {
                    target.requests.retain(|r| r.id != request.id);
                }
            }
            None => self.requests.retain(|r| r.id != request.id),
        }
        self.questions.remove(&request.id);
        if let (Some(id), RequestKind::Question(question)) = (&session, &request.kind) {
            let result = match &answer {
                QuestionAnswer::Form(_) | QuestionAnswer::AcceptUrl => "Answered",
                QuestionAnswer::Decline => "Declined",
                QuestionAnswer::Cancel => "Cancelled",
            };
            let message = crate::safe_text(&question.message).replace(['\n', '\r'], " ");
            if let Some(target) = self.sessions.get_mut(id) {
                target.timeline.push(Item::Note(Note {
                    kind: NoteKind::Question,
                    text: format!("{result} · {message}"),
                }));
            }
        }
        let accepted_url = matches!(answer, QuestionAnswer::AcceptUrl);
        let complete = matches!(&request.kind, RequestKind::Question(q) if q.complete);
        self.commands.push(ModelCommand::AnswerQuestion {
            request: request.id.clone(),
            answer,
        });
        if accepted_url {
            self.write_note(&session, BROWSER_WAIT);
            if complete {
                self.write_note(&session, BROWSER_DONE);
            } else {
                self.browser_steps.push((request.id.clone(), session));
            }
        }
    }

    /// Write a note of a question in its session. A question of the
    /// connection gets a footer message.
    pub(crate) fn write_note(&mut self, session: &Option<SessionId>, text: &str) {
        self.write_note_kind(session, NoteKind::Information, text);
    }

    pub(crate) fn write_note_kind(
        &mut self,
        session: &Option<SessionId>,
        kind: NoteKind,
        text: &str,
    ) {
        match session.as_ref().and_then(|id| self.sessions.get_mut(id)) {
            Some(target) => {
                target.timeline.push(Item::Note(Note {
                    kind,
                    text: text.to_owned(),
                }));
            }
            None => self.say(text.to_owned()),
        }
    }

    /// The agent completed the URL question `id`.
    pub(crate) fn browser_step_done(&mut self, id: &RequestId) {
        if let Some(at) = self.browser_steps.iter().position(|(known, _)| known == id) {
            let (_, session) = self.browser_steps.remove(at);
            self.write_note(&session, BROWSER_DONE);
        }
    }

    /// A question that `lott` cannot show gets the answer `cancel` and a note.
    pub(crate) fn refuse_question(&mut self, session: Option<SessionId>, request: &PendingRequest) {
        self.commands.push(ModelCommand::AnswerQuestion {
            request: request.id.clone(),
            answer: QuestionAnswer::Cancel,
        });
        self.write_note_kind(&session, NoteKind::Warning, CANNOT_SHOW);
    }
}
