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
mod cursor;
mod field;
mod session;
mod shell;
mod timeline;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use crate::safety::DisplayOptions;

/// The note at the end of a replay that an error or an exit cut.
pub const HISTORY_CUT: &str = "The history is not complete";

/// The note of a session after the error `-32002` to one of its requests.
pub const LOST_NOTE: &str = "The agent no longer has this session";

pub use content::{
    CompactionId, ContentBlock, CursorId, MessageId, PlanId, PromptContent, PromptId, RequestId,
    ResourceBody, SessionId, TerminalId, ToolCallId, timeline_prompt_content,
};
pub use cursor::{AnchorEntity, AnchorPosition, Cursor, CursorAnchor, CursorUpdate, ForkPoint};
pub use field::Field;
pub use session::{
    Activity, AdvertisedCommand, BackgroundWork, ChildState, ChildSummary, Choice,
    CompactionUpdate, ConfigOption, ConfigValue, ContextUse, Cost, EntryStatus, FieldKind,
    FormField, FormSchema, FormValue, OptionKind, PendingRequest, PermissionOption, Plan,
    PlanEntry, Priority, Question, QuestionMode, ReportedState, RequestDetails, RequestKind,
    SelectGroup, SelectValue, Session, SessionMark, SessionMessageUpdate, SessionUpdate, Setup,
    StateReport, StopReason, SubagentUpdate, Terminal, TerminalExit, TerminalSize, TerminalUpdate,
    TokenUse, ToolCallUpdate, TurnEnd, TurnError,
};
pub(crate) use session::{DeferredTurnEnd, SendingPrompt, complete_question};
pub use shell::{
    CUT_LINE, DROPPED_LINE, KEPT_OUTPUT_BYTES, ShellCommand, ShellEvent, ShellExit, ShellOutput,
    ShellRequest, ShellState, format_duration,
};
pub use timeline::{
    Compaction, CompactionStatus, Diff, FileChange, Item, ItemKey, Location, Message, MessageKind,
    Note, NoteKind, Notice, Patch, PatchDiff, PermissionOutcome, SentPrompt, SessionMessage,
    Severity, Timeline, ToolCall, ToolContent, ToolKind, ToolStatus,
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
    /// The agent answered `session/load` or `session/resume` with a result.
    Ready { id: SessionId },
    /// The agent answered `session/load` or `session/resume` with an error.
    OpenFailed {
        id: SessionId,
        text: String,
        not_found: bool,
        login: bool,
    },
    /// A session and its child sessions are no longer live.
    Closed { id: SessionId },
    /// The agent answered a request of a ready session with the error
    /// `-32002`. The session is disconnected.
    Lost { id: SessionId },
    /// The open request of a session failed after one or more updates of
    /// the replay. The session stays live with a history that is not complete.
    HistoryCut {
        id: SessionId,
        /// The error for the user.
        text: String,
    },
    /// A session started loading/replaying its history (`session/load` or `session/resume`).
    LoadStarted { id: SessionId },
    /// `lott` sent the open request of a stored session. The session is a
    /// live loading session at once. It takes the place of no starting session.
    Loading {
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
    },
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

    /// Each session, ready or starting, in the order of [`Sessions::live_mut`].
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
            } else {
                session.disconnect_child();
            }
        }
        let children: Vec<SessionId> = self
            .sessions
            .values()
            .filter(|session| session.parent.is_some())
            .map(|session| session.id.clone())
            .collect();
        for child in children {
            self.refresh_child(&child);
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

    /// The live sessions with their places, in the order of their start.
    pub(crate) fn live_entries(&self) -> impl Iterator<Item = (&Place, &Session)> {
        self.live
            .iter()
            .filter_map(|place| self.at(place).map(|session| (place, session)))
    }

    /// The mark of the ready session `id`.
    pub fn mark(&self, id: &SessionId) -> Option<SessionMark> {
        let session = self.sessions.get(id)?;
        Some(self.mark_of_session(session))
    }

    /// The mark of the live session at `place`.
    pub(crate) fn mark_of_place(&self, place: &Place) -> SessionMark {
        match self.at(place) {
            Some(session) => self.mark_of_session(session),
            None => SessionMark::Idle,
        }
    }

    /// The mark of a child session, as the child state table gives it.
    pub fn mark_of_child(&self, child: &Session) -> SessionMark {
        self.mark_of_session(child)
    }

    fn mark_of_session(&self, session: &Session) -> SessionMark {
        let activity = session.activity();
        let child_waits = !session.id.0.is_empty() && self.has_waiting_child_request(&session.id);
        if activity == Activity::RequiresAction || child_waits {
            SessionMark::NeedsUser
        } else if matches!(activity, Activity::Running | Activity::Busy)
            || session.is_starting()
            || session.is_loading()
        {
            SessionMark::Working
        } else if activity == Activity::Unknown {
            SessionMark::Unknown
        } else if session.disconnected
            || matches!(
                session
                    .last_turn
                    .as_ref()
                    .and_then(|t| t.stop_reason.as_ref()),
                Some(StopReason::Error(_))
            )
        {
            SessionMark::Failed
        } else if session.unread {
            SessionMark::Unread
        } else {
            SessionMark::Idle
        }
    }

    fn has_waiting_child_request(&self, id: &SessionId) -> bool {
        let mut stack: Vec<SessionId> = self.children(id).map(|c| c.id.clone()).collect();
        let mut visited = HashSet::from([id.clone()]);
        while let Some(child_id) = stack.pop() {
            if !visited.insert(child_id.clone()) {
                continue;
            }
            if let Some(child) = self.sessions.get(&child_id) {
                if !child.requests.is_empty() || child.activity() == Activity::RequiresAction {
                    return true;
                }
                stack.extend(self.children(&child_id).map(|c| c.id.clone()));
            }
        }
        false
    }

    /// Make `place` the visible session and clear its unread flag.
    pub(crate) fn select_place(&mut self, place: Place) -> bool {
        if !self.live.contains(&place) {
            return false;
        }
        self.visible = Some(place);
        self.clear_visible_unread();
        true
    }

    /// Show the next live session in the order of creation, wrapping to the first.
    pub(crate) fn select_next(&mut self) -> bool {
        if self.live.len() < 2 {
            return false;
        }
        let current = self
            .visible_place()
            .and_then(|place| self.live.iter().position(|p| p == place))
            .unwrap_or(0);
        let next = (current + 1) % self.live.len();
        self.select_place(self.live[next].clone())
    }

    /// Show the previous live session in the order of creation, wrapping to the last.
    pub(crate) fn select_previous(&mut self) -> bool {
        if self.live.len() < 2 {
            return false;
        }
        let current = self
            .visible_place()
            .and_then(|place| self.live.iter().position(|p| p == place))
            .unwrap_or(0);
        let prev = (current + self.live.len() - 1) % self.live.len();
        self.select_place(self.live[prev].clone())
    }

    /// Show the next other live session with mark `NeedsUser`, searching after
    /// the visible session and wrapping to the first.
    pub(crate) fn select_next_waiting(&mut self) -> bool {
        if self.live.len() < 2 {
            return false;
        }
        let current = self
            .visible_place()
            .and_then(|place| self.live.iter().position(|p| p == place))
            .unwrap_or(0);
        for offset in 1..self.live.len() {
            let index = (current + offset) % self.live.len();
            let place = &self.live[index];
            if self.mark_of_place(place) == SessionMark::NeedsUser {
                let target = place.clone();
                return self.select_place(target);
            }
        }
        false
    }

    fn clear_visible_unread(&mut self) {
        if let Some(session) = self.visible_mut() {
            session.unread = false;
        }
    }

    /// Append a note to `id` and set its unread flag when it is not visible
    /// and this is not a replay.
    pub(crate) fn push_note(&mut self, id: &SessionId, note: Note, is_replay: bool) {
        let is_visible = self.visible_place() == Some(&Place::Ready(id.clone()));
        let Some(session) = self.sessions.get_mut(id) else {
            return;
        };
        let place = session.timeline.push(Item::Note(note));
        session.newest_item = Some(place);
        if !is_replay && !session.is_loading() && session.parent.is_none() && !is_visible {
            session.unread = true;
        }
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
            self.clear_visible_unread();
        }
        Some(failed)
    }

    /// Drop each starting session. The agent that would answer is gone.
    pub(crate) fn drop_starting(&mut self) -> Vec<Session> {
        std::iter::from_fn(|| self.fail_setup(None)).collect()
    }

    /// Clear all live, starting and child sessions (e.g. when starting a new
    /// agent process after a terminal login command).
    pub(crate) fn clear(&mut self) {
        self.sessions.clear();
        self.starting.clear();
        self.live.clear();
        self.visible = None;
    }

    /// Restore saved session data into a reopened session.
    pub(crate) fn restore_session(
        &mut self,
        id: &SessionId,
        timeline: Option<Timeline>,
        draft: crate::composer::Draft,
        queue: Vec<PromptContent>,
        title: Option<String>,
    ) {
        if let Some(session) = self.sessions.get_mut(id) {
            if let Some(timeline) = timeline {
                session.timeline = timeline;
            }
            session.draft = draft;
            session.queue = queue;
            if title.is_some() {
                session.title = title;
            }
        }
    }

    /// The child sessions of a session, in the order of their announcement.
    pub fn children(&self, id: &SessionId) -> impl Iterator<Item = &Session> {
        let items = self.get(id).map_or(&[][..], |s| s.timeline.items());
        items.iter().filter_map(|item| match item {
            Item::Subagent(child) => self.sessions.get(child),
            _ => None,
        })
    }

    /// Each child session below `id`, at each depth, in the order of the
    /// announcements: a child comes before its own children. The depth of a
    /// child of `id` is 1.
    pub fn descendants(&self, id: &SessionId) -> Vec<(usize, &Session)> {
        let mut out = Vec::new();
        let mut seen = HashSet::from([id.clone()]);
        self.collect_descendants(id, 1, &mut seen, &mut out);
        out
    }

    fn collect_descendants<'a>(
        &'a self,
        id: &SessionId,
        depth: usize,
        seen: &mut HashSet<SessionId>,
        out: &mut Vec<(usize, &'a Session)>,
    ) {
        for child in self.children(id) {
            if seen.insert(child.id.clone()) {
                out.push((depth, child));
                self.collect_descendants(&child.id, depth + 1, seen, out);
            }
        }
    }

    /// The live session at the top of the chain of parents of `id`.
    pub fn root_of(&self, id: &SessionId) -> SessionId {
        let mut current = id.clone();
        let mut steps = 0;
        while let Some(parent) = self.sessions.get(&current).and_then(|s| s.parent.clone()) {
            current = parent;
            steps += 1;
            if steps > self.sessions.len() {
                break;
            }
        }
        current
    }

    /// Write what the Subagent item of the child `id` shows into its parent,
    /// and change the item when that differs from before.
    pub(crate) fn refresh_child(&mut self, id: &SessionId) {
        let Some(child) = self.sessions.get(id) else {
            return;
        };
        let Some(parent) = child.parent.clone() else {
            return;
        };
        let mark = self.mark_of_session(child);
        let summary = ChildSummary {
            title: child.title.clone(),
            description: child.description.clone(),
            mark,
            stopping: child.stopping,
            preview: crate::transcript::last_agent_line(child),
            act: matches!(mark, SessionMark::Working | SessionMark::NeedsUser)
                .then(|| child.act(DisplayOptions::unicode())),
            tool_calls: child.idle_seen.then(|| {
                child
                    .timeline
                    .items()
                    .iter()
                    .filter(|item| matches!(item, Item::ToolCall(_)))
                    .count()
            }),
            started: child.announced_at,
            ended: child.idle_at,
        };
        let Some(parent) = self.sessions.get_mut(&parent) else {
            return;
        };
        if parent.child_summaries.get(id) == Some(&summary) {
            return;
        }
        parent.child_summaries.insert(id.clone(), summary);
        if let Some(place) = parent.timeline.place_of(&ItemKey::Subagent(id.clone())) {
            parent.timeline.at_mut(place);
        }
    }

    /// The label of a session message in the timeline of `timeline`: the
    /// names of the sender and the recipient that are not that session.
    pub fn message_label(&self, timeline: &SessionId, message: &SessionMessage) -> String {
        let name = |id: &SessionId| match self.sessions.get(id).and_then(|s| s.title.as_deref()) {
            Some(title) if !title.is_empty() => title.to_owned(),
            _ => id.0.chars().take(8).collect(),
        };
        let other = |id: &Option<SessionId>| id.as_ref().filter(|id| *id != timeline).map(name);
        match (other(&message.sender), other(&message.recipient)) {
            (Some(from), Some(to)) => format!("From {from} · To {to}"),
            (Some(from), None) => format!("From {from}"),
            (None, Some(to)) => format!("To {to}"),
            (None, None) => "Session message".to_owned(),
        }
    }

    /// Remove each child session below `id`.
    fn drop_children(&mut self, id: &SessionId) {
        let children: Vec<SessionId> = self.children(id).map(|child| child.id.clone()).collect();
        for child in children {
            self.drop_children(&child);
            self.sessions.remove(&child);
        }
    }

    /// The session `id` opens again with `session/load` or `session/resume`.
    /// Each child below it has no state and no cancel permission.
    fn forget_child_activity(&mut self, id: &SessionId) {
        let ids: Vec<SessionId> = self
            .descendants(id)
            .into_iter()
            .map(|(_, child)| child.id.clone())
            .collect();
        for child in ids {
            if let Some(session) = self.sessions.get_mut(&child) {
                session.forget_activity();
            }
            self.refresh_child(&child);
        }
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
            SessionEvent::Ready { .. } | SessionEvent::OpenFailed { .. } => {}
            SessionEvent::Closed { id } => self.close(&id),
            SessionEvent::HistoryCut { id, .. } => self.cut_history(&id),
            SessionEvent::Lost { id } => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.disconnect();
                    session.lost = true;
                    session.timeline.push(Item::Note(Note {
                        kind: NoteKind::Error,
                        text: LOST_NOTE.to_owned(),
                    }));
                }
            }
            SessionEvent::Loading {
                id,
                cwd,
                additional_directories,
            } => {
                self.open(
                    None,
                    id.clone(),
                    cwd,
                    additional_directories,
                    Vec::new(),
                    transcript_defaults,
                );
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.setup = Setup::Loading;
                }
            }
            SessionEvent::LoadStarted { id } => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.setup = Setup::Loading;
                }
                self.forget_child_activity(&id);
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
            } => self.update(session, time, update, now, transcript_defaults),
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
        // The replay makes the child sessions again.
        self.drop_children(&id);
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
                // The `!` commands that started during the setup stay, and
                // so does the copy of the timeline of a fork.
                session.shell_chips = starting.shell_chips;
                for item in starting.timeline.items() {
                    session.timeline.push(item.clone());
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

    /// Remove a session and each session below it. When it was the visible
    /// session, the live session before it shows, or else the next one.
    fn close(&mut self, id: &SessionId) {
        let children: Vec<SessionId> = self.children(id).map(|child| child.id.clone()).collect();
        for child in &children {
            self.close(child);
        }
        self.sessions.remove(id);
        let place = Place::Ready(id.clone());
        let was_visible = self.visible_place() == Some(&place);
        let index = self.live.iter().position(|live| *live == place);
        self.live.retain(|live| *live != place);
        if was_visible {
            self.visible = index.and_then(|index| {
                let before = index.checked_sub(1).and_then(|i| self.live.get(i));
                before.or_else(|| self.live.get(index)).cloned()
            });
            self.clear_visible_unread();
        }
    }

    /// The open request failed in the replay: the session stays live, as a
    /// disconnected session whose timeline ends with a note.
    fn cut_history(&mut self, id: &SessionId) {
        let Some(session) = self.sessions.get_mut(id) else {
            return;
        };
        session.setup = Setup::Ready;
        session.disconnect();
        session.timeline.push(Item::Note(Note {
            kind: NoteKind::Warning,
            text: HISTORY_CUT.to_owned(),
        }));
        session.transcript.follow();
    }

    /// Each loading session: the agent is gone in its replay.
    pub(crate) fn loading_ids(&self) -> Vec<SessionId> {
        self.live
            .iter()
            .filter_map(|place| match place {
                Place::Ready(id) => self.sessions.get(id).filter(|s| s.is_loading()),
                Place::Starting(_) => None,
            })
            .map(|session| session.id.clone())
            .collect()
    }

    /// Make the ready session `id` the visible one.
    pub(crate) fn show(&mut self, id: &SessionId) -> bool {
        self.select_place(Place::Ready(id.clone()))
    }

    /// The place of the session that the main screen shows.
    pub(crate) fn visible_at(&self) -> Option<Place> {
        self.visible_place().cloned()
    }

    /// The starting session `local`, for mutation by [`crate::State`].
    pub(crate) fn starting_mut(&mut self, local: LocalId) -> Option<&mut Session> {
        self.starting.get_mut(&local)
    }

    /// The live session at `place`.
    pub(crate) fn at_place(&self, place: &Place) -> Option<&Session> {
        self.at(place)
    }

    /// Drop the live session `id` with no request: a disconnected session,
    /// or a close without the capability.
    pub(crate) fn drop_session(&mut self, id: &SessionId) {
        self.close(id);
    }

    fn update(
        &mut self,
        id: SessionId,
        time: Option<SystemTime>,
        update: SessionUpdate,
        now: Instant,
        transcript_defaults: &crate::settings::Transcript,
    ) {
        let is_visible = self.visible_place() == Some(&Place::Ready(id.clone()));
        // An update for a session that `lott` does not know changes nothing.
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let is_replay = time.is_none() || session.is_loading();
        let was_idle = session.reported == ReportedState::Idle;
        let sets_unread = !is_replay
            && session.parent.is_none()
            && !is_visible
            && (matches!(update, SessionUpdate::Note(_))
                || matches!(
                    &update,
                    SessionUpdate::State(report)
                        if !was_idle && report.state == ReportedState::Idle
                ));
        // An information update sets the time with its own field only. Without
        // the field, the time stays.
        let own_time = matches!(update, SessionUpdate::Info { .. });
        if !own_time && time.is_some() {
            session.last_activity = time;
        }
        if sets_unread {
            session.unread = true;
        }
        match update {
            SessionUpdate::Subagent(update) => {
                self.subagent(id, *update, time, now, transcript_defaults)
            }
            update => {
                session.apply(update, time, now);
                self.refresh_child(&id);
            }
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
        transcript_defaults: &crate::settings::Transcript,
    ) {
        let child = update.session;
        let child_id = child.clone();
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
        let replay = time.is_none();
        let session = self.sessions.entry(child.clone()).or_insert_with(|| {
            let mut session = Session::child(child, parent);
            // A child view is a new session view: it has the detail of the settings.
            session.transcript.detail = transcript_defaults.detail;
            session.announced_at = (!replay).then_some(now);
            session
        });
        update.title.apply(&mut session.title);
        update.description.apply(&mut session.description);
        // A replay gives no state and no cancel permission.
        if !replay {
            update.can_cancel.apply_or(&mut session.can_cancel, false);
            if !matches!(update.state, Field::Keep) {
                session.stopping = false;
            }
            match update.state {
                Field::Keep => {}
                Field::Clear => session.state(ReportedState::Unknown, None, time, now),
                Field::Value(state) => session.state(state.state, state.stop_reason, time, now),
            }
        }
        update.cwd.apply(&mut session.cwd);
        update
            .additional_directories
            .apply(&mut session.additional_directories);
        self.refresh_child(&child_id);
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
