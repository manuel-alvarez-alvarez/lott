//! The session operations of `sessions`: open, close, delete, fork and
//! rename, the additional directories and the local session index.

use super::*;
use crate::model::{
    AnchorPosition, ForkPoint, HISTORY_CUT, Item, MessageKind, Note, Place, ToolStatus,
};
use crate::session_index::{SessionEntry, SessionIndex};
use crate::session_list::{first_user_message_line, session_title, stored_session_title};

/// The reason of `view.fork_here` on an item with no usable cursor.
pub(crate) const NO_FORK_POINT: &str = "No fork point here";
/// The first note of a session that `lott` opened with a resume.
pub const EARLIER_HIDDEN: &str = "Earlier messages are not shown";
/// The reason of a session action while the agent is not connected.
const NOT_CONNECTED: &str = "The agent is not connected";
/// The footer message when the agent can neither load nor resume.
const CANNOT_OPEN: &str = "The agent cannot open stored sessions";
/// The footer message after the error `-32002` to an open request.
const UNKNOWN_SESSION: &str = "The agent does not know this session";
/// The footer message of `session.close` on a stored row.
const NOT_LIVE: &str = "This session is not live";
/// The footer message of `session.delete` on a live row.
const CLOSE_FIRST: &str = "Close the session before you delete it";
/// The note of the first session when the agent takes no more directories.
const NO_MORE_DIRECTORIES: &str = "The agent does not take more directories";
/// The placeholder of the empty composer of a lost session.
pub const LOST_PLACEHOLDER: &str = "The agent lost this session · /new";
/// The text of the archive confirmation of an idle live session.
const ARCHIVE_IDLE_QUESTION: &str = "Archive this session? It is closed first.";
/// The text of the archive confirmation of a busy live session.
const ARCHIVE_BUSY_QUESTION: &str = "Archive this session? It still works.";
/// The text of the delete confirmation.
const DELETE_QUESTION: &str = "Delete this session for ever?";

/// What a confirmation of `sessions` does when the user answers yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConfirmAction {
    Close(SessionId),
    Delete(SessionId),
    Archive(SessionId),
}

/// An open confirmation of `sessions`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Confirmation {
    pub text: String,
    pub action: ConfirmAction,
}

/// The open input of `session.rename`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RenameInput {
    pub session: SessionId,
    pub draft: Draft,
}

/// A stored session that `lott` opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Opening {
    /// The session that was visible before.
    pub return_to: Option<Place>,
    /// The title of the row of the stored session.
    pub title: Option<String>,
}

/// The session that a session action works on.
enum Target {
    Live(Place),
    Stored(StoredSession),
    None,
}

impl State {
    /// The additional directories of the run, in the order of the command line.
    pub fn set_additional_directories(&mut self, directories: Vec<PathBuf>) {
        self.additional_dirs = directories;
    }

    /// The additional directories of the run.
    pub fn additional_directories(&self) -> &[PathBuf] {
        &self.additional_dirs
    }

    /// Give the local session index that the host read.
    pub fn load_session_index(&mut self, index: SessionIndex) {
        self.session_index = index;
    }

    /// The local session index.
    pub fn session_index(&self) -> &SessionIndex {
        &self.session_index
    }

    /// Whether the local session index changed since the last call. The
    /// loop then writes the file.
    pub fn take_session_index_dirty(&mut self) -> bool {
        self.session_index.take_dirty()
    }

    /// The text of the open confirmation of `sessions`.
    pub fn confirmation_text(&self) -> Option<&str> {
        self.confirmation.as_ref().map(|c| c.text.as_str())
    }

