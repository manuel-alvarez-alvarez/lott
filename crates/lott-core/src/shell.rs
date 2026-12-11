//! The views of the app shell above the main screen: the overlay and the
//! dialogs, and the rule of the focus.
//!
//! The `app-shell` capability owns the rules. The tasks of the other
//! capabilities add their overlays and dialogs here.

use std::time::Duration;

use crate::action::Context;

/// How long a footer message replaces the hints.
pub const FOOTER_MESSAGE_TIME: Duration = Duration::from_secs(5);

/// The time in which a second `app.cancel_or_quit` quits.
pub const SECOND_CTRL_C: Duration = Duration::from_secs(2);

/// The time that a `!` command has after the `SIGINT`, before the `SIGKILL`.
/// It is the time of the agent shutdown.
pub const SHELL_KILL_TIME: Duration = Duration::from_secs(2);

/// The most characters of command output in one prompt.
pub const MAX_ATTACHED_CHARS: u64 = 30_000;

/// A view that covers the transcript and the live area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// The session list of `sessions`.
    SessionList,
    /// The transcript viewer of `transcript`.
    TranscriptViewer,
    /// The history search of `composer`.
    HistorySearch,
    /// The protocol log of `diagnostics`.
    ProtocolLog,
    /// The status view of `diagnostics`.
    Status,
    /// The command palette of `commands`.
    Palette,
    /// The help of `commands`.
    Help,
    /// The agent picker of `agent-catalog`.
    AgentPicker,
    /// The config option list of `session-config`.
    ConfigList,
    /// A value picker of `session-config`.
    ValuePicker,
    /// The queue of `prompt-turn`.
    Queue,
    /// The plan view of `plans`.
    PlanView,
    /// The login view of `authentication`.
    Login,
    /// The diff review of `diff-review`.
    Review,
    /// The subagent list of `subagents`.
    SubagentList,
    /// The theme picker of `themes`.
    ThemePicker,
    /// The provider sheet of `providers`.
    Providers,
}

impl Overlay {
    /// The context of the keys while the overlay has the focus.
    pub fn context(self) -> Context {
        match self {
            Overlay::SessionList => Context::Sessions,
            Overlay::Providers => Context::Providers,
            Overlay::Review => Context::Review,
            Overlay::TranscriptViewer
            | Overlay::ProtocolLog
            | Overlay::Status
            | Overlay::PlanView => Context::Viewer,
            Overlay::HistorySearch
            | Overlay::Palette
            | Overlay::Help
            | Overlay::AgentPicker
            | Overlay::ConfigList
            | Overlay::ValuePicker
            | Overlay::Queue
            | Overlay::Login
            | Overlay::ThemePicker
            | Overlay::SubagentList => Context::List,
        }
    }
}

/// A view that takes the keys until the user answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// The confirmation of `app.quit`, with the count of the live sessions
    /// that still work.
    Quit { working: usize },
    /// The confirmation of `agent.restart`, with the count of the live
    /// sessions that still work.
    Restart { working: usize },
    /// The choice to update an installed registry agent or to keep its
    /// installed version. The state holds its content.
    UpdateChoice,
    /// The consent of a registry agent. The state holds its lines.
    Consent,
    /// The confirmation of a terminal login command of `authentication`.
    LoginCommand,
    /// The confirmation of `agent.logout`.
    Logout,
    /// A confirmation of `sessions`: a close or a delete. The state holds its text.
    Confirm,
    /// The one-line input of `session.rename`. The state holds its text.
    Rename,
    /// A permission request of `permissions`. The state of the request
    /// holds its rows.
    Permission,
    /// A question of `elicitation`. The state of the question holds its rows.
    Question,
}

impl Dialog {
    /// The context of the keys while the dialog has the focus.
    pub fn context(self) -> Context {
        match self {
            Dialog::Quit { .. }
            | Dialog::Restart { .. }
            | Dialog::UpdateChoice
            | Dialog::Consent
            | Dialog::LoginCommand
            | Dialog::Logout
            | Dialog::Confirm => Context::Confirm,
            // The input has the `edit` actions of the composer.
            Dialog::Rename => Context::Composer,
            Dialog::Permission => Context::Dialog,
            Dialog::Question => Context::Form,
        }
    }

    /// The user opened the dialog from the view under it. It takes the
    /// focus also over an open overlay.
    pub fn is_on_top(self) -> bool {
        matches!(self, Dialog::Confirm | Dialog::Rename)
    }
}

/// The view that has the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Composer,
    Overlay(Overlay),
    Dialog(Dialog),
}

impl Focus {
    /// The context of the keys of the view.
    pub fn context(self) -> Context {
        match self {
            Focus::Composer => Context::Composer,
            Focus::Overlay(overlay) => overlay.context(),
            Focus::Dialog(dialog) => dialog.context(),
        }
    }
}

/// The open overlay and the open dialogs.
///
/// At most one overlay is open. A dialog that opens while the overlay is
/// open waits for the focus until the overlay closes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Views {
    overlay: Option<Overlay>,
    /// The open dialogs, the oldest first.
    dialogs: Vec<Dialog>,
}

impl Views {
    /// The open overlay.
    pub fn overlay(&self) -> Option<Overlay> {
        self.overlay
    }

    /// The dialog that the screen shows: the dialog that opened last.
    pub fn dialog(&self) -> Option<Dialog> {
        self.dialogs.last().copied()
    }

    /// The view that has the focus.
    pub fn focus(&self) -> Focus {
        match (self.overlay, self.dialog()) {
            (_, Some(dialog)) if dialog.is_on_top() => Focus::Dialog(dialog),
            (Some(overlay), _) => Focus::Overlay(overlay),
            (None, Some(dialog)) => Focus::Dialog(dialog),
            (None, None) => Focus::Composer,
        }
    }

    /// Open `overlay`. A different open overlay closes first.
    pub(crate) fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
    }

    /// Open `dialog`. An open dialog of the same kind closes first.
    pub(crate) fn open_dialog(&mut self, dialog: Dialog) {
        self.dialogs
            .retain(|open| std::mem::discriminant(open) != std::mem::discriminant(&dialog));
        self.dialogs.push(dialog);
    }

    /// Close the open overlay.
    pub(crate) fn close_overlay(&mut self) {
        self.overlay = None;
    }

    /// Whether a dialog of the same kind as `dialog` is currently open.
    pub(crate) fn has_dialog(&self, dialog: Dialog) -> bool {
        self.dialogs
            .iter()
            .any(|open| std::mem::discriminant(open) == std::mem::discriminant(&dialog))
    }

    /// Close any open dialog of the same kind as `dialog`, wherever it sits in
    /// the dialog stack.
    pub(crate) fn close_dialog(&mut self, dialog: Dialog) {
        self.dialogs
            .retain(|open| std::mem::discriminant(open) != std::mem::discriminant(&dialog));
    }

    /// Close the view that has the focus. Return `false` when only the
    /// composer is open.
    pub(crate) fn close_focus(&mut self) -> bool {
        if self.dialog().is_some_and(Dialog::is_on_top) {
            return self.dialogs.pop().is_some();
        }
        if self.overlay.take().is_some() {
            return true;
        }
        self.dialogs.pop().is_some()
    }
}
