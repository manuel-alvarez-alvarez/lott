//! A session, the entities that it holds and the updates that change them.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::composer::Draft;
use crate::settings::{Detail, Thoughts};
use crate::transcript::TranscriptView;

use super::Place;
use super::content::{
    CompactionId, ContentBlock, MessageId, PlanId, PromptContent, PromptId, RequestId, SessionId,
    TerminalId, ToolCallId,
};
use super::field::Field;
use super::shell::ShellCommand;
use super::timeline::{
    Compaction, CompactionStatus, Item, ItemKey, Location, Message, MessageKind, Note, NoteKind,
    Notice, PermissionOutcome, SentPrompt, SessionMessage, Timeline, ToolCall, ToolContent,
    ToolKind, ToolStatus,
};

/// One conversation with the agent.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: SessionId,
    /// The parent of a child session.
    pub parent: Option<SessionId>,
    /// The working directory. A child session with none has the directory of its parent.
    pub cwd: Option<PathBuf>,
    /// A child session with none has the additional directories of its parent.
    pub additional_directories: Option<Vec<PathBuf>>,
    pub title: Option<String>,
    /// The description of a child session, from its announcement.
    pub description: Option<String>,
    /// The agent lets `lott` stop this child session.
    pub can_cancel: bool,
    /// `lott` sent `session/cancel` for this child session, and no new state
    /// has come.
    pub stopping: bool,
    /// The first announcement of this child session, on the clock of `lott`.
    /// A child from a replay has none.
    pub(crate) announced_at: Option<Instant>,
    /// The session reported the state `idle` at least once.
    pub(crate) idle_seen: bool,
    /// The first `idle` state that is not from a replay.
    pub(crate) idle_at: Option<Instant>,
    /// What the Subagent item of each child of this session shows.
    pub child_summaries: HashMap<SessionId, ChildSummary>,
    pub last_activity: Option<SystemTime>,
    /// The state that the agent reported last.
    pub reported: ReportedState,
    /// The end of the last turn.
    pub last_turn: Option<TurnEnd>,
    /// The time of the last turn, without the time that it waited for the
    /// user. `None`: `lott` did not see the start of the turn.
    pub last_turn_elapsed: Option<Duration>,
    /// The start of the current turn.
    pub turn_started: Option<SystemTime>,
    pub timeline: Timeline,
    /// The plans, in the order of their first update.
    pub plans: Vec<(PlanId, Plan)>,
    /// The IDs of the plans, from the plan that changed first to the plan that
    /// changed last.
    pub(crate) plan_recent: Vec<PlanId>,
    /// The plans whose row left the live area. The next update of a plan
    /// brings its row back.
    pub(crate) plan_gone: Vec<PlanId>,
    /// The plan row shows in its open form. The state belongs to the session view.
    pub plan_open: bool,
    /// The config options, as one ordered list.
    pub config_options: Vec<ConfigOption>,
    pub commands: Vec<AdvertisedCommand>,
    pub context: Option<ContextUse>,
    pub cost: Option<Cost>,
    /// The token use of the last turn that had a token report.
    pub last_usage: Option<TokenUse>,
    pub terminals: HashMap<TerminalId, Terminal>,
    /// The tool calls that show each display terminal.
    terminal_calls: HashMap<TerminalId, Vec<ToolCallId>>,
    /// The permission requests and the questions that wait for the user.
    pub requests: Vec<PendingRequest>,
    pub queue: Vec<PromptContent>,
    /// The original draft of each queued prompt, so pulling it back keeps its
    /// attachments. Kept aligned with `queue`.
    pub(crate) queue_drafts: Vec<Option<Draft>>,
    /// The queue waits for the user after a turn that did not end normally, or
    /// after the agent exited.
    pub queue_paused: bool,
    /// A prompt sent into a busy turn that waits for the agent to take it.
    pub(crate) sending: Option<SendingPrompt>,
    /// Send the first queued prompt at the end of the current turn regardless
    /// of its stop reason (the interrupt path of `prompt.send_now`).
    pub(crate) send_on_end: bool,
    /// A turn end that arrived while a steering request was still pending, to
    /// drain or pause the queue once the steering reply arrives.
    pub(crate) deferred_turn_end: Option<DeferredTurnEnd>,
    pub draft: Draft,
    /// The IDs of the ended `!` commands whose shell chips wait in the
    /// composer, oldest first.
    pub shell_chips: Vec<u64>,
    pub suggestions: Vec<PromptContent>,
    /// The cursors that the agent announced, in the order of their first update.
    pub cursors: Vec<super::Cursor>,
    /// The session that this starting session forks at a cursor. A failed
    /// setup writes its error note there.
    pub(crate) fork_source: Option<SessionId>,
    /// The background work. `None`: the agent did not report it.
    pub background: Option<Vec<BackgroundWork>>,
    /// Whether the setup request of the session is still open.
    pub setup: Setup,
    /// The user interrupted the turn, and the activity is not `idle` yet.
    pub interrupting: bool,
    /// The clock of the current turn, on the clock of `lott`.
    turn_clock: Option<TurnClock>,
    /// The number of turns that began in this session.
    turns_begun: u64,
    /// The note of the ignored messages of the turn that runs, or of the time
    /// outside a turn.
    ignored_note: Option<IgnoredNote>,
    /// The token use that came before the end of the turn.
    turn_usage: Option<TokenUse>,
    /// The timeline places of the items that the agent dropped, as ranges.
    dimmed: Vec<std::ops::Range<usize>>,
    /// The index of the item touched by the newest timeline update of this session.
    pub(crate) newest_item: Option<usize>,
    /// Compactions whose status is still active (`in_progress` or unknown),
    /// tracked in `O(1)` so the spinner deadline does not scan the timeline.
    active_compactions: HashSet<CompactionId>,
    /// Per-session transcript view state (thoughts mode, detail, scroll, cache).
    pub(crate) transcript: TranscriptView,
    /// Whether the session had a turn end or a note while not visible.
    pub unread: bool,
    /// Whether this session is disconnected from the agent.
    pub disconnected: bool,
    /// Whether the agent answered a request of this session with `-32002`.
    pub lost: bool,
    /// The comments and the last selection of the diff review.
    pub(crate) review: crate::review::ReviewMemory,
}

/// What the Subagent item of a child session shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildSummary {
    pub title: Option<String>,
    pub description: Option<String>,
    pub mark: SessionMark,
    /// `lott` sent `session/cancel` and waits for the new state.
    pub stopping: bool,
    /// The last line of the newest agent message of the child.
    pub preview: Option<String>,
    /// The act of the child while its mark is Working or Needs the user.
    pub act: Option<String>,
    /// The count of the tool calls of the child, after its first `idle` state.
    pub tool_calls: Option<usize>,
    /// The first announcement of the child, on the clock of `lott`.
    pub started: Option<Instant>,
    /// The first `idle` state of the child, on the clock of `lott`.
    pub ended: Option<Instant>,
}

/// A prompt that `lott` sent into a busy turn and that waits for the agent to
/// take it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SendingPrompt {
    pub prompt: PromptId,
    pub content: PromptContent,
    pub draft: Option<Draft>,
}

/// A turn end whose queue action waited on a pending steering reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DeferredTurnEnd {
    pub stop_reason: Option<StopReason>,
    pub send_on_end: bool,
}

/// The time of one turn on the clock of `lott`. The time that the session
/// waits for the user does not count.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TurnClock {
    started: Instant,
    paused: Duration,
    waiting_since: Option<Instant>,
}

impl TurnClock {
    fn elapsed(&self, now: Instant) -> Duration {
        let end = self.waiting_since.unwrap_or(now);
        end.saturating_duration_since(self.started)
            .saturating_sub(self.paused)
    }
}

/// The setup state of a session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Setup {
    /// The agent answered the setup request.
    #[default]
    Ready,
    /// `lott` sent `session/new` or `session/fork` and has no answer. The ID
    /// of the session is a local one until the answer comes.
    Starting {
        /// The session that was visible before, which shows again when the
        /// setup fails.
        return_to: Option<Place>,
    },
    /// The agent answered `session/new`, and `session_defaults` are still running.
    ApplyingDefaults,
    /// `lott` sent `session/load` or `session/resume` and has no answer.
    Loading,
}

