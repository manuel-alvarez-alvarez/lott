//! What `lott` tells the terminal about its state: the notifications, the
//! title, the progress and the program status (capability `terminal-integration`).

use std::collections::HashSet;

use crate::model::{Activity, RequestKind, SessionId, StopReason};
use crate::session_list::session_title;
use crate::settings::{NotifyEvent, NotifyWhen};
use crate::{FailureKind, State};

/// The longest message of a notification and the longest session title in
/// the title of the terminal, in characters.
const MESSAGE_LIMIT: usize = 100;

/// The state that the program status protocol reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramState {
    BlockedPermission,
    BlockedQuestion,
    BlockedAuth,
    Working,
    Idle,
}

impl ProgramState {
    /// The pairs of the report, without the pair `app=lott`.
    pub fn pairs(self) -> &'static str {
        match self {
            ProgramState::BlockedPermission => "state=blocked:kind=permission",
            ProgramState::BlockedQuestion => "state=blocked:kind=question",
            ProgramState::BlockedAuth => "state=blocked:kind=auth",
            ProgramState::Working => "state=working",
            ProgramState::Idle => "state=idle",
        }
    }
}

/// The requests that the notification code has seen.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    requests: HashSet<(Option<SessionId>, crate::model::RequestId)>,
}

impl State {
    /// Queue the notification of `event` with `subject` and `suffix`, when
    /// the settings allow it.
    fn notify(&mut self, event: NotifyEvent, subject: &str, suffix: &str) {
        let settings = &self.settings.notifications;
        if !settings.events.contains(&event) {
            return;
        }
        // The screen reader mode has no focus reports, so `when` has no effect.
        if settings.when == NotifyWhen::Unfocused && !self.unfocused && !self.screen_reader() {
            return;
        }
        let text = format!("{}: {suffix}", crate::safe_text(subject));
        self.terminal_notifications.push(notification_text(&text));
    }

    /// The end of a turn of the live session `id`.
    pub(crate) fn notify_turn_end(&mut self, id: &SessionId, reason: Option<&StopReason>) {
        let options = self.display_options();
        let Some(session) = self.sessions.get(id) else {
            return;
        };
        let title = session_title(session, options);
        match reason {
            Some(StopReason::Cancelled) => {}
            Some(StopReason::Error(_)) => self.notify(NotifyEvent::Error, &title, "error"),
            _ => self.notify(NotifyEvent::TurnEnd, &title, "done"),
        }
    }

    /// The live session `id` reported a state that needs the user.
    pub(crate) fn notify_needs_user(&mut self, id: &SessionId) {
        let options = self.display_options();
        let Some(session) = self.sessions.get(id) else {
            return;
        };
        let title = session_title(session, options);
        self.notify(NotifyEvent::NeedsYou, &title, "needs you");
    }

    /// The agent process exited while `lott` runs.
    pub(crate) fn notify_agent_failure(&mut self, name: &str, kind: &FailureKind) {
        if matches!(kind, FailureKind::Exit(_)) {
            self.notify(NotifyEvent::Error, name, "exited");
        }
    }

    /// Queue a notification for each request that opened since the last call.
    pub(crate) fn watch_requests(&mut self) {
        let mut now = HashSet::new();
        let mut opened = Vec::new();
        for session in self.sessions.live() {
            for request in &session.requests {
                let key = (Some(session.id.clone()), request.id.clone());
                if !self.watch.requests.contains(&key) {
                    opened.push(session_title(session, self.display_options()));
                }
                now.insert(key);
            }
        }
        for request in &self.requests {
            let key = (None, request.id.clone());
            let unshowable = matches!(&request.kind,
                crate::model::RequestKind::Question(q) if crate::elicitation::unshowable(q));
            if !unshowable {
                if !self.watch.requests.contains(&key) {
                    opened.push(self.agent_name().to_owned());
                }
                now.insert(key);
            }
        }
        self.watch.requests = now;
        for title in opened {
            self.notify(NotifyEvent::NeedsYou, &title, "needs you");
        }
    }

    /// Tell the state whether the terminal answered one or more start probes.
    pub fn set_terminal_answered(&mut self, answered: bool) {
        self.terminal_answered = answered;
    }

    /// Whether the links of the transcript are OSC 8 hyperlinks: `ui.hyperlinks`
    /// is `on`, or it is `auto` and the terminal answered a start probe.
    pub fn hyperlinks_on(&self) -> bool {
        match self.settings.ui.hyperlinks {
            crate::settings::Switch::On => true,
            crate::settings::Switch::Off => false,
            crate::settings::Switch::Auto => self.terminal_answered,
        }
    }

    /// The messages of the notifications that the loop did not send yet.
    pub fn take_terminal_notifications(&mut self) -> Vec<String> {
        std::mem::take(&mut self.terminal_notifications)
    }

    /// Whether a live session has the activity `running`.
    pub fn any_running(&self) -> bool {
        self.sessions
            .live()
            .any(|session| session.activity() == Activity::Running)
    }

    /// The state for the program status protocol.
    pub fn program_state(&self) -> ProgramState {
        let requests = || self.sessions.live().flat_map(|session| &session.requests);
        if requests().any(|r| matches!(r.kind, RequestKind::Permission { .. })) {
            ProgramState::BlockedPermission
        } else if requests().any(|r| matches!(r.kind, RequestKind::Question(_))) {
            ProgramState::BlockedQuestion
        } else if self.is_login_in_progress() {
            ProgramState::BlockedAuth
        } else if self.any_running() {
            ProgramState::Working
        } else {
            ProgramState::Idle
        }
    }

    /// The text of the title of the terminal.
    pub fn terminal_title(&self) -> String {
        let Some(session) = self.sessions.visible() else {
            return "lott".to_owned();
        };
        let ascii = self.settings.ui.ascii;
        let mark = self
            .sessions
            .mark(&session.id)
            .unwrap_or(crate::SessionMark::Idle)
            .symbol(ascii);
        let title: String = session_title(session, self.display_options())
            .chars()
            .take(MESSAGE_LIMIT)
            .collect();
        let separator = if ascii { "-" } else { "·" };
        crate::safe_text(&format!("{mark} {title} {separator} lott"))
    }
}

/// `text` as the message of a notification: at most 100 characters, and a
/// space for each `;`.
fn notification_text(text: &str) -> String {
    text.chars()
        .take(MESSAGE_LIMIT)
        .map(|c| if c == ';' { ' ' } else { c })
        .collect()
}
