//! The model of the sessions: sessions, entities, updates, activity and timeline items.
//!
//! The model has the shape of ACP v2. An adapter maps the messages of its
//! protocol version to [`SessionEvent`] values. The model holds no protocol
//! type and does no input or output.
//!
//! Each entity has the key (session, kind, ID). An update for an unknown key
//! makes the entity. An update for a known key changes it in place. Each field
//! of an update is a [`Field`]: keep, cleared or a value.

mod content;
mod field;
mod session;
mod timeline;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub use content::{
    CompactionId, ContentBlock, MessageId, PlanId, PromptContent, PromptId, RequestId,
    ResourceBody, SessionId, TerminalId, ToolCallId,
};
pub use field::Field;
pub(crate) use session::complete_question;
pub use session::{
    Activity, AdvertisedCommand, BackgroundWork, ChildState, Choice, CompactionUpdate,
    ConfigOption, ConfigValue, ContextUse, Cost, EntryStatus, FieldKind, FormField, FormSchema,
    FormValue, OptionKind, PendingRequest, PermissionOption, Plan, PlanEntry, Priority, Question,
    QuestionMode, ReportedState, RequestKind, SelectGroup, SelectValue, Session,
    SessionMessageUpdate, SessionUpdate, StateReport, StopReason, SubagentUpdate, Terminal,
    TerminalExit, TerminalSize, TerminalUpdate, TokenUse, ToolCallUpdate, TurnEnd, TurnError,
};
pub use timeline::{
    Compaction, CompactionStatus, Diff, Item, ItemKey, Location, Message, MessageKind, Note,
    NoteKind, Notice, PermissionOutcome, SentPrompt, SessionMessage, Severity, ShellCommand,
    Timeline, ToolCall, ToolContent, ToolKind, ToolStatus,
};

/// A change of the sessions.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionEvent {
    /// A session is live: created, loaded, resumed or forked.
    Opened {
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
    },
    /// A session and its child sessions are no longer live.
    Closed { id: SessionId },
    /// An update of a session.
    Update {
        session: SessionId,
        /// The clock time when the update arrived. `None` in a replay.
        time: Option<SystemTime>,
        update: SessionUpdate,
    },
}

/// The live sessions and their child sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sessions {
    sessions: HashMap<SessionId, Session>,
    /// The live sessions that are not child sessions, in the order of their start.
    live: Vec<SessionId>,
}

impl Sessions {
    /// The session with this ID: a live session or a child session.
    pub fn get(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    /// The live sessions that are not child sessions, in the order of their start.
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.live.iter().filter_map(|id| self.sessions.get(id))
    }

    /// The first live session, for mutation by [`crate::State`].
    pub(crate) fn visible_mut(&mut self) -> Option<&mut Session> {
        let id = self.live.first()?;
        self.sessions.get_mut(id)
    }

    /// The child sessions of a session, in the order of their announcement.
    pub fn children(&self, id: &SessionId) -> impl Iterator<Item = &Session> {
        let items = self.get(id).map_or(&[][..], |s| s.timeline.items());
        items.iter().filter_map(|item| match item {
            Item::Subagent(child) => self.sessions.get(child),
            _ => None,
        })
    }

    /// The working directory of a session. A child session with no directory
    /// of its own has the directory of its parent.
    pub fn working_directory(&self, id: &SessionId) -> Option<&Path> {
        let session = self.get(id)?;
        match (&session.cwd, &session.parent) {
            (Some(cwd), _) => Some(cwd),
            (None, Some(parent)) => self.working_directory(parent),
            (None, None) => None,
        }
    }

    /// The additional directories of a session. A child session with none of
    /// its own has those of its parent.
    pub fn additional_directories(&self, id: &SessionId) -> &[PathBuf] {
        let Some(session) = self.get(id) else {
            return &[];
        };
        match (&session.additional_directories, &session.parent) {
            (Some(directories), _) => directories,
            (None, Some(parent)) => self.additional_directories(parent),
            (None, None) => &[],
        }
    }

    pub(crate) fn apply(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::Opened {
                id,
                cwd,
                additional_directories,
            } => {
                if !self.live.contains(&id) {
                    self.live.push(id.clone());
                }
                let session = Session::live(id.clone(), cwd, additional_directories);
                self.sessions.insert(id, session);
            }
            SessionEvent::Closed { id } => self.close(&id),
            SessionEvent::Update {
                session,
                time,
                update,
            } => self.update(session, time, update),
        }
    }

    /// Remove a session and each session below it.
    fn close(&mut self, id: &SessionId) {
        let children: Vec<SessionId> = self.children(id).map(|child| child.id.clone()).collect();
        for child in &children {
            self.close(child);
        }
        self.sessions.remove(id);
        self.live.retain(|live| live != id);
    }

    fn update(&mut self, id: SessionId, time: Option<SystemTime>, update: SessionUpdate) {
        // An update for a session that `lott` does not know changes nothing.
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        // An information update sets the time with its own field only. Without
        // the field, the time stays.
        let own_time = matches!(update, SessionUpdate::Info { .. });
        if !own_time && time.is_some() {
            session.last_activity = time;
        }
        match update {
            SessionUpdate::Subagent(update) => self.subagent(id, *update, time),
            update => session.apply(update, time),
        }
    }

    /// The first announcement makes the child session and its Subagent item
    /// at the end of the parent timeline. A later one changes them in place.
    fn subagent(&mut self, parent: SessionId, update: SubagentUpdate, time: Option<SystemTime>) {
        let child = update.session;
        if child == parent {
            return;
        }
        if let Some(parent_session) = self.sessions.get_mut(&parent) {
            parent_session
                .timeline
                .upsert(ItemKey::Subagent(child.clone()), || {
                    Item::Subagent(child.clone())
                });
        }
        let session = self
            .sessions
            .entry(child.clone())
            .or_insert_with(|| Session::child(child, parent));
        update.title.apply(&mut session.title);
        update.description.apply(&mut session.description);
        update.can_cancel.apply_or(&mut session.can_cancel, false);
        match update.state {
            Field::Keep => {}
            Field::Clear => session.state(ReportedState::Unknown, None, time),
            Field::Value(state) => session.state(state.state, state.stop_reason, time),
        }
        update.cwd.apply(&mut session.cwd);
        update
            .additional_directories
            .apply(&mut session.additional_directories);
    }
}