impl Session {
    /// A live session. It is idle until the agent reports a state.
    pub(crate) fn live(id: SessionId, cwd: PathBuf, additional: Vec<PathBuf>) -> Self {
        let mut session = Session::empty(id, ReportedState::Idle);
        session.cwd = Some(cwd);
        session.additional_directories = Some(additional);
        session
    }

    /// A session whose setup request is open, under a local ID.
    pub(crate) fn starting(
        cwd: PathBuf,
        additional: Vec<PathBuf>,
        return_to: Option<Place>,
    ) -> Self {
        let mut session = Session::live(SessionId::from(""), cwd, additional);
        session.setup = Setup::Starting { return_to };
        session
    }

    /// Whether the setup of the session has not finished yet.
    pub fn is_starting(&self) -> bool {
        matches!(self.setup, Setup::Starting { .. } | Setup::ApplyingDefaults)
    }

    /// Whether the session is replaying/loading history before its setup answer.
    pub fn is_loading(&self) -> bool {
        matches!(self.setup, Setup::Loading)
    }

    /// The thoughts display mode of this session view.
    pub fn thoughts(&self) -> Thoughts {
        self.transcript.thoughts
    }

    /// The detail mode of this session view.
    pub fn detail(&self) -> Detail {
        self.transcript.detail
    }

    /// Whether the transcript view of this session follows the end.
    pub fn is_following(&self) -> bool {
        self.transcript.is_following()
    }

    pub(crate) fn newest_item(&self) -> Option<usize> {
        self.newest_item
    }

    /// The `!` command with this ID.
    pub fn shell_command(&self, id: u64) -> Option<&ShellCommand> {
        self.timeline.items().iter().find_map(|item| match item {
            Item::ShellCommand(command) if command.id == id => Some(command),
            _ => None,
        })
    }

    pub(crate) fn shell_command_mut(&mut self, id: u64) -> Option<&mut ShellCommand> {
        let place = self
            .timeline
            .position(|item| matches!(item, Item::ShellCommand(command) if command.id == id))?;
        match self.timeline.at_mut(place) {
            Item::ShellCommand(command) => Some(command),
            _ => None,
        }
    }

    /// The `!` command of this session that runs.
    pub fn running_shell(&self) -> Option<&ShellCommand> {
        self.timeline.items().iter().find_map(|item| match item {
            Item::ShellCommand(command) if command.running() => Some(command),
            _ => None,
        })
    }

    /// Whether the session has a compaction that shows an active spinner.
    pub fn has_active_compaction(&self) -> bool {
        !self.active_compactions.is_empty()
    }

    /// A child session. Its state is unknown until the agent reports one.
    pub(crate) fn child(id: SessionId, parent: SessionId) -> Self {
        let mut session = Session::empty(id, ReportedState::Unknown);
        session.parent = Some(parent);
        session
    }

    fn empty(id: SessionId, reported: ReportedState) -> Self {
        Session {
            id,
            parent: None,
            cwd: None,
            additional_directories: None,
            title: None,
            description: None,
            can_cancel: false,
            stopping: false,
            announced_at: None,
            idle_seen: false,
            idle_at: None,
            child_summaries: HashMap::new(),
            last_activity: None,
            reported,
            last_turn: None,
            last_turn_elapsed: None,
            turn_started: None,
            timeline: Timeline::default(),
            plans: Vec::new(),
            plan_recent: Vec::new(),
            plan_gone: Vec::new(),
            plan_open: false,
            config_options: Vec::new(),
            commands: Vec::new(),
            context: None,
            cost: None,
            last_usage: None,
            terminals: HashMap::new(),
            terminal_calls: HashMap::new(),
            requests: Vec::new(),
            queue: Vec::new(),
            queue_drafts: Vec::new(),
            queue_paused: false,
            sending: None,
            send_on_end: false,
            deferred_turn_end: None,
            draft: Draft::default(),
            shell_chips: Vec::new(),
            review: crate::review::ReviewMemory::default(),
            suggestions: Vec::new(),
            cursors: Vec::new(),
            fork_source: None,
            background: None,
            setup: Setup::Ready,
            interrupting: false,
            turn_clock: None,
            turns_begun: 0,
            ignored_note: None,
            turn_usage: None,
            dimmed: Vec::new(),
            newest_item: None,
            active_compactions: HashSet::new(),
            transcript: TranscriptView::default(),
            unread: false,
            disconnected: false,
            lost: false,
        }
    }

    /// The state of the work of the session.
    pub fn activity(&self) -> Activity {
        if !self.requests.is_empty() {
            return Activity::RequiresAction;
        }
        match self.reported {
            ReportedState::Idle => Activity::Idle,
            ReportedState::Running => Activity::Running,
            ReportedState::RequiresAction => Activity::RequiresAction,
            ReportedState::Unknown => Activity::Unknown,
            ReportedState::Other(_) => Activity::Busy,
        }
    }

    /// The act of the session: the act of the first row of the act table
    /// that applies, such as `Running cargo test`.
    pub fn act(&self, display: crate::safety::DisplayOptions) -> String {
        if self.interrupting {
            return "Interrupting".to_owned();
        }
        let activity = self.activity();
        if activity == Activity::RequiresAction {
            return "Waiting for you".to_owned();
        }
        let items = self.timeline.items();
        if activity == Activity::Running {
            match self.newest_item().and_then(|at| items.get(at)) {
                Some(Item::Message(message)) if message.kind == MessageKind::Thought => {
                    return "Thinking".to_owned();
                }
                // An open `think` tool call streams as a thought.
                Some(Item::ToolCall(call))
                    if call.kind == ToolKind::Think && call.status.is_open() =>
                {
                    return "Thinking".to_owned();
                }
                Some(Item::Message(message)) if message.kind == MessageKind::Agent => {
                    return "Writing".to_owned();
                }
                _ => {}
            }
        }
        let open = items.iter().rev().find_map(|item| match item {
            Item::ToolCall(call) if call.status.is_open() && call.kind != ToolKind::Think => {
                Some(call)
            }
            _ => None,
        });
        let Some(call) = open else {
            return "Working".to_owned();
        };
        let verb = match call.kind {
            ToolKind::Read | ToolKind::Search | ToolKind::Fetch => "Exploring",
            ToolKind::Edit | ToolKind::Delete | ToolKind::Move => "Editing",
            ToolKind::Execute => "Running",
            _ => return "Working".to_owned(),
        };
        let name = crate::transcript::tool::call_name(call, self, display);
        format!("{verb} {name}")
    }

    /// Count one message that `lott` ignored in the note of the turn, or in the
    /// note of the time outside a turn. `label` is the end of the note, such
    /// as `F12 log`. The count changes in place.
    pub(crate) fn note_ignored(&mut self, label: &str, ascii: bool) {
        let epoch = (self.turns_begun, self.activity() != Activity::Idle);
        let dot = if ascii { " - " } else { " · " };
        let text = |count: usize| {
            let words = if count == 1 { "message" } else { "messages" };
            format!("lott ignored {count} {words}{dot}{label}")
        };
        if let Some(note) = &mut self.ignored_note
            && note.epoch == epoch
            && let Some(Item::Note(shown)) = self.timeline.items().get(note.place)
            && shown.kind == NoteKind::Information
        {
            note.count += 1;
            let count = note.count;
            if let Item::Note(shown) = self.timeline.at_mut(note.place) {
                shown.text = text(count);
            }
            return;
        }
        let place = self.timeline.push(Item::Note(Note {
            kind: NoteKind::Information,
            text: text(1),
        }));
        self.ignored_note = Some(IgnoredNote {
            epoch,
            place,
            count: 1,
        });
    }

    /// The time of the current turn at `now`, without the time that the
    /// session waited for the user. `None`: no turn runs.
    pub fn elapsed(&self, now: Instant) -> Option<Duration> {
        self.turn_clock.as_ref().map(|clock| clock.elapsed(now))
    }

    /// The timeline places of the items that show dim, as ranges.
    pub(crate) fn dimmed_ranges(&self) -> &[std::ops::Range<usize>] {
        &self.dimmed
    }

    /// Whether the item at `index` of the timeline shows dim, because the
    /// agent dropped it from its context.
    pub fn is_dimmed(&self, index: usize) -> bool {
        self.dimmed.iter().any(|range| range.contains(&index))
    }

    /// Whether a prompt sent into a busy turn waits for the agent to take it.
    pub fn sending_content(&self) -> Option<&[ContentBlock]> {
        self.sending.as_ref().map(|s| s.content.as_slice())
    }

