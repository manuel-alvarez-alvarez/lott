//! The timeline of a session and its items.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::content::{
    CompactionId, ContentBlock, MessageId, PromptId, SessionId, TerminalId, ToolCallId,
};
use super::shell::ShellCommand;

/// The source of the revisions. A revision is unique in the process, so a
/// cache never takes an item of another timeline or place for its own.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// The ordered items of one session.
///
/// The first update of an item fixes its place. A later update changes the
/// item in place and does not move it.
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    items: Vec<Item>,
    /// Revision per item slot, new whenever the item in the slot changes.
    revisions: Vec<u64>,
    next_revision: u64,
    /// The place of each item that has a key.
    places: HashMap<ItemKey, usize>,
}

impl PartialEq for Timeline {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl Timeline {
    /// The items, in the order of their first update.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The revision counter of the item at `place`.
    pub(crate) fn revision_of(&self, place: usize) -> u64 {
        self.revisions.get(place).copied().unwrap_or(0)
    }

    /// A number that changes with each change of the timeline.
    pub(crate) fn version(&self) -> u64 {
        self.next_revision
    }

    fn bump(&mut self) -> u64 {
        self.next_revision = REVISION.fetch_add(1, Ordering::Relaxed) + 1;
        self.next_revision
    }

    /// The item with this key.
    pub fn get(&self, key: &ItemKey) -> Option<&Item> {
        self.places.get(key).map(|&place| &self.items[place])
    }

    /// The items, to change in place. A change keeps each key.
    pub(crate) fn items_mut(&mut self) -> &mut [Item] {
        let rev = self.bump();
        self.revisions.fill(rev);
        &mut self.items
    }

    pub(crate) fn last_mut(&mut self) -> Option<&mut Item> {
        if let Some(place) = self.revisions.len().checked_sub(1) {
            self.revisions[place] = self.bump();
        }
        self.items.last_mut()
    }

    /// Add an item at the end and return its index.
    pub(crate) fn push(&mut self, item: Item) -> usize {
        let place = self.items.len();
        if let Some(key) = item.key() {
            self.places.insert(key, place);
        }
        let rev = self.bump();
        self.revisions.push(rev);
        self.items.push(item);
        place
    }

    /// The item with this key and its place. An unknown key makes the item at the end.
    pub(crate) fn upsert_place(
        &mut self,
        key: ItemKey,
        make: impl FnOnce() -> Item,
    ) -> (usize, &mut Item) {
        let place = match self.places.get(&key) {
            Some(&place) => {
                let rev = self.bump();
                self.revisions[place] = rev;
                place
            }
            None => self.push(make()),
        };
        (place, &mut self.items[place])
    }

    pub(crate) fn position(&self, test: impl Fn(&Item) -> bool) -> Option<usize> {
        self.items.iter().position(test)
    }

    pub(crate) fn place_of(&self, key: &ItemKey) -> Option<usize> {
        self.places.get(key).copied()
    }

    pub(crate) fn at_mut(&mut self, place: usize) -> &mut Item {
        let rev = self.bump();
        self.revisions[place] = rev;
        &mut self.items[place]
    }

    /// Remove the item at a place, and keep the places of the other items correct.
    pub(crate) fn remove(&mut self, place: usize) -> Item {
        let item = self.items.remove(place);
        self.revisions.remove(place);
        // Each later slot holds another item now.
        let rev = self.bump();
        self.revisions[place..].fill(rev);
        self.index();
        item
    }

    /// Find the place of each key again, after an item got a new key.
    pub(crate) fn index(&mut self) {
        self.places = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(place, item)| item.key().map(|key| (key, place)))
            .collect();
    }
}

/// The key of an item in the timeline of its session.
///
/// Items of different kinds with the same ID are different items.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ItemKey {
    Message(MessageKind, MessageId),
    ToolCall(ToolCallId),
    /// The Subagent item of a child session, in the timeline of its parent.
    Subagent(SessionId),
    SessionMessage(MessageId),
    Compaction(CompactionId),
}

/// One entry of a timeline.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A user message, an agent message or a thought.
    Message(Message),
    ToolCall(ToolCall),
    /// The announcement of a child session. The child session holds its fields.
    Subagent(SessionId),
    SessionMessage(SessionMessage),
    Compaction(Compaction),
    Notice(Notice),
    ShellCommand(ShellCommand),
    Note(Note),
}

impl Item {
    /// The key of the item. An item without an ID has no key.
    pub fn key(&self) -> Option<ItemKey> {
        match self {
            Item::Message(message) => message
                .id
                .clone()
                .map(|id| ItemKey::Message(message.kind, id)),
            Item::ToolCall(call) => Some(ItemKey::ToolCall(call.id.clone())),
            Item::Subagent(child) => Some(ItemKey::Subagent(child.clone())),
            Item::SessionMessage(message) => Some(ItemKey::SessionMessage(message.id.clone())),
            Item::Compaction(compaction) => Some(ItemKey::Compaction(compaction.id.clone())),
            Item::Notice(_) | Item::ShellCommand(_) | Item::Note(_) => None,
        }
    }
}