    /// The title of the open confirmation of `sessions`.
    pub fn confirmation_title(&self) -> Option<&'static str> {
        self.confirmation.as_ref().map(|c| match c.action {
            ConfirmAction::Close(_) => "Close session",
            ConfirmAction::Delete(_) => "Delete session",
            ConfirmAction::Archive(_) => "Archive session",
        })
    }

    /// The draft of the open rename input.
    pub fn rename_input(&self) -> Option<&Draft> {
        self.rename.as_ref().map(|input| &input.draft)
    }

    fn connected(&self) -> bool {
        matches!(self.connection, Connection::Connected { .. })
    }

    pub(crate) fn display_options(&self) -> safety::DisplayOptions {
        if self.settings.ui.ascii {
            safety::DisplayOptions::ascii()
        } else {
            safety::DisplayOptions::unicode()
        }
    }

    /// The selected row of the open session list, or else the visible session.
    fn action_target(&self) -> Target {
        if self.views.overlay() == Some(Overlay::SessionList) {
            let Some(view) = self.session_list() else {
                return Target::None;
            };
            return match view.rows.get(view.selected) {
                Some(SessionListRow::Live { place, .. }) => Target::Live(place.clone()),
                Some(SessionListRow::Stored { id, .. }) => self
                    .session_list
                    .stored
                    .iter()
                    .find(|stored| stored.id == *id)
                    .cloned()
                    .map_or(Target::None, Target::Stored),
                _ => Target::None,
            };
        }
        self.sessions
            .visible_at()
            .map_or(Target::None, Target::Live)
    }

    /// The reason that a live session cannot take `session.fork` or
    /// `session.rename`: it is not ready, or it is disconnected.
    fn not_usable(session: &Session) -> Option<&'static str> {
        if session.is_starting() || session.is_loading() {
            Some(NOT_READY)
        } else if session.disconnected {
            Some(DISCONNECTED)
        } else {
            None
        }
    }

    // Close.

    /// `session.close`: close the visible session or the selected live row.
    pub(crate) fn close_action(&mut self) {
        let place = match self.action_target() {
            Target::Live(place) => place,
            Target::Stored(_) => return self.say(NOT_LIVE.to_owned()),
            Target::None => return self.say(NO_SESSION.to_owned()),
        };
        let Some(session) = self.sessions.at_place(&place) else {
            return;
        };
        if session.is_starting() || session.is_loading() {
            return self.say(NOT_READY.to_owned());
        }
        let id = session.id.clone();
        let busy = session.activity() != Activity::Idle;
        let queued = session.queue.len();
        if !busy && queued == 0 {
            return self.close_session(id);
        }
        let mut text = "Close this session?".to_owned();
        if busy {
            text.push_str(" It still works.");
        }
        match queued {
            0 => {}
            1 => text.push_str(" 1 queued prompt is lost."),
            n => text.push_str(&format!(" {n} queued prompts are lost.")),
        }
        self.confirmation = Some(Confirmation {
            text,
            action: ConfirmAction::Close(id),
        });
        self.views.open_dialog(Dialog::Confirm);
    }

    /// Close the live session `id`. A disconnected session leaves at once.
    fn close_session(&mut self, id: SessionId) {
        let disconnected = self.sessions.get(&id).is_some_and(|s| s.disconnected);
        if disconnected || !self.connected() {
            self.session_left(id);
        } else {
            self.commands.push(ModelCommand::CloseSession(id));
        }
    }

    /// The session `id` left the live set. When no live session stays, the
    /// session list opens.
    pub(crate) fn session_left(&mut self, id: SessionId) {
        self.session_gone(&id);
        if self.sessions.live().next().is_none()
            && self.views.overlay() != Some(Overlay::SessionList)
        {
            self.open_session_list();
        }
    }

    /// The session `id` left the live set. No overlay opens.
    pub(crate) fn session_gone(&mut self, id: &SessionId) {
        let id = id.clone();
        self.kill_session_commands(&id);
        self.pending_options.remove(&id);
        self.pending_defaults.remove(&id);
        if self.child_view.as_ref() == Some(&id) {
            self.child_view = None;
        }
        if let Some(input) = &self.rename
            && input.session == id
        {
            self.rename = None;
            self.views.close_dialog(Dialog::Rename);
        }
        self.sessions.drop_session(&id);
    }

    // Confirmation.

    pub(crate) fn confirm_yes(&mut self) {
        self.views.close_dialog(Dialog::Confirm);
        let Some(confirmation) = self.confirmation.take() else {
            return;
        };
        match confirmation.action {
            ConfirmAction::Close(id) => {
                if self.sessions.get(&id).is_some() {
                    self.close_session(id);
                }
            }
            ConfirmAction::Delete(id) => self.commands.push(ModelCommand::DeleteSession(id)),
            ConfirmAction::Archive(id) => {
                if self.sessions.get(&id).is_some() {
                    self.commands.push(ModelCommand::ArchiveSession(id));
                }
            }
        }
    }

    pub(crate) fn confirm_no(&mut self) {
        self.views.close_dialog(Dialog::Confirm);
        self.confirmation = None;
    }

    // Delete.

    /// `session.delete` on the selected row of the session list.
    pub(crate) fn delete_action(&mut self) {
        if self.views.overlay() != Some(Overlay::SessionList) {
            return;
        }
        match self.action_target() {
            Target::Stored(stored) => {
                self.confirmation = Some(Confirmation {
                    text: DELETE_QUESTION.to_owned(),
                    action: ConfirmAction::Delete(stored.id),
                });
                self.views.open_dialog(Dialog::Confirm);
            }
            Target::Live(_) => self.say(CLOSE_FIRST.to_owned()),
            Target::None => {}
        }
    }

    /// The agent deleted the stored session `id`, or no longer has it.
    pub(crate) fn session_deleted(&mut self, id: &SessionId) {
        self.forget_stored(id);
    }

    // Archive.

    /// `session.archive` on the selected row of the session list. In the scope
    /// `Archived`, it puts the session back.
    pub(crate) fn archive_action(&mut self) {
        if self.views.overlay() != Some(Overlay::SessionList) {
            return;
        }
        let archived_scope = self.session_list.scope == SessionScope::Archived;
        match self.action_target() {
            Target::Stored(stored) if archived_scope => {
                self.commands
                    .push(ModelCommand::UnarchiveSession(stored.id));
            }
            Target::Stored(stored) => {
                self.commands.push(ModelCommand::ArchiveSession(stored.id));
            }
            Target::Live(place) => {
                let Some(session) = self.sessions.at_place(&place) else {
                    return;
                };
                if session.is_starting() || session.is_loading() {
                    return self.say(NOT_READY.to_owned());
                }
                let text = if session.activity() == Activity::Idle {
                    ARCHIVE_IDLE_QUESTION
                } else {
                    ARCHIVE_BUSY_QUESTION
                };
                self.confirmation = Some(Confirmation {
                    text: text.to_owned(),
                    action: ConfirmAction::Archive(session.id.clone()),
                });
                self.views.open_dialog(Dialog::Confirm);
            }
            Target::None => {}
        }
    }

    /// The agent archived the session `id`, or no longer has it. A live
    /// session left the live set before this event.
    pub(crate) fn session_archived(&mut self, id: &SessionId) {
        self.forget_stored(id);
    }

    /// The agent put the session `id` back, or no longer has it.
    pub(crate) fn session_unarchived(&mut self, id: &SessionId, found: bool) {
        self.session_list.stored.retain(|stored| stored.id != *id);
        if let Some(stored) = self.unarchiving.take_if(|stored| stored.id == *id) {
            if found {
                self.open_stored(stored);
            } else {
                self.say(UNKNOWN_SESSION.to_owned());
            }
        }
    }

    /// `list.accept` on an archived row: put the session back, and then open it.
    pub(crate) fn open_archived(&mut self, stored: StoredSession) {
        if let Some(message) = self.open_blocker() {
            return self.say(message);
        }
        self.commands
            .push(ModelCommand::UnarchiveSession(stored.id.clone()));
        self.unarchiving = Some(stored);
    }

    /// Remove the stored session `id` from the session list and the index.
    fn forget_stored(&mut self, id: &SessionId) {
        self.session_list.stored.retain(|stored| stored.id != *id);
        if let Some(agent) = self.agent_identity() {
            self.session_index.remove(&agent, id);
        }
    }

    // Fork.

    /// `session.fork`: fork the visible session or the selected row.
    pub(crate) fn fork_action(&mut self) {
        self.fork(None);
    }

    /// `view.fork_here`: fork the visible session at the cursor of the item
    /// under the item cursor of the viewer.
    pub(crate) fn fork_here_action(&mut self) {
        let Some(session) = self.on_screen() else {
            return self.say(NO_FORK_POINT.to_owned());
        };
        match crate::transcript::viewer_fork_point(session) {
            Some(point) => self.fork(Some(point)),
            None => self.say(NO_FORK_POINT.to_owned()),
        }
    }

    /// Fork a session. With `at`, the copy ends at the cursor of the item at
    /// that index of the visible session. With none, it is the whole session.
    fn fork(&mut self, at: Option<(usize, ForkPoint)>) {
        let options = self.display_options();
        let (source, cwd, title, items) = match self.action_target() {
            Target::None => return self.say(NO_SESSION.to_owned()),
            Target::Live(place) => {
                let Some(session) = self.sessions.at_place(&place) else {
                    return;
                };
                if let Some(reason) = Self::not_usable(session) {
                    return self.say(reason.to_owned());
                }
                let all = session.timeline.items();
                let kept = match &at {
                    Some((index, point)) if point.position == AnchorPosition::After => {
                        &all[..=*index]
                    }
                    Some((index, _)) => &all[..*index],
                    None => all,
                };
                (
                    session.id.clone(),
                    session
                        .cwd
                        .clone()
                        .unwrap_or_else(|| self.directory.clone()),
                    session_title(session, options),
                    Some(kept.to_vec()),
                )
            }
            Target::Stored(stored) => {
                let title = stored_session_title(&stored, options);
                (stored.id, stored.cwd, title, None)
            }
        };
        if let Some(message) = self.live_limit_message() {
            return self.say(message);
        }
        if self.views.overlay() == Some(Overlay::SessionList) {
            self.close_overlay();
        }
        if at.is_some() && self.views.overlay() == Some(Overlay::TranscriptViewer) {
            self.close_overlay();
        }
        let local = self.sessions.start(
            cwd.clone(),
            self.additional_dirs.clone(),
            &self.settings.transcript,
        );
        if let Some(fork) = self.sessions.starting_mut(local) {
            if at.is_some() {
                fork.fork_source = Some(source.clone());
            }
            let note = match items {
                Some(items) => {
                    for item in items {
                        match item {
                            // A child session belongs to the source.
                            Item::Subagent(_) => {}
                            Item::ToolCall(mut call) if !call.status.is_final() => {
                                call.status = ToolStatus::Stopped;
                                fork.timeline.push(Item::ToolCall(call));
                            }
                            item => {
                                fork.timeline.push(item);
                            }
                        }
                    }
                    if at.is_some() {
                        format!("Forked from {title} at this point")
                    } else {
                        format!("Forked from {title}")
                    }
                }
                None => format!("Forked from {title}. {EARLIER_HIDDEN}."),
            };
            fork.timeline.push(Item::Note(Note {
                kind: NoteKind::Information,
                text: note,
            }));
        }
        self.setup_failure = None;
        self.commands.push(ModelCommand::ForkSession {
            local,
            id: source,
            cwd,
            additional_directories: self.additional_dirs.clone(),
            cursor: at.map(|(_, point)| point.cursor),
        });
    }

    // Rename.

    /// `session.rename`: with an argument, send it as the title. With none,
    /// open the input.
    pub(crate) fn rename_action(&mut self, argument: &str) {
        let (id, current) = match self.action_target() {
            Target::None => return self.say(NO_SESSION.to_owned()),
            Target::Live(place) => {
                let Some(session) = self.sessions.at_place(&place) else {
                    return;
                };
                if let Some(reason) = Self::not_usable(session) {
                    return self.say(reason.to_owned());
                }
                (session.id.clone(), session.title.clone())
            }
            Target::Stored(stored) => (stored.id, stored.title),
        };
        let title = argument.trim();
        if !title.is_empty() {
            self.commands.push(ModelCommand::SetTitle {
                session: id,
                title: safe_text(title),
            });
            return;
        }
        let mut draft = Draft::default();
        draft.replace_text(&safe_text(current.as_deref().unwrap_or_default()));
        self.rename = Some(RenameInput { session: id, draft });
        self.views.open_dialog(Dialog::Rename);
    }

    /// Run an action in the rename input. Return `false` for an action that
    /// the input does not take.
    pub(crate) fn run_rename(&mut self, id: &str) -> bool {
        if matches!(
            id,
            action::CANCEL_OR_QUIT | action::QUIT | action::REDRAW | action::SUSPEND
        ) {
            return false;
        }
        if self.rename.is_none() {
            return false;
        }
        match id {
            "edit.yank" => return self.rename_yank(),
            "edit.yank_cycle" => return self.rename_yank_cycle(),
            _ => {}
        }
        let Some(input) = self.rename.as_mut() else {
            return false;
        };
        let draft = &mut input.draft;
        let killed = match id {
            "prompt.submit" => {
                let title = draft.text().trim().to_owned();
                let session = input.session.clone();
                self.close_rename();
                if !title.is_empty() {
                    self.commands.push(ModelCommand::SetTitle {
                        session,
                        title: safe_text(&title),
                    });
                }
                None
            }
            "app.interrupt" => {
                self.close_rename();
                None
            }
            "edit.char_left" => {
                draft.char_left();
                None
            }
            "edit.char_right" => {
                draft.char_right();
                None
            }
            "edit.word_left" => {
                draft.word_left();
                None
            }
            "edit.word_right" => {
                draft.word_right();
                None
            }
            "edit.line_start" => {
                draft.line_start();
                None
            }
            "edit.line_end" => {
                draft.line_end();
                None
            }
            "edit.delete_back" => {
                draft.delete_back();
                None
            }
            "edit.delete_forward" | "edit.delete_forward_or_quit" => {
                draft.delete_forward();
                None
            }
            // A kill goes to the kill ring of the composer.
            "edit.delete_word_back" => draft.delete_word_back(),
            "edit.delete_word_forward" => draft.delete_word_forward(),
            "edit.kill_line_end" => draft.kill_line_end(),
            "edit.kill_line_start" => draft.kill_line_start(),
            "edit.undo" => {
                draft.undo();
                None
            }
            "edit.redo" => {
                draft.redo();
                None
            }
            // Each other action of the composer does nothing in one line.
            _ => None,
        };
        self.kill(killed);
        true
    }

    /// `edit.yank` in the rename input: insert the newest kill.
    fn rename_yank(&mut self) -> bool {
        let entry = self.kill_ring.get(0).cloned();
        let Some(input) = self.rename.as_mut() else {
            return false;
        };
        let Some(entry) = entry else {
            input.draft.break_run();
            return true;
        };
        let (start, end) = input.draft.insert_fragment(&entry);
        self.yank = Some(Yank {
            index: 0,
            start,
            end,
        });
        true
    }

    /// `edit.yank_cycle` in the rename input: replace the last yank with the
    /// next older kill.
    fn rename_yank_cycle(&mut self) -> bool {
        let previous = self.previous_yank;
        let count = self.kill_ring.len().max(1);
        let next = previous.and_then(|p| {
            let index = (p.index + 1) % count;
            self.kill_ring
                .get(index)
                .cloned()
                .map(|entry| (p, index, entry))
        });
        let Some(input) = self.rename.as_mut() else {
            return false;
        };
        match next {
            Some((previous, index, entry)) => {
                let (start, end) =
                    input
                        .draft
                        .replace_with_fragment(previous.start, previous.end, &entry);
                self.yank = Some(Yank { index, start, end });
            }
            None => input.draft.break_run(),
        }
        true
    }

    /// Type one character, or paste text, into the rename input.
    pub(crate) fn rename_insert(&mut self, text: &str) {
        if let Some(input) = self.rename.as_mut() {
            for c in text.chars().filter(|c| !matches!(c, '\n' | '\r')) {
                input.draft.insert_char(c);
            }
        }
    }

    fn close_rename(&mut self) {
        self.rename = None;
        self.views.close_dialog(Dialog::Rename);
    }

    /// The agent set the title of a live or stored session.
    pub(crate) fn title_set(&mut self, id: &SessionId, title: Option<String>) {
        let title = title.map(|t| safe_text(&t));
        for stored in &mut self.session_list.stored {
            if stored.id == *id {
                stored.title.clone_from(&title);
            }
        }
        if let Some(session) = self.sessions.get_mut(id) {
            session.title.clone_from(&title);
            self.index_session(id);
        } else if let Some(agent) = self.agent_identity() {
            self.session_index.set_title(&agent, id, title);
        }
    }

    // Open.

    /// `list.accept` on a stored row: open the session in its own directory.
    pub(crate) fn open_stored(&mut self, stored: StoredSession) {
        if let Some(message) = self.open_blocker() {
            return self.say(message);
        }
        let opening = Opening {
            return_to: self.sessions.visible_at(),
            title: stored.title.clone(),
        };
        self.opening.insert(stored.id.clone(), opening);
        self.close_overlay();
        self.commands.push(ModelCommand::OpenSession {
            id: stored.id,
            cwd: stored.cwd,
            additional_directories: self.additional_dirs.clone(),
        });
    }

    /// The reason that a stored session cannot open now.
    fn open_blocker(&self) -> Option<String> {
        if !self.connected() {
            return Some(NOT_CONNECTED.to_owned());
        }
        if let Some(message) = self.live_limit_message() {
            return Some(message);
        }
        if !self.abilities.load_session && !self.abilities.resume_session {
            return Some(CANNOT_OPEN.to_owned());
        }
        None
    }

    /// The open request of `id` is out: the loading session shows.
    pub(crate) fn loading(&mut self, id: &SessionId) {
        if let Some(opening) = self.opening.get(id) {
            let title = opening.title.clone();
            self.sessions.show(id);
            self.child_view = None;
            self.mention.active = None;
            // The title comes from the entry of the session in the list,
            // until the agent sends one.
            if let Some(session) = self.sessions.get_mut(id) {
                session.title = title.map(|t| safe_text(&t));
            }
            if !self.abilities.load_session
                && let Some(session) = self.sessions.get_mut(id)
            {
                // A resume gives no history.
                session.timeline.push(Item::Note(Note {
                    kind: NoteKind::Information,
                    text: EARLIER_HIDDEN.to_owned(),
                }));
            }
        }
        self.index_session(id);
    }

    /// The open request of `id` failed with no replay.
    pub(crate) fn open_failed(&mut self, id: SessionId, text: &str, unknown: bool) {
        let return_to = self.opening.remove(&id).and_then(|o| o.return_to);
        self.session_left(id.clone());
        if let Some(place) = return_to
            && self.sessions.select_place(place)
            && self.views.overlay() == Some(Overlay::SessionList)
        {
            self.close_overlay();
        }
        if unknown {
            self.forget_stored(&id);
            self.say(UNKNOWN_SESSION.to_owned());
        } else {
            self.say(safe_text(text));
        }
    }

    /// The open request of `id` failed in the replay.
    pub(crate) fn history_cut(&mut self, text: &str) {
        self.say(safe_text(text));
    }

    /// The agent process ended: each loading session keeps its replay as a
    /// history that is not complete.
    pub(crate) fn cut_loading_sessions(&mut self) {
        self.opening.clear();
        for id in self.sessions.loading_ids() {
            self.sessions.apply(
                SessionEvent::HistoryCut {
                    id,
                    text: HISTORY_CUT.to_owned(),
                },
                self.clock(),
                &self.settings.transcript,
            );
        }
    }

    // Additional directories.

    /// After the handshake: note once in the first session when the agent
    /// takes no more directories.
    pub(crate) fn note_additional_directories(&mut self) {
        if self.additional_dirs.is_empty()
            || self.abilities.additional_directories
            || self.directories_noted
        {
            return;
        }
        self.directories_noted = true;
        let note = model::Note {
            kind: NoteKind::Warning,
            text: NO_MORE_DIRECTORIES.to_owned(),
        };
        // A starting session keeps its notes when it is ready.
        match self.sessions.visible_mut() {
            Some(session) => {
                session.timeline.push(Item::Note(note));
            }
            None => self.pending_session_notes.push(note),
        }
    }

    // The local session index.

    /// Write the entry of the live session `id` in the local index.
    pub(crate) fn index_session(&mut self, id: &SessionId) {
        let Some(agent) = self.agent_identity() else {
            return;
        };
        let Some(session) = self.sessions.get(id) else {
            return;
        };
        if session.parent.is_some() || id.0.is_empty() {
            return;
        }
        let title = session
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .or_else(|| first_user_message_line(session));
        let entry = SessionEntry {
            agent,
            id: id.clone(),
            cwd: session
                .cwd
                .clone()
                .unwrap_or_else(|| self.directory.clone()),
            title,
            updated_at: session.last_activity.unwrap_or_else(SystemTime::now),
            first_prompt: first_user_message_line(session),
            messages: Some(
                session
                    .timeline
                    .items()
                    .iter()
                    .filter(|item| {
                        matches!(
                            item,
                            Item::Message(message)
                                if matches!(message.kind, MessageKind::User | MessageKind::Agent)
                        )
                    })
                    .count(),
            ),
        };
        self.session_index.write(entry);
    }

    /// Fill the stored rows of the session list from the local index, when
    /// the agent cannot list sessions.
    pub(crate) fn stored_from_index(&mut self) {
        if self.abilities.list_sessions || self.session_list.scope == SessionScope::Archived {
            return;
        }
        let Some(agent) = self.agent_identity() else {
            return;
        };
        let cwd = (self.session_list.scope == SessionScope::ThisDirectory)
            .then(|| self.effective_run_dir());
        self.session_list.stored = self.session_index.stored(&agent, cwd.as_deref());
    }
}