    /// Keep `queue_drafts` aligned with `queue` even if `queue` was modified
    /// directly.
    fn sync_queue_drafts(&mut self) {
        self.queue_drafts.resize(self.queue.len(), None);
    }

    /// Append a prompt to the end of the queue.
    pub(crate) fn enqueue_back(&mut self, content: PromptContent, draft: Option<Draft>) {
        self.sync_queue_drafts();
        self.queue.push(content);
        self.queue_drafts.push(draft);
    }

    /// Insert a prompt at the front of the queue.
    pub(crate) fn enqueue_front(&mut self, content: PromptContent, draft: Option<Draft>) {
        self.sync_queue_drafts();
        self.queue.insert(0, content);
        self.queue_drafts.insert(0, draft);
    }

    /// Remove and return the prompt at `index`.
    pub(crate) fn remove_queued(&mut self, index: usize) -> Option<(PromptContent, Option<Draft>)> {
        if index >= self.queue.len() {
            return None;
        }
        self.sync_queue_drafts();
        let content = self.queue.remove(index);
        let draft = self.queue_drafts.remove(index);
        if self.queue.is_empty() {
            self.queue_paused = false;
        }
        Some((content, draft))
    }

    /// Swap two queued prompts by index.
    pub(crate) fn swap_queued(&mut self, a: usize, b: usize) {
        if a < self.queue.len() && b < self.queue.len() {
            self.sync_queue_drafts();
            self.queue.swap(a, b);
            self.queue_drafts.swap(a, b);
        }
    }

    /// Pause the queue when the session becomes disconnected. A prompt that
    /// waited for the agent goes back to the front of the queue.
    pub(crate) fn disconnect(&mut self) {
        self.disconnected = true;
        self.reported = ReportedState::Idle;
        self.turn_started = None;
        self.turn_clock = None;
        self.turn_usage = None;
        self.requests.clear();
        self.stop_open_tool_calls(false);
        self.end_running_terminals();
        self.interrupting = false;
        self.send_on_end = false;
        self.deferred_turn_end = None;
        if let Some(sending) = self.sending.take() {
            self.enqueue_front(sending.content, sending.draft);
        }
        if !self.queue.is_empty() {
            self.queue_paused = true;
        }
    }

    /// The agent process of a child session is gone: the child cannot be
    /// stopped, a state other than `idle` is unknown, and nothing waits.
    pub(crate) fn disconnect_child(&mut self) {
        self.can_cancel = false;
        self.stopping = false;
        if self.reported != ReportedState::Idle {
            self.reported = ReportedState::Unknown;
        }
        self.turn_started = None;
        self.turn_clock = None;
        self.turn_usage = None;
        self.requests.clear();
        self.stop_open_tool_calls(false);
        self.end_running_terminals();
    }

    /// The parent opens again: the child has no state and no cancel permission.
    pub(crate) fn forget_activity(&mut self) {
        self.can_cancel = false;
        self.stopping = false;
        self.reported = ReportedState::Unknown;
    }

    /// Interrupt the turn: each tool call of the turn that is not final gets
    /// the status `cancelled`, and the requests that wait for the user close.
    pub(crate) fn interrupt(&mut self) {
        self.interrupting = true;
        let start = self.turn_start();
        for item in &mut self.timeline.items_mut()[start..] {
            if let Item::ToolCall(call) = item
                && !call.status.is_final()
            {
                call.status = ToolStatus::Cancelled;
                call.timing.duration = None;
            }
        }
        let closed: Vec<ToolCallId> = self
            .requests
            .iter()
            .filter_map(|request| match &request.kind {
                RequestKind::Permission { tool_call, .. } => tool_call.clone(),
                RequestKind::Question(_) => None,
            })
            .collect();
        for id in closed {
            if let Some(place) = self.timeline.place_of(&ItemKey::ToolCall(id))
                && let Item::ToolCall(call) = self.timeline.at_mut(place)
            {
                call.permission = Some(PermissionOutcome::Cancelled);
            }
        }
        self.requests.retain(|request| {
            !matches!(
                request.kind,
                RequestKind::Permission { .. } | RequestKind::Question(_)
            )
        });
    }

    /// The user answered the permission request `id`: it leaves the list, its
    /// wait stops and its tool call keeps the outcome.
    pub(crate) fn answer_request(
        &mut self,
        id: &RequestId,
        outcome: PermissionOutcome,
        now: Instant,
    ) {
        let Some(index) = self.requests.iter().position(|request| request.id == *id) else {
            return;
        };
        let request = self.requests.remove(index);
        self.stop_waiting_for_user(&request, now);
        if let RequestKind::Permission {
            tool_call: Some(call),
            ..
        } = request.kind
            && let Some(place) = self.timeline.place_of(&ItemKey::ToolCall(call))
            && let Item::ToolCall(call) = self.timeline.at_mut(place)
        {
            call.permission = Some(outcome);
        }
    }

    /// Whether a tool call of the timeline is in progress.
    /// Whether a tool call shows an elapsed time that changes each second:
    /// an open tool call of a run row of quiet detail that is not from a
    /// replay, or a child that works.
    pub fn has_running_time(&self) -> bool {
        let quiet = self.transcript.detail == crate::settings::Detail::Quiet;
        let open_call = self.timeline.items().iter().any(|item| {
            matches!(item, Item::ToolCall(call)
                if quiet
                    && call.status.is_open()
                    && !call.timing.replayed)
        });
        let working_child = self.child_summaries.values().any(|child| {
            matches!(child.mark, SessionMark::Working | SessionMark::NeedsUser)
                && child.started.is_some()
                && child.ended.is_none()
        });
        open_call || working_child
    }

    pub fn has_in_progress_tool_call(&self) -> bool {
        self.timeline.items().iter().any(
            |item| matches!(item, Item::ToolCall(call) if call.status == ToolStatus::InProgress),
        )
    }

    /// Each open tool call gets the status `stopped`, or `cancelled` after an
    /// interrupt of the turn. The agent did not report an end, so `lott` sets
    /// the status and shows no duration. A later update changes it again.
    pub(crate) fn stop_open_tool_calls(&mut self, interrupted: bool) {
        let status = if interrupted {
            ToolStatus::Cancelled
        } else {
            ToolStatus::Stopped
        };
        let open: Vec<usize> = self
            .timeline
            .items()
            .iter()
            .enumerate()
            .filter_map(|(place, item)| match item {
                Item::ToolCall(call) if call.status.is_open() => Some(place),
                _ => None,
            })
            .collect();
        for place in open {
            if let Item::ToolCall(call) = self.timeline.at_mut(place) {
                call.status = status;
                call.timing.duration = None;
            }
        }
    }

    /// Each display terminal that runs shows that it ended.
    fn end_running_terminals(&mut self) {
        let ended: Vec<TerminalId> = self
            .terminals
            .values_mut()
            .filter(|terminal| terminal.exit.is_none())
            .map(|terminal| {
                terminal.exit = Some(TerminalExit::default());
                terminal.id.clone()
            })
            .collect();
        for id in ended {
            self.touch_terminal_call(&id);
        }
    }

    /// The tool calls that show the terminal change, so their rows are drawn
    /// again.
    fn touch_terminal_call(&mut self, id: &TerminalId) {
        for call in self.terminal_calls.get(id).into_iter().flatten() {
            if let Some(place) = self.timeline.place_of(&ItemKey::ToolCall(call.clone())) {
                self.timeline.at_mut(place);
            }
        }
    }

    /// Note that the tool call `call` shows the terminal `terminal`.
    fn show_terminal(&mut self, terminal: &TerminalId, call: &ToolCallId) {
        let calls = self.terminal_calls.entry(terminal.clone()).or_default();
        if !calls.contains(call) {
            calls.push(call.clone());
        }
    }

    /// The place of the user message of the current turn.
    fn turn_start(&self) -> usize {
        self.timeline
            .items()
            .iter()
            .rposition(|item| {
                matches!(
                    item,
                    Item::Message(Message {
                        kind: MessageKind::User,
                        prompt: Some(_),
                        ..
                    })
                )
            })
            .unwrap_or(0)
    }

    /// The plan with this ID.
    pub fn plan(&self, id: &PlanId) -> Option<&Plan> {
        self.plans
            .iter()
            .find(|(plan_id, _)| plan_id == id)
            .map(|(_, plan)| plan)
    }

