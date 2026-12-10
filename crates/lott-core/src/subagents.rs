//! The `subagents` capability: the subagents row, the subagent list, the
//! child view and the stop of a child session.

use crate::model::{Item, SessionId, SessionMark, ToolContent};
use crate::safety::{TextPlace, clean_single_line_with};
use crate::{Context, Focus, ModelCommand, Overlay, State, commands, transcript};

/// The reason that a child session gives for an action that it cannot run.
pub(crate) const NOT_POSSIBLE: &str = "Not possible for a subagent";
const NO_SUBAGENTS: &str = "This session has no subagents";
const CANNOT_STOP: &str = "The agent does not let you stop this subagent";
const NOT_KNOWN: &str = "Subagent not known";

/// The actions that a child session does not take.
pub(crate) const CHILD_ACTIONS: [&str; 7] = [
    "prompt.submit",
    "prompt.send_now",
    "session.close",
    "session.delete",
    "session.fork",
    "view.fork_here",
    "session.rename",
];

/// The selection of the subagent list.
#[derive(Debug, Default)]
pub(crate) struct SubagentListState {
    pub selected: usize,
    /// The text of the filter. The rows show only the matches.
    pub filter: String,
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
            text.push_str(if ascii { " - " } else { " · " });
            text.push_str(description);
        }
        text
    }
}

/// The subagent list overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentListView {
    pub filter: String,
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

    /// The rows of the subagent list that match its filter text.
    fn subagent_list_rows(&self) -> Vec<SubagentRow> {
        let needle = self.subagent_list.filter.to_lowercase();
        let ascii = self.settings.ui.ascii;
        let mut rows = self.subagent_rows();
        rows.retain(|row| row.text(ascii).to_lowercase().contains(&needle));
        rows
    }

    /// Put `text` in the filter of the subagent list, or remove its last
    /// character when `text` is `None`.
    pub(crate) fn subagent_list_filter(&mut self, text: Option<char>) {
        match text {
            Some(c) => self.subagent_list.filter.push(c),
            None => {
                self.subagent_list.filter.pop();
            }
        }
        self.subagent_list.selected = 0;
    }

    /// The subagent list, while its overlay is open.
    pub fn subagent_list(&self) -> Option<SubagentListView> {
        (self.views.overlay() == Some(Overlay::SubagentList)).then(|| {
            let rows = self.subagent_list_rows();
            let selected = self
                .subagent_list
                .selected
                .min(rows.len().saturating_sub(1));
            SubagentListView {
                filter: self.subagent_list.filter.clone(),
                rows,
                selected,
            }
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

    /// The row that replaces the composer text rows in a child view: its text
    /// and its fact `<key> back` at the right edge. With no key for
    /// `app.interrupt`, the row has no fact.
    pub fn child_view_row(&self) -> Option<(String, Option<String>)> {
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
        text.push_str(&format!(" {dot} read only"));
        let fact = self
            .keymap
            .hint(Context::Global, "app.interrupt", "back", |_| false)
            .map(|hint| hint.to_string());
        Some((text, fact))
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
        let rows = self.subagent_list_rows();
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
        let items = session.timeline.items();
        let target = match &items[index] {
            Item::Subagent(child) => Some(child.clone()),
            _ => transcript::viewer_calls_open_first(session)
                .into_iter()
                .find_map(|index| match &items[index] {
                    Item::ToolCall(call) => call.content.iter().find_map(|content| match content {
                        ToolContent::Session(id) => Some(id.clone()),
                        _ => None,
                    }),
                    _ => None,
                }),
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
}