/// The most sessions that `--continue` reads from the agent.
const CONTINUE_LIMIT: usize = 1000;
/// The note of the new session when `--continue` finds no session.
const NO_EARLIER_SESSION: &str = "No earlier session in this directory";

/// Which session `lott` opens after the first handshake.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StartSession {
    /// A new session.
    #[default]
    New,
    /// The newest stored session of the directory of the run.
    Continue,
    /// The stored session with that ID, or the session list with no ID.
    Resume(Option<String>),
}

/// The session that gets the text of `--prompt`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PromptTarget {
    /// The first new session.
    New,
    /// The stored session with that ID, or the first stored session that opens.
    Stored(Option<SessionId>),
}

/// The text of `--prompt` that waits for its session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FirstPrompt {
    pub text: String,
    pub target: PromptTarget,
}

/// The read of the pages of `session/list` for `--continue`.
#[derive(Debug, Default)]
pub(crate) struct ContinueScan {
    count: usize,
    newest: Option<StoredSession>,
}

impl ContinueScan {
    fn add(&mut self, stored: StoredSession) {
        self.count += 1;
        // A session with no time is the oldest. The first of equal times stays.
        if self
            .newest
            .as_ref()
            .is_none_or(|best| stored.updated_at > best.updated_at)
        {
            self.newest = Some(stored);
        }
    }
}