    /// Apply each update that changes only this session.
    pub(crate) fn apply(&mut self, update: SessionUpdate, time: Option<SystemTime>, now: Instant) {
        let before = self.activity();
        let updated_plan = match &update {
            SessionUpdate::Plan { id, .. } => Some(id.clone()),
            _ => None,
        };
        let newest = self.newest_item;
        let media = update.carries_media();
        self.apply_update(update, time, now);
        if media {
            self.limit_media();
        }
        self.end_thought(newest, now);
        self.track_turn(before, now);
        self.track_plans(before, updated_plan);
    }

    /// Keep at most [`MEDIA_LIMIT`] bytes of media data. The oldest blocks
    /// lose their data first, and keep their labels.
    fn limit_media(&mut self) {
        let mut total: u64 = 0;
        for item in self.timeline.items() {
            for_each_media(item, &mut |size, data| {
                if data.is_some() {
                    total += size;
                }
            });
        }
        if total <= MEDIA_LIMIT {
            return;
        }
        for item in self.timeline.items_mut() {
            for_each_media_mut(item, &mut |size, data| {
                if total > MEDIA_LIMIT && data.take().is_some() {
                    total -= size;
                }
            });
        }
    }

    /// A thought ends when another item gets the newest update, and when the
    /// session is not `running`.
    fn end_thought(&mut self, before: Option<usize>, now: Instant) {
        let moved = self.newest_item != before;
        for place in [before, self.newest_item].into_iter().flatten() {
            let ends = (moved && Some(place) == before) || self.activity() != Activity::Running;
            if ends
                && let Some(Item::Message(message)) = self.timeline.items().get(place)
                && message.kind == MessageKind::Thought
                && message.thought_clock.first.is_some()
                && message.thought_clock.end.is_none()
                && let Item::Message(message) = self.timeline.at_mut(place)
            {
                message.thought_clock.end = Some(now);
            }
        }
    }

    /// Take the row of a plan away when the session is `idle` and the plan has
    /// no work left. The check runs when the session becomes `idle` and when
    /// a plan changes in an `idle` session. The check covers each plan.
    fn track_plans(&mut self, before: Activity, updated: Option<PlanId>) {
        if self.activity() != Activity::Idle {
            return;
        }
        let done: Vec<PlanId> = self
            .plans
            .iter()
            .filter(|(_, plan)| (before != Activity::Idle || updated.is_some()) && plan.is_done())
            .map(|(id, _)| id.clone())
            .collect();
        for id in done {
            if !self.plan_gone.contains(&id) {
                self.plan_gone.push(id);
            }
        }
    }

    /// Start the clock of a turn that leaves `idle`, and stop it while the
    /// session waits for the user.
    fn track_turn(&mut self, before: Activity, now: Instant) {
        let after = self.activity();
        if before == Activity::Idle && after != Activity::Idle {
            self.turns_begun += 1;
            self.turn_clock.get_or_insert(TurnClock {
                started: now,
                paused: Duration::ZERO,
                waiting_since: None,
            });
        }
        let Some(clock) = &mut self.turn_clock else {
            return;
        };
        let waiting = after == Activity::RequiresAction;
        match (clock.waiting_since, waiting) {
            (None, true) => clock.waiting_since = Some(now),
            (Some(since), false) => {
                clock.paused += now.saturating_duration_since(since);
                clock.waiting_since = None;
            }
            _ => {}
        }
    }

    fn apply_update(&mut self, update: SessionUpdate, time: Option<SystemTime>, now: Instant) {
        match update {
            SessionUpdate::MessageChunk { kind, id, block } => {
                self.message_chunk(kind, id, block, time.map(|_| now))
            }
            SessionUpdate::Message { kind, id, content } => {
                let (place, item) = self
                    .timeline
                    .upsert_place(ItemKey::Message(kind, id.clone()), || {
                        Item::Message(Message::new(kind, Some(id)))
                    });
                if let Item::Message(message) = item {
                    if let Some(prompt) = &mut message.prompt
                        && !matches!(content, Field::Keep)
                    {
                        prompt.echoed = true;
                    }
                    content.apply_list(&mut message.content);
                    // The first update of a live thought starts its clock.
                    if kind == MessageKind::Thought && message.thought_clock.first.is_none() {
                        message.thought_clock.first = time.map(|_| now);
                    }
                }
                self.newest_item = Some(place);
            }
            SessionUpdate::PromptSent { prompt, content } => {
                if self.sending.as_ref().is_some_and(|s| s.prompt == prompt) {
                    self.sending = None;
                }
                self.queue_paused = false;
                // Keep one user message when a prompt is retried after login.
                let already_present = self.timeline.items().iter().any(|item| {
                    matches!(
                        item,
                        Item::Message(Message {
                            kind: MessageKind::User,
                            prompt: Some(sent),
                            ..
                        }) if sent.id == prompt
                    )
                });
                if !already_present {
                    let place = self.timeline.push(Item::Message(Message {
                        content,
                        prompt: Some(SentPrompt {
                            id: prompt,
                            echoed: false,
                        }),
                        sent_at: time,
                        ..Message::new(MessageKind::User, None)
                    }));
                    self.newest_item = Some(place);
                }
            }
            SessionUpdate::PromptAccepted { prompt, message_id } => {
                self.prompt_accepted(prompt, message_id)
            }
            SessionUpdate::ToolCall(update) => self.tool_call(*update, time.is_none(), now),
            SessionUpdate::ToolCallContentChunk { id, content } => {
                if let ToolContent::Terminal(terminal) = &content {
                    self.show_terminal(terminal, &id);
                }
                let (place, call) = self.tool_call_mut_place(id);
                call.content.push(content);
                self.newest_item = Some(place);
            }
            SessionUpdate::StaleToolCalls => self.stop_open_tool_calls(self.interrupting),
            SessionUpdate::PermissionAnswered { tool_call, outcome } => {
                if let Some(place) = self.timeline.place_of(&ItemKey::ToolCall(tool_call))
                    && let Item::ToolCall(call) = self.timeline.at_mut(place)
                {
                    call.permission = Some(outcome);
                }
            }
            SessionUpdate::Terminal(update) => self.terminal(update),
            SessionUpdate::TerminalOutput { id, data } => {
                let terminal = self.terminal_mut(id.clone());
                terminal.output.extend(data);
                terminal.limit_output();
                self.touch_terminal_call(&id);
            }
            SessionUpdate::Plan { id, plan } => {
                self.plan_recent.retain(|plan_id| *plan_id != id);
                self.plan_recent.push(id.clone());
                // Each plan update brings the rows back.
                self.plan_gone.clear();
                match self.plans.iter_mut().find(|p| p.0 == id) {
                    Some(entry) => entry.1 = plan,
                    None => self.plans.push((id, plan)),
                }
            }
            SessionUpdate::PlanRemoved { id } => {
                self.plans.retain(|(plan_id, _)| *plan_id != id);
                self.plan_recent.retain(|plan_id| *plan_id != id);
                self.plan_gone.retain(|plan_id| *plan_id != id);
            }
            SessionUpdate::ConfigOptions(options) => self.set_config_options(options),
            SessionUpdate::OptionSet {
                outcome: Ok(Some(options)),
                ..
            } => self.set_config_options(options),
            SessionUpdate::OptionSet { .. } => {}
            SessionUpdate::Commands(commands) => self.commands = commands,
            SessionUpdate::Usage { context, cost } => {
                context.apply(&mut self.context);
                cost.apply(&mut self.cost);
            }
            SessionUpdate::Info { title, updated_at } => {
                title.apply(&mut self.title);
                updated_at.apply(&mut self.last_activity);
            }
            SessionUpdate::State(report) => {
                self.state(report.state, report.stop_reason, time, now);
                self.background = report.background;
            }
            SessionUpdate::SessionMessage(update) => {
                let update = *update;
                let (place, message) = self.session_message_mut(update.id);
                update.sender.apply(&mut message.sender);
                update.recipient.apply(&mut message.recipient);
                update.sender_message.apply(&mut message.sender_message);
                update
                    .recipient_message
                    .apply(&mut message.recipient_message);
                update.content.apply_list(&mut message.content);
                self.newest_item = Some(place);
            }
            SessionUpdate::SessionMessageChunk { id, block } => {
                let (place, message) = self.session_message_mut(id);
                message.content.push(block);
                self.newest_item = Some(place);
            }
            SessionUpdate::Compaction(update) => {
                let id = update.id.clone();
                let (place, compaction) = self.compaction_mut(update.id);
                update
                    .status
                    .apply_or(&mut compaction.status, CompactionStatus::InProgress);
                update.summary.apply_list(&mut compaction.summary);
                update.error.apply(&mut compaction.error);
                let active = compaction.status.is_active();
                if active {
                    self.active_compactions.insert(id);
                } else {
                    self.active_compactions.remove(&id);
                }
                self.newest_item = Some(place);
            }
            SessionUpdate::CompactionSummaryChunk { id, block } => {
                let key_id = id.clone();
                let (place, compaction) = self.compaction_mut(id);
                compaction.summary.push(block);
                let active = compaction.status.is_active();
                if active {
                    self.active_compactions.insert(key_id);
                }
                self.newest_item = Some(place);
            }
            SessionUpdate::Notice(notice) => {
                let place = self.timeline.push(Item::Notice(notice));
                self.newest_item = Some(place);
            }
            SessionUpdate::Note(note) => {
                let place = self.timeline.push(Item::Note(note));
                self.newest_item = Some(place);
            }
            SessionUpdate::ShellCommand(command) => {
                let place = self.timeline.push(Item::ShellCommand(*command));
                self.newest_item = Some(place);
            }
            // A child session shows no suggestion.
            SessionUpdate::Cursor(update) => super::cursor::apply(&mut self.cursors, update),
            SessionUpdate::Suggestions(suggestions) => {
                if self.parent.is_none() {
                    self.suggestions = suggestions;
                }
            }
            SessionUpdate::RequestWaiting(request) => {
                self.wait_for_user(&request, now);
                self.requests.push(request);
            }
            SessionUpdate::RequestEnded(id) => {
                let ended: Vec<PendingRequest> = self
                    .requests
                    .iter()
                    .filter(|request| request.id == id)
                    .cloned()
                    .collect();
                for request in &ended {
                    self.stop_waiting_for_user(request, now);
                }
                self.requests.retain(|request| request.id != id);
            }
            SessionUpdate::QuestionComplete(id) => complete_question(&mut self.requests, &id),
            SessionUpdate::TurnUsage(usage) => {
                self.last_usage = Some(usage);
                if self.reported != ReportedState::Idle {
                    self.turn_usage = Some(usage);
                } else if let Some(turn) = &mut self.last_turn {
                    turn.usage = Some(usage);
                }
            }
            SessionUpdate::TurnDropped => {
                let start = self.turn_start();
                self.dimmed.push(start..self.timeline.items().len());
            }
            SessionUpdate::PromptReturned(content) => {
                let draft = self.sending.take().and_then(|s| s.draft);
                self.enqueue_front(content, draft);
            }
            SessionUpdate::PromptNotSent { prompt, cause } => {
                if let Some(place) = self.timeline.position(|item| {
                    matches!(item, Item::Message(Message { prompt: Some(p), .. }) if p.id == prompt)
                }) && let Item::Message(message) = self.timeline.at_mut(place)
                {
                    message.not_sent = Some(crate::safe_text(&cause));
                }
            }
            // The store of the sessions applies an announcement.
            SessionUpdate::Subagent(_) => {}
        }
    }

