//! The `subagents` capability: the subagents row, the subagent list, the
//! child view and the stop of a child session.

use crate::model::{Item, PendingRequest, RequestKind, SessionId, SessionMark, ToolContent};
use crate::safety::{TextPlace, clean_single_line_with};
use crate::shell::Dialog;
use crate::{Context, Focus, ModelCommand, Overlay, State, commands, transcript};

/// The reason that a child session gives for an action that it cannot run.
pub(crate) const NOT_POSSIBLE: &str = "Not possible for a subagent";
const NO_SUBAGENTS: &str = "This session has no subagents";
const CANNOT_STOP: &str = "The agent does not let you stop this subagent";
const NOT_KNOWN: &str = "Subagent not known";

/// The actions that a child session does not take.
pub(crate) const CHILD_ACTIONS: [&str; 6] = [
    "prompt.submit",
    "prompt.send_now",
    "session.close",
    "session.delete",
    "session.fork",
    "session.rename",
];

/// The permission request of a child session that the dialog shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentRequestView {
    /// The first line: `Subagent <title>`.
    pub heading: String,
    pub options: Vec<String>,
    pub selected: usize,
}

/// The selection of the dialog of a child request.
#[derive(Debug, Default)]
pub(crate) struct RequestState {
    pub request: Option<crate::model::RequestId>,
    pub selected: usize,
}

/// The selection of the subagent list.
#[derive(Debug, Default)]
pub(crate) struct SubagentListState {
    pub selected: usize,
}

/// One row of the subagent list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentRow {
    pub id: SessionId,
    /// The depth below the visible session. A child of it has the depth 1.
    pub depth: usize,
    pub mark: SessionMark,
    pub title: String,
    pub description: Option<String>,
    pub stopping: bool,
}

impl SubagentRow {
    /// The text of the row: two columns for each depth after the first, the
    /// state mark, the title and the description.
    pub fn text(&self, ascii: bool) -> String {
        let mut text = " ".repeat(2 * self.depth.saturating_sub(1));
        text.push_str(self.mark.symbol(ascii));
        text.push(' ');
        text.push_str(&self.title);
        if self.stopping {
            text.push_str(" stopping");
        }
        if let Some(description) = &self.description {
            text.push_str(" · ");
            text.push_str(description);
        }
        text
    }
}

/// The subagent list overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentListView {
    pub rows: Vec<SubagentRow>,
    pub selected: usize,
}

impl State {
    /// Whether a child view is open.
    pub fn child_view_open(&self) -> bool {
        self.in_child_view()
    }