/// The word of a command line that a POSIX shell reads as one word.
fn shell_quote(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

impl State {
    /// Set the session that `lott` opens after the first handshake, and the
    /// text of `--prompt`.
    pub fn set_start_session(&mut self, start: StartSession, prompt: Option<String>) {
        let target = match &start {
            StartSession::New => PromptTarget::New,
            StartSession::Continue => PromptTarget::Stored(None),
            StartSession::Resume(id) => PromptTarget::Stored(id.as_deref().map(SessionId::from)),
        };
        self.first_prompt = prompt.map(|text| FirstPrompt { text, target });
        self.session_start = start;
    }

    /// Set the words of the agent part of the command line of the run, for
    /// the resume hint at the exit.
    pub fn set_agent_words(&mut self, words: Vec<String>) {
        self.agent_words = words;
    }

    /// After the first handshake with no live session: open the session that
    /// the command line chose.
    pub(crate) fn begin_first_session(&mut self) {
        // An agent that offers no sessions gets no session request.
        if self.abilities.no_sessions {
            return;
        }
        match std::mem::take(&mut self.session_start) {
            StartSession::New => self.start_session(),
            StartSession::Continue => {
                if self.abilities.list_sessions {
                    self.continue_scan = Some(ContinueScan::default());
                    self.commands.push(ModelCommand::ListSessions {
                        cwd: Some(self.effective_run_dir()),
                        cursor: None,
                        archived: false,
                    });
                } else {
                    let stored = self
                        .agent_identity()
                        .map(|agent| {
                            self.session_index
                                .stored(&agent, Some(&self.effective_run_dir()))
                        })
                        .unwrap_or_default();
                    self.continue_pick(stored);
                }
            }
            StartSession::Resume(None) => {
                self.resume_list = true;
                self.open_session_list();
            }
            StartSession::Resume(Some(id)) => {
                let id = SessionId::from(id);
                let known = self
                    .agent_identity()
                    .and_then(|agent| self.session_index.cwd_of(&agent, &id));
                let cwd = known.unwrap_or_else(|| self.effective_run_dir());
                self.open_at_start(StoredSession {
                    id,
                    cwd,
                    title: None,
                    updated_at: None,
                });
            }
        }
    }

    /// A page of `session/list` for `--continue` arrived.
    pub(crate) fn continue_page(&mut self, sessions: Vec<StoredSession>, next: Option<String>) {
        let Some(scan) = self.continue_scan.as_mut() else {
            return;
        };
        for stored in sessions.into_iter().take(CONTINUE_LIMIT - scan.count) {
            scan.add(stored);
        }
        if let Some(cursor) = next
            && scan.count < CONTINUE_LIMIT
        {
            self.commands.push(ModelCommand::ListSessions {
                cwd: Some(self.effective_run_dir()),
                cursor: Some(cursor),
                archived: false,
            });
            return;
        }
        let scan = self.continue_scan.take().unwrap_or_default();
        self.continue_pick(scan.newest.into_iter().collect());
    }

    /// The read of `session/list` for `--continue` failed.
    pub(crate) fn continue_failed(&mut self, text: &str) {
        self.continue_scan = None;
        self.first_prompt = None;
        self.new_session_with_note(NoteKind::Warning, safe_text(text));
    }

    fn continue_pick(&mut self, mut stored: Vec<StoredSession>) {
        let newest = stored
            .drain(..)
            .fold(None::<StoredSession>, |best, next| match best {
                Some(best) if best.updated_at >= next.updated_at => Some(best),
                _ => Some(next),
            });
        match newest {
            Some(stored) => self.open_at_start(stored),
            None => {
                self.first_prompt = None;
                self.new_session_with_note(NoteKind::Information, NO_EARLIER_SESSION.to_owned());
            }
        }
    }

    /// Open a stored session as the first session of the run.
    fn open_at_start(&mut self, stored: StoredSession) {
        if !self.abilities.load_session && !self.abilities.resume_session {
            self.first_prompt = None;
            return self.new_session_with_note(NoteKind::Warning, CANNOT_OPEN.to_owned());
        }
        if let Some(prompt) = &mut self.first_prompt {
            prompt.target = PromptTarget::Stored(Some(stored.id.clone()));
        }
        self.start_open = Some(stored.id.clone());
        self.opening.insert(
            stored.id.clone(),
            Opening {
                return_to: None,
                title: stored.title.clone(),
            },
        );
        self.commands.push(ModelCommand::OpenSession {
            id: stored.id,
            cwd: stored.cwd,
            additional_directories: self.additional_dirs.clone(),
        });
    }

    /// The open request of the first session failed with no replay: a new
    /// session replaces it, with a note and no footer message.
    pub(crate) fn start_open_failed(&mut self, id: &SessionId, text: &str, unknown: bool) {
        self.start_open = None;
        self.first_prompt = None;
        self.opening.remove(id);
        self.sessions.drop_session(id);
        let note = if unknown {
            self.forget_stored(id);
            UNKNOWN_SESSION.to_owned()
        } else {
            safe_text(text)
        };
        self.new_session_with_note(NoteKind::Warning, note);
    }

    fn new_session_with_note(&mut self, kind: NoteKind, text: String) {
        self.start_session();
        if let Some(session) = self.sessions.visible_mut() {
            session.timeline.push(Item::Note(Note { kind, text }));
        }
    }

    /// The session list of `--resume` closed with no session: make one.
    pub(crate) fn resume_list_closed(&mut self) {
        if self.resume_list
            && self.opening.is_empty()
            && self.sessions.live().next().is_none()
            && self.views.overlay() != Some(Overlay::SessionList)
        {
            self.resume_list = false;
            self.first_prompt = None;
            self.start_session();
        }
    }

    /// A session is ready: queue the text of `--prompt` once for its session.
    pub(crate) fn queue_first_prompt(&mut self, id: &SessionId, started: bool) {
        let matches = self
            .first_prompt
            .as_ref()
            .is_some_and(|prompt| match &prompt.target {
                PromptTarget::New => started,
                PromptTarget::Stored(only) => !started && only.as_ref().is_none_or(|o| o == id),
            });
        if !matches {
            return;
        }
        let prompt = self.first_prompt.take().expect("checked above");
        if let Some(session) = self.sessions.get_mut(id) {
            session.enqueue_back(vec![ContentBlock::Text(prompt.text)], None);
        }
    }

    /// The agent exited and started again: the last visible session opens
    /// again, and the other sessions leave the live set.
    pub(crate) fn take_disconnected_visible(&mut self) -> Option<SavedSession> {
        let saved = self
            .sessions
            .visible()
            .filter(|s| !s.is_starting() && s.disconnected)
            .map(|s| self.save_session(s))?;
        self.opening.clear();
        self.sessions.clear();
        Some(saved)
    }

    pub(crate) fn save_session(&self, s: &Session) -> SavedSession {
        SavedSession {
            id: s.id.clone(),
            cwd: s.cwd.clone().unwrap_or_else(|| self.directory.clone()),
            additional_directories: s.additional_directories.clone().unwrap_or_default(),
            timeline: s.timeline.clone(),
            draft: s.draft.clone(),
            queue: s.queue.clone(),
            title: s.title.clone(),
        }
    }

    /// The lines that `lott` writes to standard output after the terminal
    /// restore of an exit with status 0.
    pub fn exit_lines(&self) -> Vec<String> {
        if !self.settings.exit.print_resume_hint
            || (!self.abilities.load_session && !self.abilities.resume_session)
        {
            return Vec::new();
        }
        let agent: Vec<String> = self.agent_words.iter().map(|w| shell_quote(w)).collect();
        let options = self.display_options();
        self.sessions
            .live()
            .filter(|s| s.parent.is_none() && !s.is_starting() && !s.id.0.is_empty())
            .filter(|s| {
                s.timeline.items().iter().any(
                    |item| matches!(item, Item::Message(m) if m.kind == model::MessageKind::User),
                )
            })
            .map(|s| {
                let mut line = format!("lott --resume {}", shell_quote(&s.id.0));
                for word in &agent {
                    line.push(' ');
                    line.push_str(word);
                }
                line.push_str("  # ");
                line.push_str(&session_title(s, options));
                line
            })
            .collect()
    }
}