    /// A chunk with an ID joins the item with that ID. A chunk without an ID
    /// joins the last item when that item has the same kind and no ID.
    fn message_chunk(
        &mut self,
        kind: MessageKind,
        id: Option<MessageId>,
        block: ContentBlock,
        live: Option<Instant>,
    ) {
        self.message_chunk_at(kind, id, block);
        // The first chunk of a live thought starts its clock.
        if kind == MessageKind::Thought
            && let Some(place) = self.newest_item
            && let Some(Item::Message(message)) = self.timeline.items().get(place)
            && message.thought_clock.first.is_none()
            && let Some(now) = live
            && let Item::Message(message) = self.timeline.at_mut(place)
        {
            message.thought_clock.first = Some(now);
        }
    }

    fn message_chunk_at(&mut self, kind: MessageKind, id: Option<MessageId>, block: ContentBlock) {
        if let Some(id) = id {
            let (place, item) = self
                .timeline
                .upsert_place(ItemKey::Message(kind, id.clone()), || {
                    Item::Message(Message::new(kind, Some(id)))
                });
            if let Item::Message(message) = item {
                match &mut message.prompt {
                    Some(prompt) if !prompt.echoed => {
                        prompt.echoed = true;
                        message.content = vec![block];
                    }
                    _ => message.content.push(block),
                }
            }
            self.newest_item = Some(place);
            return;
        }
        let last_place = self.timeline.items().len().saturating_sub(1);
        if let Some(Item::Message(last)) = self.timeline.last_mut()
            && last.kind == kind
            && last.id.is_none()
        {
            match &mut last.prompt {
                // The first echo of the prompt replaces its content.
                Some(prompt) if !prompt.echoed => {
                    prompt.echoed = true;
                    last.content = vec![block];
                }
                _ => last.content.push(block),
            }
            self.newest_item = Some(last_place);
            return;
        }
        let mut message = Message::new(kind, None);
        message.content.push(block);
        let place = self.timeline.push(Item::Message(message));
        self.newest_item = Some(place);
    }