/// The kind of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageKind {
    User,
    Agent,
    Thought,
}

/// A user message, an agent message or a thought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub kind: MessageKind,
    /// The ID from the agent. A v1 message can have none.
    pub id: Option<MessageId>,
    pub content: Vec<ContentBlock>,
    /// The prompt that `lott` sent, for the user message that it added.
    pub prompt: Option<SentPrompt>,
    /// The agent did not take the prompt (v2), with the cause for the user.
    pub not_sent: Option<String>,
    /// The time at which the user sent the prompt. A replay has none.
    pub sent_at: Option<std::time::SystemTime>,
    /// The clock of a thought.
    pub(crate) thought_clock: ThoughtClock,
}

/// The clock of one thought, on the clock of `lott`. A thought from a replay
/// has no clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ThoughtClock {
    /// The first chunk.
    pub first: Option<Instant>,
    /// The end of the stream.
    pub end: Option<Instant>,
}

impl ThoughtClock {
    /// The time from the first chunk to the end of the stream, or to `now`
    /// while the thought streams.
    pub(crate) fn elapsed(&self, now: Option<Instant>) -> Option<Duration> {
        let start = self.first?;
        Some(self.end.or(now)?.saturating_duration_since(start))
    }
}

impl Message {
    pub(crate) fn new(kind: MessageKind, id: Option<MessageId>) -> Self {
        Message {
            kind,
            id,
            content: Vec::new(),
            prompt: None,
            not_sent: None,
            sent_at: None,
            thought_clock: ThoughtClock::default(),
        }
    }
}

/// The prompt that a user message holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SentPrompt {
    pub id: PromptId,
    /// The agent sent an echo of the prompt, which replaced its content.
    pub echoed: bool,
}

/// A tool call. Updates change only the fields that they give.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: ToolCallId,
    pub title: Option<String>,
    /// The name of the tool.
    pub name: Option<String>,
    pub kind: ToolKind,
    pub status: ToolStatus,
    pub content: Vec<ToolContent>,
    pub locations: Vec<Location>,
    /// The raw input as JSON text. `lott` does not read it.
    pub raw_input: Option<String>,
    /// The raw output as JSON text. `lott` does not read it.
    pub raw_output: Option<String>,
    /// The agent lets `lott` stop the tool call.
    pub can_cancel: bool,
    /// The newest outcome of a permission request for the tool call.
    pub permission: Option<PermissionOutcome>,
    /// The name of the mode when a `switch_mode` tool call started.
    pub mode_from: Option<String>,
    /// The name of the mode of the first mode update after that start.
    pub mode_to: Option<String>,
    /// The clock of the tool call.
    pub(crate) timing: ToolTiming,
}

/// The clock of one tool call. `lott` measures the work with its own clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ToolTiming {
    /// The first update of the tool call.
    pub first: Option<Instant>,
    /// The first status that is not `pending`.
    pub started: Option<Instant>,
    /// The time that permission requests of the tool call waited for the user.
    pub waited: Duration,
    /// The start of the wait of the open permission request.
    pub waiting_since: Option<Instant>,
    /// The duration from the agent, when it gave a final status.
    pub duration: Option<Duration>,
    /// The tool call is from a replay.
    pub replayed: bool,
}

impl ToolTiming {
    /// The agent gave a status. The first status that is not `pending` starts
    /// the work. A final status ends it.
    pub(crate) fn record_status(&mut self, status: ToolStatus, now: Instant) {
        if status.is_final() {
            // With no earlier status of work, the work started at the first update.
            self.duration = match self.started.or(self.first) {
                Some(start) if !self.replayed => Some(
                    now.saturating_duration_since(start)
                        .saturating_sub(self.waited),
                ),
                _ => None,
            };
        } else {
            self.duration = None;
        }
        // A final status ends the work. It does not start it.
        if status != ToolStatus::Pending && !status.is_final() && self.started.is_none() {
            self.started = Some(now);
        }
    }
}

impl ToolCall {
    pub(crate) fn new(id: ToolCallId) -> Self {
        ToolCall {
            id,
            title: None,
            name: None,
            kind: ToolKind::Other,
            status: ToolStatus::Pending,
            content: Vec::new(),
            locations: Vec::new(),
            raw_input: None,
            raw_output: None,
            can_cancel: false,
            permission: None,
            mode_from: None,
            mode_to: None,
            timing: ToolTiming::default(),
        }
    }

