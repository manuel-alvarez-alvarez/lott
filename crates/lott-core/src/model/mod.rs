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
mod shell;
mod timeline;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

pub use content::{
    CompactionId, ContentBlock, MessageId, PlanId, PromptContent, PromptId, RequestId,
    ResourceBody, SessionId, TerminalId, ToolCallId, timeline_prompt_content,
};
pub use field::Field;
pub use session::{
    Activity, AdvertisedCommand, BackgroundWork, ChildState, Choice, CompactionUpdate,
    ConfigOption, ConfigValue, ContextUse, Cost, EntryStatus, FieldKind, FormField, FormSchema,
    FormValue, OptionKind, PendingRequest, PermissionOption, Plan, PlanEntry, Priority, Question,
    QuestionMode, ReportedState, RequestKind, SelectGroup, SelectValue, Session,
    SessionMessageUpdate, SessionUpdate, Setup, StateReport, StopReason, SubagentUpdate, Terminal,
    TerminalExit, TerminalSize, TerminalUpdate, TokenUse, ToolCallUpdate, TurnEnd, TurnError,
};
pub(crate) use session::{DeferredTurnEnd, SendingPrompt, complete_question};
pub use shell::{
    CUT_LINE, DROPPED_LINE, KEPT_OUTPUT_BYTES, ShellCommand, ShellEvent, ShellExit, ShellOutput,
    ShellRequest, ShellState, format_duration,
};
pub use timeline::{
    Compaction, CompactionStatus, Diff, Item, ItemKey, Location, Message, MessageKind, Note,
    NoteKind, Notice, PermissionOutcome, SentPrompt, SessionMessage, Severity, Timeline, ToolCall,
    ToolContent, ToolKind, ToolStatus,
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
    /// The agent answered `session/new` with the session `id`. The starting
    /// session `local` is ready under that ID.
    Started {
        local: LocalId,
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
        /// The initial config options from the `session/new` response.
        config_options: Vec<ConfigOption>,
    },
    /// The agent answered `session/new` or `session/fork` with an error.
    SetupFailed {
        /// The starting session that ends. `None`: the oldest.
        local: Option<LocalId>,
        /// The error for the user.
        text: String,
        /// The error says that the agent needs a login.
        login: bool,
    },
    /// A session and its child sessions are no longer live.
    Closed { id: SessionId },
    /// A session started loading/replaying its history (`session/load` or `session/resume`).
    LoadStarted { id: SessionId },
    /// The setup/load response arrived: the session finished loading and follows its end.
    Loaded { id: SessionId },
    /// An update of a session.
    Update {
        session: SessionId,
        /// The clock time when the update arrived. `None` in a replay.
        time: Option<SystemTime>,
        update: SessionUpdate,
    },
}

/// The local name of a session whose setup request is open. The agent knows
/// no such name, so it cannot match the ID of another session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LocalId(pub u64);

/// The place of a live session: a starting session or a ready one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Starting(LocalId),
    Ready(SessionId),
}

/// The live sessions and their child sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sessions {
    /// The ready sessions and the child sessions.
    sessions: HashMap<SessionId, Session>,
    /// The sessions whose setup request is open. Their `id` is empty.
    starting: HashMap<LocalId, Session>,
    /// The live sessions that are not child sessions, in the order of their start.
    live: Vec<Place>,
    /// The session that the main screen shows. `None`: the first live session.
    visible: Option<Place>,
    /// The count of the local IDs that starting sessions took.
    local_ids: u64,
}

impl Sessions {
    /// The session with this ID: a live session or a child session.
    pub fn get(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    /// Each session, ready or starting, for mutation by [`crate::State`].
    pub(crate) fn all_mut(&mut self) -> impl Iterator<Item = &mut Session> {
        self.sessions.values_mut().chain(self.starting.values_mut())
    }

    /// Each session, ready or starting.
    pub fn all(&self) -> impl Iterator<Item = &Session> {
        self.sessions.values().chain(self.starting.values())
    }

    /// The session with this ID, for mutation by [`crate::State`].
    pub(crate) fn get_mut(&mut self, id: &SessionId) -> Option<&mut Session> {
        self.sessions.get_mut(id)
    }

    /// Pause the queue of each live session when the connection fails.
    pub(crate) fn disconnect_all(&mut self) {
        for session in self.sessions.values_mut() {
            if session.parent.is_none() {
                session.disconnect();
            }
        }
        for session in self.starting.values_mut() {
            session.disconnect();
        }
    }

    fn at(&self, place: &Place) -> Option<&Session> {
        match place {
            Place::Starting(local) => self.starting.get(local),
            Place::Ready(id) => self.sessions.get(id),
        }
    }

    /// The live sessions that are not child sessions, in the order of their start.
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.live.iter().filter_map(|place| self.at(place))
    }