    /// The prompt gets the message ID. An item that already has that ID
    /// becomes one item with the prompt, at the place of the prompt.
    fn prompt_accepted(&mut self, prompt: PromptId, id: MessageId) {
        let Some(place) = self.timeline.position(
            |item| matches!(item, Item::Message(Message { prompt: Some(p), .. }) if p.id == prompt),
        ) else {
            return;
        };
        let key = ItemKey::Message(MessageKind::User, id.clone());
        let mut place = place;
        let earlier = match self.timeline.place_of(&key) {
            Some(other) if other != place => {
                if other < place {
                    place -= 1;
                }
                self.transcript.on_item_removed(other);
                if let Some(newest) = &mut self.newest_item {
                    if *newest == other {
                        *newest = place;
                    } else if *newest > other {
                        *newest -= 1;
                    }
                }
                if let Some(note) = &mut self.ignored_note {
                    if note.place == other {
                        self.ignored_note = None;
                    } else if note.place > other {
                        note.place -= 1;
                    }
                }
                match self.timeline.remove(other) {
                    Item::Message(message) => Some(message.content),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Item::Message(message) = self.timeline.at_mut(place) {
            message.id = Some(id);
            if let Some(content) = earlier {
                message.content = content;
                if let Some(sent) = &mut message.prompt {
                    sent.echoed = true;
                }
            }
        }
        self.timeline.index();
    }

    /// The name of the current mode of the session.
    pub(crate) fn mode_name(&self) -> Option<String> {
        crate::config_ui::option_by_category(&self.config_options, "mode")
            .and_then(crate::config_ui::current_display_name)
    }

    /// New config options. The first mode update after the start of a
    /// `switch_mode` tool call gives its new mode.
    fn set_config_options(&mut self, options: Vec<ConfigOption>) {
        let mode_value = |options: &[ConfigOption]| {
            crate::config_ui::option_by_category(options, "mode")
                .and_then(crate::config_ui::current_value)
        };
        let before = mode_value(&self.config_options);
        self.config_options = options;
        // An update that does not change the mode is not a mode update.
        if mode_value(&self.config_options) == before {
            return;
        }
        let Some(mode) = self.mode_name() else {
            return;
        };
        let waiting: Vec<usize> = self
            .timeline
            .items()
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                matches!(item, Item::ToolCall(call)
                    if call.kind == ToolKind::SwitchMode
                        && call.mode_from.is_some()
                        && call.mode_to.is_none())
            })
            .map(|(place, _)| place)
            .collect();
        for place in waiting {
            if let Item::ToolCall(call) = self.timeline.at_mut(place) {
                call.mode_to = Some(mode.clone());
            }
        }
    }

    fn tool_call(&mut self, update: ToolCallUpdate, replay: bool, now: Instant) {
        if let Field::Value(content) = &update.content {
            for item in content {
                if let ToolContent::Terminal(terminal) = item {
                    self.show_terminal(terminal, &update.id);
                }
            }
        }
        let mode = self.mode_name();
        let (place, call) = self.tool_call_mut_place(update.id);
        if call.timing.first.is_none() {
            call.timing.first = Some(now);
            call.timing.replayed = replay;
        }
        let status = update.status.clone();
        update.title.apply(&mut call.title);
        update.name.apply(&mut call.name);
        update.kind.apply_or(&mut call.kind, ToolKind::Other);
        if call.kind == ToolKind::SwitchMode && call.mode_from.is_none() {
            call.mode_from = mode;
        }
        update
            .status
            .apply_or(&mut call.status, ToolStatus::Pending);
        if !matches!(status, Field::Keep) {
            call.timing.record_status(call.status, now);
        }
        update.content.apply_list(&mut call.content);
        update.locations.apply_list(&mut call.locations);
        update.raw_input.apply(&mut call.raw_input);
        update.raw_output.apply(&mut call.raw_output);
        update.can_cancel.apply_or(&mut call.can_cancel, false);
        self.newest_item = Some(place);
    }

    fn tool_call_mut_place(&mut self, id: ToolCallId) -> (usize, &mut ToolCall) {
        let key = ItemKey::ToolCall(id.clone());
        match self
            .timeline
            .upsert_place(key, || Item::ToolCall(ToolCall::new(id)))
        {
            (place, Item::ToolCall(call)) => (place, call),
            _ => unreachable!("the key of a tool call names a tool call"),
        }
    }

    fn terminal(&mut self, update: TerminalUpdate) {
        let id = update.id.clone();
        let terminal = self.terminal_mut(update.id);
        update.command.apply(&mut terminal.command);
        update.cwd.apply(&mut terminal.cwd);
        update.size.apply(&mut terminal.size);
        if !matches!(update.output, Field::Keep) {
            terminal.dropped = false;
        }
        update.output.apply_list(&mut terminal.output);
        terminal.limit_output();
        update.exit.apply(&mut terminal.exit);
        update.can_cancel.apply_or(&mut terminal.can_cancel, false);
        self.touch_terminal_call(&id);
    }

    /// A permission request of a tool call starts to wait for the user.
    fn wait_for_user(&mut self, request: &PendingRequest, now: Instant) {
        if let RequestKind::Permission {
            details: None,
            tool_call: Some(id),
            ..
        } = &request.kind
            && let Some(place) = self.timeline.place_of(&ItemKey::ToolCall(id.clone()))
            && let Item::ToolCall(call) = self.timeline.at_mut(place)
        {
            call.timing.waiting_since.get_or_insert(now);
        }
    }

    /// A permission request of a tool call got its answer. The wait does not count.
    fn stop_waiting_for_user(&mut self, request: &PendingRequest, now: Instant) {
        if let RequestKind::Permission {
            details: None,
            tool_call: Some(id),
            ..
        } = &request.kind
            && let Some(place) = self.timeline.place_of(&ItemKey::ToolCall(id.clone()))
            && let Item::ToolCall(call) = self.timeline.at_mut(place)
            && let Some(since) = call.timing.waiting_since.take()
        {
            call.timing.waited += now.saturating_duration_since(since);
        }
    }

    fn terminal_mut(&mut self, id: TerminalId) -> &mut Terminal {
        self.terminals
            .entry(id.clone())
            .or_insert_with(|| Terminal::new(id))
    }

    fn session_message_mut(&mut self, id: MessageId) -> (usize, &mut SessionMessage) {
        let key = ItemKey::SessionMessage(id.clone());
        let make = || {
            Item::SessionMessage(SessionMessage {
                id,
                sender: None,
                recipient: None,
                sender_message: None,
                recipient_message: None,
                content: Vec::new(),
            })
        };
        match self.timeline.upsert_place(key, make) {
            (place, Item::SessionMessage(message)) => (place, message),
            _ => unreachable!("the key of a session message names a session message"),
        }
    }

    fn compaction_mut(&mut self, id: CompactionId) -> (usize, &mut Compaction) {
        let key = ItemKey::Compaction(id.clone());
        let make = || {
            Item::Compaction(Compaction {
                id,
                status: CompactionStatus::InProgress,
                summary: Vec::new(),
                error: None,
            })
        };
        match self.timeline.upsert_place(key, make) {
            (place, Item::Compaction(compaction)) => (place, compaction),
            _ => unreachable!("the key of a compaction names a compaction"),
        }
    }

    /// A change from `idle` starts a turn. The next `idle` ends it, and
    /// writes the notes of the turn end. A second `idle` is not a turn end,
    /// and its stop reason does not count.
    pub(crate) fn state(
        &mut self,
        state: ReportedState,
        stop_reason: Option<StopReason>,
        time: Option<SystemTime>,
        now: Instant,
    ) {
        let was_idle = self.reported == ReportedState::Idle;
        let is_idle = state == ReportedState::Idle;
        if is_idle && !self.idle_seen {
            self.idle_seen = true;
            self.idle_at = time.map(|_| now);
        }
        if was_idle && !is_idle {
            self.turn_started = time;
            self.deferred_turn_end = None;
        } else if !was_idle && is_idle {
            self.turn_started = None;
            self.interrupting = false;
            let usage = self.turn_usage.take();
            let elapsed = self.turn_clock.take().map(|clock| clock.elapsed(now));
            // A replay writes no note. A child session writes the note of the
            // stop reason only.
            if time.is_some() && self.parent.is_none() {
                self.write_turn_end(stop_reason.as_ref(), usage, elapsed.unwrap_or_default());
            } else if time.is_some()
                && let Some((kind, text)) = crate::turn::stop_note(stop_reason.as_ref())
            {
                let place = self.timeline.push(Item::Note(Note { kind, text }));
                self.newest_item = Some(place);
            }
            self.last_turn = Some(TurnEnd { stop_reason, usage });
            self.last_turn_elapsed = elapsed;
        }
        self.reported = state;
    }

    /// The one turn end row: the stop note, the time and the tokens.
    fn write_turn_end(
        &mut self,
        stop: Option<&StopReason>,
        usage: Option<TokenUse>,
        elapsed: Duration,
    ) {
        let (kind, text) = crate::turn::turn_end_row(stop, usage, elapsed);
        let place = self.timeline.push(Item::Note(Note { kind, text }));
        self.newest_item = Some(place);
    }
}

impl SessionUpdate {
    /// The update adds an image or an audio block that has data.
    fn carries_media(&self) -> bool {
        let has_data = |block: &ContentBlock| {
            matches!(
                block,
                ContentBlock::Image { data: Some(_), .. }
                    | ContentBlock::Audio { data: Some(_), .. }
            )
        };
        let tool_has_data = |content: &ToolContent| matches!(content, ToolContent::Content(block) if has_data(block));
        match self {
            SessionUpdate::MessageChunk { block, .. } => has_data(block),
            SessionUpdate::Message {
                content: Field::Value(blocks),
                ..
            } => blocks.iter().any(has_data),
            SessionUpdate::ToolCall(call) => {
                matches!(&call.content, Field::Value(items) if items.iter().any(tool_has_data))
            }
            SessionUpdate::ToolCallContentChunk { content, .. } => tool_has_data(content),
            _ => false,
        }
    }
}

/// The most media data that a session keeps, in bytes.
pub const MEDIA_LIMIT: u64 = 50 * 1024 * 1024;

/// The size and the data of each image block and audio block of `item`.
fn for_each_media(item: &Item, visit: &mut impl FnMut(u64, &Option<Arc<[u8]>>)) {
    let mut blocks: Vec<&ContentBlock> = Vec::new();
    match item {
        Item::Message(message) => blocks.extend(&message.content),
        Item::ToolCall(call) => blocks.extend(call.content.iter().filter_map(|c| match c {
            ToolContent::Content(block) => Some(block),
            _ => None,
        })),
        _ => {}
    }
    for block in blocks {
        if let ContentBlock::Image { size, data, .. } | ContentBlock::Audio { size, data, .. } =
            block
        {
            visit(*size, data);
        }
    }
}

fn for_each_media_mut(item: &mut Item, visit: &mut impl FnMut(u64, &mut Option<Arc<[u8]>>)) {
    let mut blocks: Vec<&mut ContentBlock> = Vec::new();
    match item {
        Item::Message(message) => blocks.extend(&mut message.content),
        Item::ToolCall(call) => blocks.extend(call.content.iter_mut().filter_map(|c| match c {
            ToolContent::Content(block) => Some(block),
            _ => None,
        })),
        _ => {}
    }
    for block in blocks {
        if let ContentBlock::Image { size, data, .. } | ContentBlock::Audio { size, data, .. } =
            block
        {
            visit(*size, data);
        }
    }
}

/// Mark the question with this ID as complete.
pub(crate) fn complete_question(requests: &mut [PendingRequest], id: &RequestId) {
    for request in requests.iter_mut().filter(|request| request.id == *id) {
        if let RequestKind::Question(question) = &mut request.kind {
            question.complete = true;
        }
    }
}

/// The state of the work of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Running,
    RequiresAction,
    /// Only a child session can be `unknown`.
    Unknown,
    /// The agent reported a state that `lott` does not know.
    Busy,
}