    /// The rows of the child sessions below the visible session.
    fn subagent_rows(&self) -> Vec<SubagentRow> {
        let Some(visible) = self.visible() else {
            return Vec::new();
        };
        let display = crate::safety::DisplayOptions {
            ascii: self.settings.ui.ascii,
        };
        let one_line = |text: &str| clean_single_line_with(text, TextPlace::Plain, display);
        self.sessions
            .descendants(&visible.id)
            .into_iter()
            .map(|(depth, child)| SubagentRow {
                id: child.id.clone(),
                depth,
                mark: self.sessions.mark_of_child(child),
                title: child
                    .title
                    .as_deref()
                    .map(one_line)
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| "Subagent".to_owned()),
                description: child
                    .description
                    .as_deref()
                    .map(one_line)
                    .filter(|description| !description.is_empty()),
                stopping: child.stopping,
            })
            .collect()
    }

    /// The subagent list, while its overlay is open.
    pub fn subagent_list(&self) -> Option<SubagentListView> {
        (self.views.overlay() == Some(Overlay::SubagentList)).then(|| {
            let rows = self.subagent_rows();
            let selected = self
                .subagent_list
                .selected
                .min(rows.len().saturating_sub(1));
            SubagentListView { rows, selected }
        })
    }

    /// The text of the subagents row of the live area. `None`: no row.
    pub fn subagents_row(&self) -> Option<String> {
        let session = self.on_screen()?;
        let mut working = 0;
        let mut waiting = 0;
        let mut unknown = 0;
        for (_, child) in self.sessions.descendants(&session.id) {
            match self.sessions.mark_of_child(child) {
                SessionMark::Working => working += 1,
                SessionMark::NeedsUser => waiting += 1,
                SessionMark::Unknown => unknown += 1,
                SessionMark::Failed | SessionMark::Unread | SessionMark::Idle => {}
            }
        }
        let parts: Vec<String> = [
            (working, "working"),
            (waiting, "waiting"),
            (unknown, "unknown"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| format!("{count} {name}"))
        .collect();
        (!parts.is_empty()).then(|| format!("Subagents: {}", parts.join(", ")))
    }

    /// The row that replaces the composer in a child view.
    pub fn child_view_row(&self) -> Option<String> {
        let child = self
            .on_screen()
            .filter(|session| session.parent.is_some())?;
        let display = crate::safety::DisplayOptions {
            ascii: self.settings.ui.ascii,
        };
        let mut text = "Subagent".to_owned();
        if let Some(title) = child.title.as_deref() {
            let title = clean_single_line_with(title, TextPlace::Plain, display);
            if !title.is_empty() {
                text.push(' ');
                text.push_str(&title);
            }
        }
        let dot = if self.settings.ui.ascii { "-" } else { "·" };
        text.push_str(&format!(" {dot} read only {dot} "));
        match self.keymap.keys(Context::Global, "app.interrupt").last() {
            Some(key) => text.push_str(&format!("{}: back", key.label())),
            None => text.push_str("back"),
        }
        Some(text)
    }

    /// `subagent.view`: open the list of the child sessions.
    pub(crate) fn open_subagent_list(&mut self) {
        if self.subagent_rows().is_empty() {
            self.say(NO_SUBAGENTS.to_owned());
            return;
        }
        self.subagent_list = SubagentListState::default();
        self.views.open_overlay(Overlay::SubagentList);
    }

    /// A key of the subagent list.
    pub(crate) fn run_subagent_list(&mut self, id: &str) {
        let rows = self.subagent_rows();
        let last = rows.len().saturating_sub(1);
        let selected = self.subagent_list.selected.min(last);
        match id {
            "list.up" => self.subagent_list.selected = selected.saturating_sub(1),
            "list.down" => self.subagent_list.selected = (selected + 1).min(last),
            "list.page_up" => {
                self.subagent_list.selected = selected.saturating_sub(commands::PAGE);
            }
            "list.page_down" => {
                self.subagent_list.selected = (selected + commands::PAGE).min(last);
            }
            "list.first" => self.subagent_list.selected = 0,
            "list.last" => self.subagent_list.selected = last,
            "list.cancel" => {
                self.views.close_focus();
            }
            "list.accept" => {
                if let Some(row) = rows.get(selected) {
                    self.open_child_view(row.id.clone());
                }
            }
            "subagent.cancel" => {
                if let Some(row) = rows.get(selected) {
                    self.cancel_child(&row.id);
                }
            }
            _ => {}
        }
    }

    /// Show the timeline of the child session `id`.
    pub(crate) fn open_child_view(&mut self, id: SessionId) {
        if self
            .sessions
            .get(&id)
            .is_none_or(|child| child.parent.is_none())
        {
            self.say(NOT_KNOWN.to_owned());
            return;
        }
        if matches!(self.focus(), Focus::Overlay(_)) {
            self.views.close_focus();
        }
        self.mention.active = None;
        self.child_view = Some(id);
        if let Some(session) = self.on_screen_mut() {
            transcript::scroll_bottom(session);
        }
    }

    /// Leave the child view. The parent of the child shows then.
    pub(crate) fn close_child_view(&mut self) {
        let parent = self
            .on_screen()
            .and_then(|session| session.parent.clone())
            .filter(|parent| {
                self.sessions
                    .get(parent)
                    .is_some_and(|session| session.parent.is_some())
            });
        self.child_view = parent;
    }

    /// `view.open_subagent` in the viewer.
    pub(crate) fn viewer_open_subagent(&mut self) {
        let Some(session) = self.on_screen() else {
            return;
        };
        let Some(index) = transcript::viewer_cursor(session) else {
            return;
        };
        let target = match &session.timeline.items()[index] {
            Item::Subagent(child) => Some(child.clone()),
            Item::ToolCall(call) => call.content.iter().find_map(|content| match content {
                ToolContent::Session(id) => Some(id.clone()),
                _ => None,
            }),
            _ => None,
        };
        if let Some(id) = target {
            self.open_child_view(id);
        }
    }

    /// `view.cancel_item` in the viewer: stop the child of a Subagent item.
    pub(crate) fn viewer_cancel_subagent(&mut self) {
        let Some(session) = self.on_screen() else {
            return;
        };
        let Some(index) = transcript::viewer_cursor(session) else {
            return;
        };
        if let Item::Subagent(child) = session.timeline.items()[index].clone() {
            self.cancel_child(&child);
        }
    }

    /// Send `session/cancel` for the child session `id`, when the agent lets
    /// `lott` do it. The item shows `stopping` until the agent reports a state.
    pub(crate) fn cancel_child(&mut self, id: &SessionId) {
        let Some(child) = self.sessions.get(id) else {
            return;
        };
        if child.stopping {
            return;
        }
        if !child.can_cancel {
            self.say(CANNOT_STOP.to_owned());
            return;
        }
        if let Some(child) = self.sessions.get_mut(id) {
            child.stopping = true;
        }
        self.sessions.refresh_child(id);
        self.commands.push(ModelCommand::Interrupt(id.clone()));
    }

    /// Close the child view when its session is gone.
    pub(crate) fn sync_child_view(&mut self) {
        if let Some(id) = &self.child_view
            && self.sessions.get(id).is_none()
        {
            self.child_view = None;
        }
    }

    /// The first permission request of a child of the visible session.
    fn child_request(&self) -> Option<(&crate::model::Session, &PendingRequest)> {
        let visible = self.visible()?;
        self.sessions
            .descendants(&visible.id)
            .into_iter()
            .find_map(|(_, child)| {
                child
                    .requests
                    .iter()
                    .find(|request| matches!(request.kind, RequestKind::Permission { .. }))
                    .map(|request| (child, request))
            })
    }

    /// The dialog of a permission request of a child session, while it shows.
    pub fn subagent_request(&self) -> Option<SubagentRequestView> {
        let (child, request) = self.child_request()?;
        let RequestKind::Permission { options, .. } = &request.kind else {
            return None;
        };
        let title = child
            .title
            .as_deref()
            .filter(|title| !title.is_empty())
            .map(|title| {
                let display = crate::safety::DisplayOptions {
                    ascii: self.settings.ui.ascii,
                };
                format!(
                    " {}",
                    clean_single_line_with(title, TextPlace::Plain, display)
                )
            })
            .unwrap_or_default();
        let selected = if self.request_state.request.as_ref() == Some(&request.id) {
            self.request_state.selected
        } else {
            0
        };
        Some(SubagentRequestView {
            heading: format!("Subagent{title}"),
            options: options
                .iter()
                .map(|option| {
                    clean_single_line_with(
                        &option.name,
                        TextPlace::Plain,
                        crate::safety::DisplayOptions {
                            ascii: self.settings.ui.ascii,
                        },
                    )
                })
                .collect(),
            selected: selected.min(options.len().saturating_sub(1)),
        })
    }

    /// Open the dialog while a child of the visible session asks, and close
    /// it when no request waits.
    pub(crate) fn sync_request_dialog(&mut self) {
        let shown = self.child_request().is_some();
        let open = self.views.has_dialog(Dialog::SubagentRequest);
        if shown && !open {
            self.views.open_dialog(Dialog::SubagentRequest);
        } else if !shown && open {
            self.views.close_dialog(Dialog::SubagentRequest);
        }
        if let Some((_, request)) = self.child_request()
            && self.request_state.request.as_ref() != Some(&request.id)
        {
            self.request_state = RequestState {
                request: Some(request.id.clone()),
                selected: 0,
            };
        }
    }

    /// A key of the dialog of a child request.
    pub(crate) fn run_subagent_request(&mut self, id: &str) {
        let Some((child_request, options)) =
            self.child_request()
                .and_then(|(_, request)| match &request.kind {
                    RequestKind::Permission { options, .. } => {
                        Some((request.id.clone(), options.clone()))
                    }
                    RequestKind::Question(_) => None,
                })
        else {
            return;
        };
        let last = options.len().saturating_sub(1);
        let selected = self.request_state.selected.min(last);
        match id {
            "list.up" => self.request_state.selected = selected.saturating_sub(1),
            "list.down" => self.request_state.selected = (selected + 1).min(last),
            "confirm.yes" => {
                if let Some(option) = options.get(selected) {
                    self.commands.push(ModelCommand::AnswerPermission {
                        request: child_request,
                        option: Some(option.id.clone()),
                    });
                }
            }
            // Esc interrupts the turn of the visible session. The request of the
            // child waits until the child reports the cancel.
            "confirm.no" => self.interrupt_turn(),
            _ => {}
        }
    }

    /// `transcript.copy_last`: copy the Markdown source of the last agent
    /// message of the session on screen.
    pub(crate) fn copy_last_agent_message(&mut self) {
        let text = self.on_screen().and_then(|session| {
            session
                .timeline
                .items()
                .iter()
                .rev()
                .find_map(|item| match item {
                    Item::Message(message) if message.kind == crate::model::MessageKind::Agent => {
                        Some(
                            message
                                .content
                                .iter()
                                .filter_map(|block| match block {
                                    crate::model::ContentBlock::Text(text) => Some(text.as_str()),
                                    _ => None,
                                })
                                .collect::<String>(),
                        )
                    }
                    _ => None,
                })
        });
        match text {
            Some(text) => {
                let lines = text.lines().count().max(1);
                let noun = if lines == 1 { "line" } else { "lines" };
                self.pending_copy = Some(crate::CopyRequest {
                    text,
                    label: format!("Copied {lines} {noun}"),
                });
            }
            None => self.say("No agent message to copy".to_owned()),
        }
    }
}