    /// The session that the main screen shows.
    pub fn visible(&self) -> Option<&Session> {
        self.visible_place().and_then(|place| self.at(place))
    }

    fn visible_place(&self) -> Option<&Place> {
        self.visible
            .as_ref()
            .filter(|place| self.live.contains(place))
            .or(self.live.first())
    }

    /// The visible session, for mutation by [`crate::State`].
    pub(crate) fn visible_mut(&mut self) -> Option<&mut Session> {
        match self.visible_place()?.clone() {
            Place::Starting(local) => self.starting.get_mut(&local),
            Place::Ready(id) => self.sessions.get_mut(&id),
        }
    }

    /// Mutable iterator over all ready and starting live sessions.
    pub(crate) fn live_mut(&mut self) -> impl Iterator<Item = &mut Session> {
        self.sessions.values_mut().chain(self.starting.values_mut())
    }

    /// Make a starting session. It is the visible session at once.
    pub(crate) fn start(
        &mut self,
        cwd: PathBuf,
        additional: Vec<PathBuf>,
        transcript_defaults: &crate::settings::Transcript,
    ) -> LocalId {
        self.local_ids += 1;
        let local = LocalId(self.local_ids);
        let before = self.visible_place().cloned();
        let mut starting = Session::starting(cwd, additional, before);
        starting.transcript = crate::transcript::TranscriptView::new(
            transcript_defaults.thoughts,
            transcript_defaults.detail,
        );
        self.starting.insert(local, starting);
        self.live.push(Place::Starting(local));
        self.visible = Some(Place::Starting(local));
        local
    }

    /// The oldest live session that waits for its setup response.
    fn oldest_starting(&self) -> Option<LocalId> {
        self.live.iter().find_map(|place| match place {
            Place::Starting(local) => Some(*local),
            Place::Ready(_) => None,
        })
    }

    /// End the starting session `local`, or the oldest one. The session that
    /// was visible before shows again.
    pub(crate) fn fail_setup(&mut self, local: Option<LocalId>) -> Option<Session> {
        let local = local.or_else(|| self.oldest_starting())?;
        let failed = self.starting.remove(&local)?;
        let place = Place::Starting(local);
        let was_visible = self.visible_place() == Some(&place);
        self.live.retain(|live| *live != place);
        if was_visible {
            self.visible = match &failed.setup {
                Setup::Starting { return_to } => return_to.clone(),
                Setup::Ready | Setup::ApplyingDefaults | Setup::Loading => None,
            };
        }
        Some(failed)
    }