/// The mark shown before the title of a live session in the session list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionMark {
    NeedsUser,
    Working,
    Unknown,
    Failed,
    Unread,
    Idle,
}

impl SessionMark {
    /// The symbol of this mark, in Unicode or ASCII.
    pub fn symbol(self, ascii: bool) -> &'static str {
        match (self, ascii) {
            (SessionMark::NeedsUser, _) => "!",
            (SessionMark::Working, false) => "●",
            (SessionMark::Working, true) => "*",
            (SessionMark::Unknown, _) => "?",
            (SessionMark::Failed, false) => "✗",
            (SessionMark::Failed, true) => "x",
            (SessionMark::Unread, false) => "•",
            (SessionMark::Unread, true) => "+",
            (SessionMark::Idle, false) => "○",
            (SessionMark::Idle, true) => "o",
        }
    }
}

/// The state that the agent reports. The v1 adapter reports `running` while
/// a prompt request is pending, and `idle` with the stop reason at its response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportedState {
    Idle,
    Running,
    RequiresAction,
    Unknown,
    /// A state that `lott` does not know. It keeps the text.
    Other(String),
}

/// The end of a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnEnd {
    /// `None`: the agent did not report a stop reason.
    pub stop_reason: Option<StopReason>,
    /// `None`: the agent did not report the token use of the turn.
    pub usage: Option<TokenUse>,
}

/// The token use of one turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenUse {
    /// `None`: not reported.
    pub input: Option<u64>,
    /// `None`: not reported.
    pub output: Option<u64>,
    pub total: u64,
    /// `None`: not reported.
    pub thought: Option<u64>,
    pub cached_read: Option<u64>,
    pub cached_write: Option<u64>,
}

/// The reason that a turn stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
    /// The turn failed, with the error when the agent gave one.
    Error(Option<TurnError>),
    /// A stop reason that `lott` does not know. It keeps the text.
    Other(String),
}

/// The error of a turn that failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnError {
    pub code: i64,
    pub message: String,
}

/// A report of the state of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateReport {
    pub state: ReportedState,
    pub stop_reason: Option<StopReason>,
    /// `None`: the agent did not report background work.
    pub background: Option<Vec<BackgroundWork>>,
}

/// One item of background work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackgroundWork {
    Terminal(TerminalId),
    ToolCall(ToolCallId),
    Subagent(SessionId),
    /// Work of a type that `lott` does not know. It keeps the type name.
    Other(String),
}

/// A plan of the agent. An update replaces the whole plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Items(Vec<PlanEntry>),
    Markdown {
        content: String,
        path: Option<PathBuf>,
    },
    /// A plan of a kind that `lott` does not know. It keeps the type name.
    Unknown {
        type_name: String,
    },
}

impl Plan {
    /// The plan has no work left for a row of the live area: an items plan
    /// with no pending entry and no entry in progress, or a Markdown plan.
    pub fn is_done(&self) -> bool {
        match self {
            Plan::Items(entries) => entries
                .iter()
                .all(|e| matches!(e.status, EntryStatus::Completed | EntryStatus::Cancelled)),
            Plan::Markdown { .. } | Plan::Unknown { .. } => true,
        }
    }
}

/// One entry of an items plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEntry {
    pub content: String,
    pub priority: Priority,
    pub status: EntryStatus,
}

/// The priority of a plan entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Priority {
    High,
    Medium,
    Low,
    Unknown(String),
}

/// The status of a plan entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryStatus {
    Pending,
    InProgress,
    Completed,
    Cancelled,
    Unknown(String),
}

/// A config option of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigOption {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// The category, such as `mode` or `model`. An unknown category stays as text.
    pub category: Option<String>,
    pub value: ConfigValue,
}

impl ConfigOption {
    /// Whether `lott` knows how to show and change this option type.
    pub fn is_supported(&self) -> bool {
        !matches!(self.value, ConfigValue::Unknown { .. })
    }
}

/// The values of a config option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigValue {
    Select {
        /// The ID of the current value. It can be outside the list.
        current: String,
        values: Vec<SelectValue>,
    },
    Boolean(bool),
    /// An option of a type that `lott` does not know. It keeps the type name.
    Unknown {
        type_name: String,
    },
}

/// One value of a select option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectValue {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// The group of the value, when the agent groups the values.
    pub group: Option<SelectGroup>,
}

impl SelectValue {
    /// The label of the value: its name, or its ID when the name is empty.
    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
}

/// A group of values of a select option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectGroup {
    pub id: String,
    pub name: String,
}

/// A slash command that the agent advertises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdvertisedCommand {
    pub name: String,
    pub description: String,
    pub hint: Option<String>,
    /// The agent offers the entry as a skill, not as a command.
    pub skill: bool,
}

/// The context use of a session, in tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextUse {
    pub used: u64,
    pub size: u64,
}

/// The cost of a session.
#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub amount: f64,
    pub currency: String,
}

/// A display terminal. The agent runs it and reports its output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub id: TerminalId,
    pub command: Option<String>,
    pub cwd: Option<PathBuf>,
    pub size: Option<TerminalSize>,
    /// The bytes of the output. Two chunks can share one UTF-8 sequence.
    pub output: Vec<u8>,
    /// `None`: the terminal runs.
    pub exit: Option<TerminalExit>,
    pub can_cancel: bool,
    /// The oldest output was dropped, to keep the output within its limit.
    pub dropped: bool,
}

/// The most output that `lott` keeps for one display terminal.
pub const TERMINAL_OUTPUT_LIMIT: usize = 1024 * 1024;

impl Terminal {
    fn new(id: TerminalId) -> Self {
        Terminal {
            id,
            command: None,
            cwd: None,
            size: None,
            output: Vec::new(),
            exit: None,
            can_cancel: false,
            dropped: false,
        }
    }

    /// Drop the oldest output, up to the end of a line, when it is over the limit.
    /// It drops more than needed, so that a stream of small chunks does not copy
    /// the whole output for each chunk.
    fn limit_output(&mut self) {
        if self.output.len() <= TERMINAL_OUTPUT_LIMIT {
            return;
        }
        let keep = TERMINAL_OUTPUT_LIMIT - TERMINAL_OUTPUT_LIMIT / 16;
        let from = self.output.len() - keep;
        let cut = match self.output[from..].iter().position(|&byte| byte == b'\n') {
            Some(newline) => from + newline + 1,
            None => self.output.len(),
        };
        self.output.drain(..cut);
        self.dropped = true;
    }

    /// The characters of the output.
    pub fn output_text(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }

    /// The safe styled lines of the output.
    pub fn safe_output(&self) -> crate::safety::TerminalOutput {
        if self.exit.is_some() {
            crate::safety::TerminalOutput::from_bytes(&self.output)
        } else {
            crate::safety::TerminalOutput::from_streaming(&self.output)
        }
    }
}

/// The size of a display terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}

/// The end of a display terminal. With no code and no signal, it only ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalExit {
    pub code: Option<i32>,
    pub signal: Option<String>,
}

/// A request of the agent that waits for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingRequest {
    pub id: RequestId,
    pub kind: RequestKind,
}

/// The kind of a request that waits for the user.
#[derive(Clone, Debug, PartialEq)]
pub enum RequestKind {
    Permission {
        tool_call: Option<ToolCallId>,
        /// The options, in the order of the agent.
        options: Vec<PermissionOption>,
        /// The fields of a v2 request. A v1 request has none.
        details: Option<Box<RequestDetails>>,
    },
    Question(Box<Question>),
}

/// The fields of a v2 permission request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestDetails {
    /// The title of the request. It is the title line of the dialog.
    pub title: String,
    /// The description, as Markdown.
    pub description: Option<String>,
    /// The command of a `command` subject, and its directory.
    pub command: Option<(String, Option<std::path::PathBuf>)>,
}

/// One option of a permission request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionOption {
    pub id: String,
    pub name: String,
    pub kind: OptionKind,
}