    /// How long the work took. It is known only for a final status that the
    /// agent gave to a tool call that is not from a replay.
    pub fn duration(&self) -> Option<Duration> {
        self.timing.duration
    }

    /// The title, or the name of the tool, or `Tool call`.
    pub fn label(&self) -> &str {
        [&self.title, &self.name]
            .into_iter()
            .flatten()
            .find(|text| !text.is_empty())
            .map_or("Tool call", String::as_str)
    }
}

/// The kind of a tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Read,
    Search,
    Edit,
    Delete,
    Move,
    Execute,
    Think,
    Fetch,
    SwitchMode,
    Other,
    /// A kind that `lott` does not know. It keeps the text.
    Unknown(String),
}

/// The status of a tool call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    Pending,
    InProgress,
    Paused,
    Completed,
    Failed,
    Cancelled,
    /// The local status of a tool call that a v1 turn or the agent left open.
    Stopped,
}

impl ToolStatus {
    /// `pending`, `in progress` and `paused` are open.
    pub fn is_open(self) -> bool {
        matches!(
            self,
            ToolStatus::Pending | ToolStatus::InProgress | ToolStatus::Paused
        )
    }

    /// `completed`, `failed` and `cancelled` are final.
    pub fn is_final(self) -> bool {
        matches!(
            self,
            ToolStatus::Completed | ToolStatus::Failed | ToolStatus::Cancelled
        )
    }
}

/// One content item of a tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolContent {
    Content(ContentBlock),
    Diff(Diff),
    /// The display terminal with this ID.
    Terminal(TerminalId),
    /// The session with this ID.
    Session(SessionId),
    /// The changes of a v2 diff: file operations and an optional patch.
    Patch(PatchDiff),
    /// An item of a type that `lott` does not know. It keeps the type name.
    Unsupported {
        type_name: String,
    },
}

/// A v2 diff: one change for each file, and a patch of all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatchDiff {
    pub changes: Vec<FileChange>,
    pub patch: Option<Patch>,
}

/// One change of a v2 diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    /// The operation as the agent sent it, such as `add`, `modify` or `move`.
    pub operation: String,
    pub path: PathBuf,
    /// The old path of a `move` or a `copy`.
    pub old_path: Option<PathBuf>,
    /// `binary`, `directory` or `symlink`, as the agent sent it.
    pub file_type: Option<String>,
    /// The MIME type of the file, as the agent sent it.
    pub mime_type: Option<String>,
}

/// The patch of a v2 diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// The format, such as `git_patch`.
    pub format: String,
    pub text: String,
}

/// A change of one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub path: PathBuf,
    /// No old text: the change makes the file.
    pub old_text: Option<String>,
    pub new_text: String,
}

/// A place in a file that a tool call works on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub line: Option<u32>,
}

/// The outcome of a permission request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PermissionOutcome {
    /// The user selected the option with this name and kind.
    Selected {
        name: String,
        kind: super::session::OptionKind,
    },
    Cancelled,
}

impl PermissionOutcome {
    /// The user selected an option that rejects the tool call.
    pub fn is_rejection(&self) -> bool {
        use super::session::OptionKind;
        matches!(
            self,
            PermissionOutcome::Selected {
                kind: OptionKind::RejectOnce | OptionKind::RejectAlways,
                ..
            }
        )
    }
}

/// A message between sessions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionMessage {
    pub id: MessageId,
    pub sender: Option<SessionId>,
    pub recipient: Option<SessionId>,
    pub sender_message: Option<MessageId>,
    pub recipient_message: Option<MessageId>,
    pub content: Vec<ContentBlock>,
}

/// A compaction of the context of the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compaction {
    pub id: CompactionId,
    pub status: CompactionStatus,
    pub summary: Vec<ContentBlock>,
    pub error: Option<String>,
}

/// The status of a compaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompactionStatus {
    InProgress,
    Completed,
    Failed,
    Cancelled,
    /// A status that `lott` does not know. It keeps the text.
    Unknown(String),
}

impl CompactionStatus {
    /// Whether the compaction shows an active spinner (`in_progress` or an
    /// unknown status).
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            CompactionStatus::InProgress | CompactionStatus::Unknown(_)
        )
    }
}

/// A notice of the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub severity: Severity,
    pub title: String,
    pub description: Option<String>,
}

/// The severity of a notice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
    /// A severity that `lott` does not know. It keeps the text.
    Unknown(String),
}

/// A line that `lott` writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    pub text: String,
}

/// The kind of a note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteKind {
    #[default]
    Information,
    Warning,
    Error,
    /// The turn end row with no stop note. It shows dim.
    Summary,
    /// The result of a question that the user answered. It shows dim.
    Question,
}