    /// Drop each starting session. The agent that would answer is gone.
    pub(crate) fn drop_starting(&mut self) -> Vec<Session> {
        std::iter::from_fn(|| self.fail_setup(None)).collect()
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

    pub(crate) fn apply(
        &mut self,
        event: SessionEvent,
        now: Instant,
        transcript_defaults: &crate::settings::Transcript,
    ) {
        match event {
            SessionEvent::Opened {
                id,
                cwd,
                additional_directories,
            } => {
                let local = self.oldest_starting();
                self.open(
                    local,
                    id,
                    cwd,
                    additional_directories,
                    Vec::new(),
                    transcript_defaults,
                );
            }
            SessionEvent::Started {
                local,
                id,
                cwd,
                additional_directories,
                config_options,
            } => {
                let local = self.starting.contains_key(&local).then_some(local);
                self.open(
                    local,
                    id,
                    cwd,
                    additional_directories,
                    config_options,
                    transcript_defaults,
                );
            }
            SessionEvent::SetupFailed { local, .. } => {
                self.fail_setup(local);
            }
            SessionEvent::Closed { id } => self.close(&id),
            SessionEvent::LoadStarted { id } => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.setup = Setup::Loading;
                }
            }
            SessionEvent::Loaded { id } => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.setup = Setup::Ready;
                    session.transcript.follow();
                }
            }
            SessionEvent::Update {
                session,
                time,
                update,
            } => self.update(session, time, update, now),
        }
    }

    /// A session is live under `id`. It takes the place of the starting
    /// session `local`, when there is one.
    fn open(
        &mut self,
        local: Option<LocalId>,
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
        config_options: Vec<ConfigOption>,
        transcript_defaults: &crate::settings::Transcript,
    ) {
        let mut session = Session::live(id.clone(), cwd, additional_directories);
        session.config_options = config_options;
        session.transcript = crate::transcript::TranscriptView::new(
            transcript_defaults.thoughts,
            transcript_defaults.detail,
        );
        let ready = Place::Ready(id.clone());
        let known = self.live.contains(&ready);
        match local.and_then(|local| self.starting.remove(&local).map(|s| (local, s))) {
            Some((local, starting)) => {
                // The response to the setup request names the session.
                session.draft = starting.draft;
                session.queue = starting.queue;
                session.queue_drafts = starting.queue_drafts;
                session.queue_paused = starting.queue_paused;
                session.transcript = starting.transcript;
                // The `!` commands that started during the setup stay.
                session.shell_chips = starting.shell_chips;
                for item in starting.timeline.items() {
                    if let Item::ShellCommand(_) = item {
                        session.timeline.push(item.clone());
                    }
                }
                let old = Place::Starting(local);
                if known {
                    self.live.retain(|live| *live != old);
                } else {
                    for live in &mut self.live {
                        if *live == old {
                            *live = ready.clone();
                        }
                    }
                }
                // Nothing may name the old place after this.
                if self.visible.as_ref() == Some(&old) {
                    self.visible = Some(ready.clone());
                }
                for other in self.starting.values_mut() {
                    if let Setup::Starting { return_to } = &mut other.setup
                        && return_to.as_ref() == Some(&old)
                    {
                        *return_to = Some(ready.clone());
                    }
                }
            }
            None if !known => self.live.push(ready),
            None => {}
        }
        self.sessions.insert(id, session);
    }

    /// Remove a session and each session below it.
    fn close(&mut self, id: &SessionId) {
        let children: Vec<SessionId> = self.children(id).map(|child| child.id.clone()).collect();
        for child in &children {
            self.close(child);
        }
        self.sessions.remove(id);
        let place = Place::Ready(id.clone());
        self.live.retain(|live| *live != place);
        if self.visible.as_ref() == Some(&place) {
            self.visible = None;
        }
    }

    fn update(
        &mut self,
        id: SessionId,
        time: Option<SystemTime>,
        update: SessionUpdate,
        now: Instant,
    ) {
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
            SessionUpdate::Subagent(update) => self.subagent(id, *update, time, now),
            update => session.apply(update, time, now),
        }
    }

    /// The first announcement makes the child session and its Subagent item
    /// at the end of the parent timeline. A later one changes them in place.
    fn subagent(
        &mut self,
        parent: SessionId,
        update: SubagentUpdate,
        time: Option<SystemTime>,
        now: Instant,
    ) {
        let child = update.session;
        if child == parent {
            return;
        }
        if let Some(parent_session) = self.sessions.get_mut(&parent) {
            let (place, _) = parent_session
                .timeline
                .upsert_place(ItemKey::Subagent(child.clone()), || {
                    Item::Subagent(child.clone())
                });
            parent_session.newest_item = Some(place);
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
            Field::Clear => session.state(ReportedState::Unknown, None, time, now),
            Field::Value(state) => session.state(state.state, state.stop_reason, time, now),
        }
        update.cwd.apply(&mut session.cwd);
        update
            .additional_directories
            .apply(&mut session.additional_directories);
    }
}

/// The text of a token count: an integer under 1000, then thousands with
/// `k`, then millions with `M`. The decimal digit rounds down.
pub fn token_count(count: u64) -> String {
    match count {
        0..1_000 => count.to_string(),
        1_000..1_000_000 => format!("{}.{}k", count / 1_000, count % 1_000 / 100),
        _ => format!("{}.{}M", count / 1_000_000, count % 1_000_000 / 100_000),
    }
}