/// The kind of a permission option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    /// A kind that `lott` does not know. It keeps the text.
    Unknown(String),
}

/// A question of the agent: a form or a URL.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub message: String,
    pub mode: QuestionMode,
    /// The tool call that the question is about.
    pub tool_call: Option<ToolCallId>,
    /// The agent reported that the URL question is complete.
    pub complete: bool,
}

/// What a question asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum QuestionMode {
    Form(FormSchema),
    /// A page that the user opens.
    Url {
        elicitation_id: String,
        url: String,
    },
}

/// The schema of a form: its title, its description and its fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormSchema {
    pub title: Option<String>,
    pub description: Option<String>,
    /// The fields, in the order of the agent.
    pub fields: Vec<FormField>,
}

/// One field of a form.
#[derive(Clone, Debug, PartialEq)]
pub struct FormField {
    pub name: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub required: bool,
    pub kind: FieldKind,
    /// The value that the field starts with, as the agent gives it.
    pub default: Option<FormValue>,
}

/// The type of a field and the limits of its value.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    /// Text. With choices, the value is one of the choices.
    Text {
        choices: Option<Vec<Choice>>,
        min_length: Option<u64>,
        max_length: Option<u64>,
        /// A named format, such as `email`, `uri`, `date` or `date-time`.
        format: Option<String>,
        /// A regular expression that the value must match.
        pattern: Option<String>,
    },
    /// A number, or only a whole number.
    Number {
        integer: bool,
        minimum: Option<f64>,
        maximum: Option<f64>,
    },
    Boolean,
    /// A list of choices of which the user selects some.
    MultiChoice {
        choices: Vec<Choice>,
        min_items: Option<u64>,
        max_items: Option<u64>,
    },
    /// A field that `lott` cannot show. It keeps the type name, or is empty with no type.
    Unsupported {
        type_name: String,
    },
}

/// One choice of a field: the value to send and the text to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    /// The text to show. With no title, the value shows.
    pub title: Option<String>,
}

/// The value of one field of a form.
#[derive(Clone, Debug, PartialEq)]
pub enum FormValue {
    Text(String),
    Number(f64),
    Boolean(bool),
    /// The selected values of a multi choice field.
    List(Vec<String>),
}

/// An update of one session.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionUpdate {
    /// A chunk appends one block to a message.
    MessageChunk {
        kind: MessageKind,
        id: Option<MessageId>,
        block: ContentBlock,
    },
    /// A whole message.
    Message {
        kind: MessageKind,
        id: MessageId,
        content: Field<Vec<ContentBlock>>,
    },
    /// `lott` sent a prompt. The user message goes to the end of the timeline.
    PromptSent {
        prompt: PromptId,
        content: PromptContent,
    },
    /// The agent gave a message ID to a prompt.
    PromptAccepted {
        prompt: PromptId,
        message_id: MessageId,
    },
    ToolCall(Box<ToolCallUpdate>),
    /// A chunk appends one content item to a tool call.
    ToolCallContentChunk {
        id: ToolCallId,
        content: ToolContent,
    },
    /// The turn ended or the load ended in v1. Each open tool call gets the
    /// local status `stopped`, or `cancelled` after an interrupt.
    StaleToolCalls,
    /// The user answered a permission request of a tool call.
    PermissionAnswered {
        tool_call: ToolCallId,
        outcome: PermissionOutcome,
    },
    Terminal(TerminalUpdate),
    /// Output that appends to a display terminal.
    TerminalOutput {
        id: TerminalId,
        data: Vec<u8>,
    },
    /// The plan replaces the whole plan with that ID.
    Plan {
        id: PlanId,
        plan: Plan,
    },
    PlanRemoved {
        id: PlanId,
    },
    /// The list replaces the whole list of config options.
    ConfigOptions(Vec<ConfigOption>),
    /// The agent answered a request to set a config option.
    OptionSet {
        option: String,
        value: crate::OptionValue,
        /// `Ok(Some(options))` replaces the full list; `Ok(None)` keeps it;
        /// `Err(text)` is the error message when the agent refused the value.
        outcome: Result<Option<Vec<ConfigOption>>, String>,
    },
    /// The list replaces the whole list of agent commands.
    Commands(Vec<AdvertisedCommand>),
    Usage {
        context: Field<ContextUse>,
        cost: Field<Cost>,
    },
    Info {
        title: Field<String>,
        /// An update with no time of its own takes the time of the event.
        updated_at: Field<SystemTime>,
    },
    State(StateReport),
    /// The announcement of a child session of this session.
    Subagent(Box<SubagentUpdate>),
    SessionMessage(Box<SessionMessageUpdate>),
    /// A chunk appends one block to a session message.
    SessionMessageChunk {
        id: MessageId,
        block: ContentBlock,
    },
    Compaction(CompactionUpdate),
    /// The agent made or changed a session cursor.
    Cursor(super::CursorUpdate),
    /// A chunk appends one block to the summary of a compaction.
    CompactionSummaryChunk {
        id: CompactionId,
        block: ContentBlock,
    },
    Notice(Notice),
    Note(Note),
    ShellCommand(Box<ShellCommand>),
    /// The list replaces the whole list of prompt suggestions.
    Suggestions(Vec<PromptContent>),
    RequestWaiting(PendingRequest),
    RequestEnded(RequestId),
    /// The agent reported that the URL question with this ID is complete.
    QuestionComplete(RequestId),
    /// The token use of the turn that ended last.
    TurnUsage(TokenUse),
    /// The agent drops the current turn from its context: the user message
    /// of the turn and each item after it show dim. The v1 adapter sends it
    /// before the end of a refused turn.
    TurnDropped,
    /// A prompt that the agent did not take goes back to the front of the queue.
    PromptReturned(PromptContent),
    /// The agent did not take the prompt of an idle session (v2). Its user
    /// message gets the mark `not sent`, with the cause for the user.
    PromptNotSent {
        prompt: PromptId,
        cause: String,
    },
}

/// An update of a tool call. An unknown ID makes the tool call.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolCallUpdate {
    pub id: ToolCallId,
    pub title: Field<String>,
    pub name: Field<String>,
    /// A clear sets `other`.
    pub kind: Field<ToolKind>,
    /// A clear sets `pending`.
    pub status: Field<ToolStatus>,
    pub content: Field<Vec<ToolContent>>,
    pub locations: Field<Vec<Location>>,
    pub raw_input: Field<String>,
    pub raw_output: Field<String>,
    /// A clear removes the permission to stop the tool call.
    pub can_cancel: Field<bool>,
}

/// An update of a display terminal. An unknown ID makes the terminal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerminalUpdate {
    pub id: TerminalId,
    pub command: Field<String>,
    pub cwd: Field<PathBuf>,
    pub size: Field<TerminalSize>,
    /// A snapshot that replaces all bytes of the output.
    pub output: Field<Vec<u8>>,
    pub exit: Field<TerminalExit>,
    pub can_cancel: Field<bool>,
}

/// The announcement of a child session. An unknown ID makes the child.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubagentUpdate {
    /// The ID of the child session.
    pub session: SessionId,
    pub title: Field<String>,
    pub description: Field<String>,
    pub can_cancel: Field<bool>,
    /// A clear sets the state `unknown`.
    pub state: Field<ChildState>,
    pub cwd: Field<PathBuf>,
    pub additional_directories: Field<Vec<PathBuf>>,
}

/// The state of a child session in its announcement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildState {
    pub state: ReportedState,
    pub stop_reason: Option<StopReason>,
}

/// An update of a session message. An unknown ID makes the item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionMessageUpdate {
    pub id: MessageId,
    pub sender: Field<SessionId>,
    pub recipient: Field<SessionId>,
    pub sender_message: Field<MessageId>,
    pub recipient_message: Field<MessageId>,
    pub content: Field<Vec<ContentBlock>>,
}

/// An update of a compaction. An unknown ID makes the item, `in_progress`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompactionUpdate {
    pub id: CompactionId,
    /// A clear sets `in_progress`.
    pub status: Field<CompactionStatus>,
    pub summary: Field<Vec<ContentBlock>>,
    pub error: Field<String>,
}

/// The note of the messages that `lott` ignored: the turn that it counts, the
/// place in the timeline and the count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct IgnoredNote {
    /// The number of turns that began, and whether a turn runs.
    epoch: (u64, bool),
    place: usize,
    count: usize,
}
