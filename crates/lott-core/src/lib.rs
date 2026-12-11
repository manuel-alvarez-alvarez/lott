//! Core layer of lott. It depends on no other workspace crate.
//!
//! It holds the state of the user interface, the events that change it and
//! the port to an agent.

pub mod action;
mod agent;
pub mod attachments;
pub mod auth;
pub mod catalog;
pub mod commands;
pub mod composer;
pub mod config_ui;
pub mod diagnostics;
mod editor;
pub mod elicitation;
pub mod icons;
mod key;
mod keymap;
pub mod look;
pub mod look_ops;
pub mod mcp;
pub mod model;
pub mod mouse;
pub mod permission;
pub mod plans;
mod providers;
pub mod reader;
pub mod review;
pub mod safety;
pub mod session_index;
pub mod session_list;
mod session_ops;
pub mod settings;
pub mod shell;
mod start;
mod status;
mod subagents;
pub mod terminal_signals;
pub mod theme;
pub mod transcript;
pub mod turn;
mod viewer;
mod vim_keys;

pub use action::{Action, Context};
pub use agent::{
    Abilities, AgentCommand, AgentEvent, AgentFailure, AgentLink, AgentPort, AuthKind, AuthMethod,
    Connection, FailureKind, ModelCommand, OptionValue, ProcessEnd, ProviderInfo, QuestionAnswer,
    StoredSession, safe_text,
};
pub use attachments::{
    ClipboardImageOutcome, IndexEntry, IndexEvent, IndexRequest, MentionList, MentionResolution,
    MentionTarget, PasteRequest, PastedPathOutcome, PendingPrompt, ResolvedPrompt,
};
pub use auth::{
    LoginCommandConfirmView, LoginCommandOutcome, LoginCommandRequest, LoginConfirmLayout,
    LoginConfirmLine, LoginConfirmLineKind, LoginEnvRow, LoginMethodRow, LoginView,
};
pub use catalog::{
    AgentPickerRow, AgentPickerView, AgentRowKind, Approval, CatalogPort, Distribution, IndexLoad,
    InstallEvent, InstallHandle, InstallRequest, RegistryAvailability, RegistryEntry,
    RegistryStatus, SelectedAgent, StartPlan,
};
use commands::Slash;
pub use commands::{HelpRow, HelpView, PaletteRow, PaletteView, SlashList, SlashRow};
pub use composer::Draft;
pub use composer::{Chip, ChipKind, History, HistoryEntry};
use composer::{Fragment, KillRing, StashOutcome};
pub use config_ui::{
    ConfigListRow, ConfigListView, InlineSpan, InlineStyle, ValuePickerRow, ValuePickerView,
};
pub use diagnostics::{CopyRequest, ProtocolLog, WireItem, WireTap};
pub use editor::{EditorOutcome, HostPort};
pub use elicitation::{OpenOutcome, OpenRequest};
pub use key::{InvalidKeyName, Key, KeyCode, Modifiers};
pub use keymap::{Dispatch, Hint, Keymap, join_hints};
pub use mcp::{McpServer, McpTransport};
use model::{
    Activity, ContentBlock, DeferredTurnEnd, LocalId, NoteKind, PendingRequest, PromptContent,
    PromptId, ReportedState, SendingPrompt, Session, SessionEvent, SessionId, SessionUpdate,
    Sessions, Setup, StateReport, StopReason,
};
pub use model::{FormValue, SessionMark};
pub use model::{ShellCommand, ShellEvent, ShellExit, ShellRequest, ShellState};
pub use permission::{Notification, PermissionLayout};
pub use providers::{ProviderRow, ProviderSheetView};
pub use session_index::{INDEX_LIMIT, SessionEntry, SessionIndex};
use session_list::{ListError, PAGE_PREFETCH_THRESHOLD, SessionListState};
pub use session_list::{SessionListRow, SessionListView, SessionScope};
pub use session_ops::{EARLIER_HIDDEN, LOST_PLACEHOLDER, StartSession};
pub use settings::{Note, NoteLevel, Settings};
use shell::{Dialog, FOOTER_MESSAGE_TIME, Focus, Overlay, SECOND_CTRL_C, Views};
pub use start::UpdateChoice;
pub use status::{HEADINGS as STATUS_HEADINGS, HandshakeInfo, StatusContext};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
pub use subagents::{SubagentListView, SubagentRow};
pub use viewer::{ExportRequest, MediaRequest};
pub use vim_keys::Register;

/// A signal that asks `lott` to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Interrupt,
    Terminate,
    Hangup,
}

impl Signal {
    /// The number of the signal. It is the same on Linux and macOS.
    pub fn number(self) -> u8 {
        match self {
            Signal::Hangup => 1,
            Signal::Interrupt => 2,
            Signal::Terminate => 15,
        }
    }
}

/// An input that can change the state.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key(Key),
    /// Bracketed paste text from the terminal.
    Paste(String),
    /// The terminal size, in columns and rows.
    Resize {
        columns: u16,
        rows: u16,
    },
    /// A focus report from the terminal: `true` for focus gained, `false` for lost.
    Focus(bool),
    /// A report of the terminal that its palette is light or dark. The
    /// terminal sends it when mode 2031 is set and the palette changes.
    PaletteReport(theme::Tone),
    Signal(Signal),
    Agent(AgentEvent),
    /// The user runs an action without a key: from the palette or a slash
    /// command.
    Run(&'static Action),
    /// Time passed. A timed part of the state can end.
    Tick,
    /// The external editor ended.
    Editor(EditorOutcome),
    /// The registry index and the quarantine list loaded.
    RegistryIndex(IndexLoad),
    /// A step of the install of a registry agent.
    Install {
        run: u64,
        event: InstallEvent,
    },
    /// The old agent process of a restart has stopped, and the agent starts
    /// again. Each agent event after it comes from the new process.
    AgentStarting,
    /// Asynchronous update from the background file index.
    Index(IndexEvent),
    /// Result of reading an image from the system clipboard.
    ClipboardImage(ClipboardImageOutcome),
    /// Result of inspecting a cleaned bracketed paste path on disk.
    PastedPath(PastedPathOutcome),
    /// Result of resolving mention chips on disk at submit time.
    PromptResolved(Box<ResolvedPrompt>),
    /// News of a local `!` command.
    Shell(ShellEvent),
    /// The system opener of a URL question ended or failed.
    UrlOpen {
        request: model::RequestId,
        outcome: elicitation::OpenOutcome,
    },
    /// The system viewer of an image or an audio item ended or failed.
    MediaOpen(elicitation::OpenOutcome),
    /// A terminal login command child process ended.
    LoginCommand(LoginCommandOutcome),
    /// A mouse event of the terminal, at a cell. The terminal loop turns it
    /// into the events below, with the regions of the screen.
    Mouse(MouseEvent),
    /// One step of the mouse wheel over a view.
    Wheel {
        view: mouse::WheelView,
        up: bool,
    },
    /// `steps` steps of the mouse wheel over a view, all in one direction. It
    /// does what `steps` events [`Event::Wheel`] do, with one move.
    WheelSteps {
        view: mouse::WheelView,
        up: bool,
        steps: usize,
    },
    /// A click of the left button on a target.
    Click(mouse::Click),
    /// A step of the selection of text with the left button.
    Select(mouse::Select),
}

/// What a mouse event of the terminal does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    /// The left button went down.
    Down,
    /// The pointer moved with the left button down.
    Drag,
    /// The left button went up.
    Up,
    WheelUp,
    WheelDown,
}

/// A mouse event of the terminal. The cell counts from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub kind: MouseKind,
    pub column: u16,
    pub row: u16,
}

/// The terminal dimensions known to [`State`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScreenSize {
    columns: u16,
    rows: u16,
}

/// The smallest terminal that shows the full screen.
pub const SMALLEST_SCREEN: (u16, u16) = (40, 10);

/// The one line of a screen that is smaller than [`SMALLEST_SCREEN`].
pub const TOO_SMALL: &str = "Terminal too small";

/// Whether a terminal of this size is too small for the full screen.
pub fn too_small(columns: u16, rows: u16) -> bool {
    columns < SMALLEST_SCREEN.0 || rows < SMALLEST_SCREEN.1
}

impl Default for ScreenSize {
    fn default() -> Self {
        ScreenSize {
            columns: 80,
            rows: 24,
        }
    }
}

/// The cause of the end of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The user quit `lott`.
    Quit,
    Signal(Signal),
}

impl Exit {
    /// The exit status of the process.
    pub fn status(self) -> u8 {
        match self {
            Exit::Quit => 0,
            Exit::Signal(signal) => 128 + signal.number(),
        }
    }
}

/// The state of the user interface. Only an event changes it.
#[derive(Debug, Default)]
pub struct State {
    exit: Option<Exit>,
    connection: Connection,
    sessions: Sessions,
    settings: Settings,
    notes: Vec<Note>,
    keymap: Keymap,
    views: Views,
    /// The draft kept before the first live session opens.
    draft: Draft,
    /// The directory where `lott` started. Each new session has it.
    directory: PathBuf,
    /// The home directory of the user, for shortening paths to `~`.
    home: Option<PathBuf>,
    /// The commands for the agent that the loop has not taken.
    commands: Vec<ModelCommand>,
    /// The MCP servers that the adapter of this agent process has.
    mcp_sent: Vec<McpServer>,
    /// The error text of the last setup failure with no live session.
    setup_failure: Option<String>,
    /// The last terminal size reported to the state.
    screen: ScreenSize,
    /// The text of the last prompt that `prompt.submit` sent.
    submitted: Option<String>,
    /// The count of the prompt IDs that `lott` gave.
    prompt_ids: u64,
    /// Whether the last focus report was a loss of focus.
    unfocused: bool,
    /// Whether `app.suspend` asked the terminal loop to stop `lott`.
    suspend: bool,
    /// Whether `agent.restart` asked the terminal loop to start the agent again.
    restart: bool,
    /// The count of the restarts whose [`Event::AgentStarting`] has not come.
    /// While it is not zero, each agent event comes from an agent that a
    /// restart stops.
    pending_starts: usize,
    /// The time of the step `Ctrl+C again to quit` of the cancel table.
    quit_armed: Option<Instant>,
    /// The count of the requests to draw each cell again.
    redraws: u64,
    /// The theme, the colour depth and the theme picker.
    look: look::Look,
    abilities: Abilities,
    auth_methods: Vec<AuthMethod>,
    /// The requests of the connection that wait for the user.
    requests: Vec<PendingRequest>,
    /// The requests of the sessions in the order of their arrival.
    arrivals: Vec<(Option<SessionId>, model::RequestId)>,
    /// The state of each question that the user can see.
    questions: std::collections::HashMap<model::RequestId, elicitation::QuestionState>,
    /// The URL that the host must open with the system opener.
    open_request: Option<elicitation::OpenRequest>,
    /// The URL questions that the user accepted and that wait for the agent.
    browser_steps: Vec<(model::RequestId, Option<SessionId>)>,
    /// The permission dialog that shows.
    permission: permission::PermissionState,
    /// The events that `notifications` can tell the user about.
    notifications: Vec<Notification>,
    login_needed: bool,
    error: Option<String>,
    message: Option<String>,
    session_list: SessionListState,
    /// The time of the event that the state applies now.
    now: Option<Instant>,
    /// The first clock time seen by the state, used as the epoch for transcript spinners.
    spinner_origin: Option<Instant>,
    history: History,
    history_dirty: bool,
    search: Search,
    kill_ring: KillRing,
    /// The yank that the last action made, for `edit.yank_cycle`.
    yank: Option<Yank>,
    /// The yank before the action that runs now.
    previous_yank: Option<Yank>,
    /// The footer message of the last action.
    footer_message: Option<String>,
    /// The time when the footer message appeared.
    footer_since: Option<Instant>,
    /// The last footer messages with their wall time, the oldest first.
    footer_log: VecDeque<(SystemTime, String)>,
    /// The count of the footer messages of the run.
    footer_count: u64,
    /// The requests of the input line of the screen reader mode.
    reader_requests: Vec<reader::ReaderRequest>,
    /// The prompts that went from the composer to the agent with no queue.
    typed_prompts: Vec<PromptId>,
    /// The page of the menu of the screen reader mode.
    reader_page: usize,
    /// The count of the answers that a form of the screen reader mode refused.
    reader_asks: u64,
    /// The row of the queue whose actions the screen reader mode shows.
    reader_row: Option<usize>,
    /// A key of the screen reader mode goes to the view that has the focus,
    /// as in the full screen UI.
    reader_passthrough: bool,
    /// The wall time that the loop gave. `None`: the time of the system.
    wall: Option<SystemTime>,
    /// The offset of the local time from UTC, in seconds.
    utc_offset: i32,
    /// The draft that waits for the external editor.
    editor_request: Option<String>,
    /// The text in the external editor is the transcript: the editor changes nothing.
    editor_is_viewer: bool,
    /// The state of the transcript viewer.
    viewer: transcript::ViewerState,
    /// The export text that waits to go to a file.
    export_request: Option<ExportRequest>,
    media_request: Option<MediaRequest>,
    protocol_log: ProtocolLog,
    status_context: StatusContext,
    /// The first line of the status view that shows.
    status_scroll: usize,
    /// The cursor and the scroll of the plan view.
    plan_view: plans::PlanViewState,
    review: review::ReviewState,
    /// The columns and rows that the last draw gave to the status lines.
    status_area: std::cell::Cell<(u16, u16)>,
    /// The rows that the last draw left to the transcript above a band.
    band_transcript: std::cell::Cell<Option<u16>>,
    handshake: Option<HandshakeInfo>,
    pending_copy: Option<CopyRequest>,
    /// The notifications that the loop has not sent.
    terminal_notifications: Vec<String>,
    /// Whether the terminal answered one or more start probes.
    terminal_answered: bool,
    /// The text that the user selects with the mouse.
    selection: Option<mouse::Selection>,
    /// The requests that the notification code has seen.
    watch: terminal_signals::Watch,
    reload_requested: bool,
    /// Session notes emitted before the first live session opened.
    pending_session_notes: Vec<model::Note>,
    palette: Palette,
    help: Help,
    slash: SlashState,
    selected_agent: Option<SelectedAgent>,
    agent_started: bool,
    picker_active: bool,
    pending_start: Option<AgentCommand>,
    agent_picker: AgentPickerState,
    /// In-flight `SetOption` requests per session, oldest first.
    pending_options: HashMap<SessionId, Vec<PendingOptionSet>>,
    /// Remaining `session_defaults` entries waiting to run per session.
    pending_defaults: HashMap<SessionId, VecDeque<(String, String)>>,
    config_list: ConfigListState,
    value_picker: ValuePickerState,
    /// The child session shown in a child view, when one is open.
    child_view: Option<SessionId>,
    subagent_list: subagents::SubagentListState,
    providers: providers::ProvidersState,
    mention: MentionState,
    /// Pending requests to build the file index or read one directory at the limit.
    index_requests: Vec<IndexRequest>,
    /// Whether `prompt.paste_image` asked the host to read a clipboard image.
    clipboard_image_requested: bool,
    /// A bracketed paste whose cleaned text is an absolute path awaiting host inspection.
    paste_request: Option<PasteRequest>,
    /// A submitted draft with mention chips awaiting host file resolution.
    pending_prompt: Option<Box<PendingPrompt>>,
    /// How `pending_prompt` should be delivered once mention files resolve.
    pending_delivery: PendingDelivery,
    queue_overlay: QueueOverlayState,
    registry_flow: start::Flow,
    /// The count of the `!` commands that `lott` started.
    shell_ids: u64,
    /// The shell blocks of the prompt that waits for its mentions.
    pending_shell_blocks: Vec<ContentBlock>,
    /// The requests for the host about `!` commands that the loop has not taken.
    shell_requests: Vec<ShellRequest>,
    /// The time when `SIGKILL` follows the `SIGINT` of a command.
    shell_kills: HashMap<u64, Instant>,
    /// The active agent command (program, args, env) of this run.
    agent_command: Option<AgentCommand>,
    /// The last 10 lines of standard error from the current agent process.
    agent_stderr: VecDeque<String>,
    login: auth::LoginState,
    /// Notice shown on the start view when no session is visible (e.g. `Login needed · /login`).
    start_login_notice: Option<String>,
    /// Visible session saved across a terminal login restart so it reopens after handshake.
    reopen_after_login: Option<SavedSession>,
    /// Reopen request in flight after a terminal login restart.
    reopening: Option<Reopening>,
    /// Failed action waiting to run once after a terminal login restart and reopen.
    post_login_action: Option<ModelCommand>,
    /// Last login-hold state synchronized to the agent adapter via [`ModelCommand::SetLoginHold`].
    login_hold_sent: bool,
    /// The additional directories of the run (`--add-dir`).
    additional_dirs: Vec<PathBuf>,
    /// The note about the additional directories is written.
    directories_noted: bool,
    /// The local session index.
    session_index: SessionIndex,
    /// The stored sessions that `lott` opens.
    opening: HashMap<SessionId, session_ops::Opening>,
    /// The archived session that `lott` opens after `session/unarchive`.
    unarchiving: Option<StoredSession>,
    /// The open confirmation of `sessions`.
    confirmation: Option<session_ops::Confirmation>,
    /// The open input of `session.rename`.
    rename: Option<session_ops::RenameInput>,
    /// The session that the first handshake opens (`--continue`, `--resume`).
    session_start: StartSession,
    /// The text of `--prompt` that waits for its session.
    first_prompt: Option<session_ops::FirstPrompt>,
    /// The agent part of the command line of the run, for the resume hint.
    agent_words: Vec<String>,
    /// The read of the pages of `session/list` for `--continue`.
    continue_scan: Option<session_ops::ContinueScan>,
    /// The stored session that the first handshake opens.
    start_open: Option<SessionId>,
    /// The session list of `--resume` with no ID is open and no session exists.
    resume_list: bool,
}

/// One in-flight request to set a config option of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingOptionSet {
    option: String,
    value: OptionValue,
    from_defaults: bool,
}

/// The filter and selection of the config option list overlay.
#[derive(Debug, Default)]
struct ConfigListState {
    filter: String,
    selected: usize,
}

/// The target option, filter, selection and return target of a value picker.
#[derive(Debug, Default)]
struct ValuePickerState {
    option_id: String,
    filter: String,
    selected: usize,
    return_to_config: bool,
}

/// The visible ready session saved before a terminal login restarts the agent.
#[derive(Debug)]
struct SavedSession {
    id: SessionId,
    cwd: PathBuf,
    additional_directories: Vec<PathBuf>,
    timeline: model::Timeline,
    draft: Draft,
    queue: Vec<PromptContent>,
    title: Option<String>,
}

/// A session reopen in flight after a terminal login restart.
#[derive(Debug)]
struct Reopening {
    id: Option<SessionId>,
    local: Option<LocalId>,
    saved: SavedSession,
    keep_timeline: bool,
}

/// The filter, selection and registry data of the agent picker.
#[derive(Debug, Default)]
struct AgentPickerState {
    filter: String,
    selected: usize,
    registry_entries: Vec<RegistryEntry>,
    registry_status: RegistryStatus,
}

/// How a submitted draft awaiting mention file resolution should be delivered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PendingDelivery {
    #[default]
    Submit,
    Steer,
    InterruptAndSend,
}

/// The state of the mention popup and the cached file index.
#[derive(Debug, Default)]
struct MentionState {
    active: Option<ActiveMention>,
    index: FileIndexState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActiveMention {
    /// Byte offset of the `@` that opened the popup in the draft text.
    at_byte: usize,
    /// Last query seen, so selection resets to 0 on each query change.
    last_query: String,
    selected: usize,
}

#[derive(Debug, Default)]
struct FileIndexState {
    generation: u64,
    roots: Option<(PathBuf, Vec<PathBuf>)>,
    entries: Vec<IndexEntry>,
    partial: Vec<IndexEntry>,
    dir_entries: Vec<IndexEntry>,
    requested_dirs: HashSet<String>,
    building: bool,
    has_completed: bool,
    at_limit: bool,
    completed_at: Option<Instant>,
}

/// The filter and the selection of the queue overlay.
#[derive(Debug, Default)]
struct QueueOverlayState {
    filter: String,
    selected: usize,
}

/// One row of the queue overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueRow {
    /// The index of this prompt in the session queue.
    pub index: usize,
    pub text: String,
}

/// The rows and selection of the queue overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueView {
    pub filter: String,
    pub rows: Vec<QueueRow>,
    pub selected: usize,
    /// Whether the session queue itself has no prompt.
    pub empty: bool,
}

/// The filter and the selection of the palette.
#[derive(Debug, Default)]
struct Palette {
    filter: String,
    selected: usize,
}

/// The context that the help shows first, and its selection.
#[derive(Debug, Default)]
struct Help {
    context: Option<Context>,
    selected: usize,
}

/// The selection of the slash list for one text of the draft.
#[derive(Debug, Default)]
struct SlashState {
    /// The draft that the selection and the dismissal belong to.
    text: String,
    selected: usize,
    /// The user closed the popup with `Esc`.
    dismissed: bool,
}

/// A row of the queue in the live area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRow {
    pub kind: LiveRowKind,
    /// The text of the row.
    pub text: String,
    /// The fact at the right edge of the row.
    pub fact: Option<String>,
}

/// The kind of a row of the queue in the live area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveRowKind {
    /// A prompt that waits for the agent to take it.
    Sending,
    /// The row `Queue paused`.
    Paused,
    Queued,
    /// The row `+<N> more`.
    More,
}

/// The status row of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusRow {
    /// Whether a spinner shows before the text.
    pub spinner: bool,
    pub text: String,
}

/// The footer message of a prompt for no session.
const NO_SESSION: &str = "There is no session";
/// The footer message of an action on a starting or loading session.
const NOT_READY: &str = "The session is not ready";
/// The footer message of a prompt for a session whose agent ended.
const DISCONNECTED: &str = "The session is disconnected";
/// The footer message of a set action in a child view.
const SUBAGENT_SETTINGS: &str = "A subagent has its own settings";
/// The footer message of a second interrupt.
const WAITING_TO_STOP: &str = "Waiting for the agent to stop";
/// The footer message when pulling a queued prompt into a non-empty draft.
const CLEAR_DRAFT_FIRST: &str = "Clear the draft first";
/// The footer message when a second send-now arrives while one prompt waits.
const WAIT_FOR_LAST_PROMPT: &str = "The agent has not taken the last prompt";
/// The footer message of a second `!` command.
const COMMAND_RUNS: &str = "A command still runs";
/// The reason that `prompt.paste_image` gives in shell mode.
const NO_IMAGES_IN_SHELL: &str = "No images in shell mode";
/// The placeholder of the composer in shell mode.
const SHELL_PLACEHOLDER: &str = "Run a shell command";

/// The number of footer messages that the status view keeps.
const FOOTER_LOG_SIZE: usize = 20;

/// The columns of the smallest screen that `lott` supports.
pub const SMALLEST_COLUMNS: u16 = 40;
/// The rows of the smallest screen that `lott` supports.
pub const SMALLEST_ROWS: u16 = 10;

/// Whether a screen of `columns` by `rows` is as small as the smallest
/// screen or smaller. An overlay or a dialog then takes the full screen.
pub fn is_smallest_screen(columns: u16, rows: u16) -> bool {
    columns <= SMALLEST_COLUMNS && rows <= SMALLEST_ROWS
}

/// The time between two frames of the spinner.
pub const SPINNER_FRAME: Duration = Duration::from_millis(100);

/// The Unicode spinner frames.
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The ASCII spinner frames, used when `ui.ascii` is true.
const SPINNER_ASCII: [&str; 4] = ["|", "/", "-", "\\"];

/// The spinner glyph for `step`, in Unicode or ASCII form. This is the one
/// table of the spinner frames.
pub fn spinner_frame(step: usize, ascii: bool) -> &'static str {
    let frames: &[&str] = if ascii { &SPINNER_ASCII } else { &SPINNER };
    frames[step % frames.len()]
}

/// The glyph of a spinner at `step` of the one spinner clock, in `form`.
/// With no step, there is no motion: the glyph is the still mark, the
/// `in progress` icon.
pub fn spinner_glyph(step: Option<usize>, form: icons::IconForm) -> &'static str {
    match step {
        Some(step) => spinner_frame(step, form == icons::IconForm::Ascii),
        None => icons::Icon::InProgress.glyph(form),
    }
}

/// The text and the selection of the history search.
#[derive(Debug, Default)]
struct Search {
    query: String,
    selected: usize,
}

/// The text that `edit.yank` or `edit.yank_cycle` inserted.
#[derive(Clone, Copy, Debug)]
struct Yank {
    /// The index of the ring entry, the newest first.
    index: usize,
    start: usize,
    end: usize,
}

/// The rows of the history search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistorySearchView {
    pub query: String,
    /// The full text of each entry that matches, the newest first.
    pub entries: Vec<String>,
    pub selected: usize,
}

impl HistorySearchView {
    /// The first line of each entry that matches.
    pub fn rows(&self) -> Vec<&str> {
        self.entries
            .iter()
            .map(|entry| entry.lines().next().unwrap_or_default())
            .collect()
    }

    /// The text that the overlay shows in place of the rows.
    pub fn empty_message(&self, any_entry: bool) -> Option<&'static str> {
        if !self.entries.is_empty() {
            None
        } else if any_entry {
            Some("No match")
        } else {
            Some("No prompt in the history")
        }
    }
}

impl State {
    /// The state at the start, with the settings in effect and the notes of
    /// the configuration.
    pub fn new(settings: Settings, notes: Vec<Note>) -> Self {
        // A key of the configuration file can hold a control character.
        let (keymap, key_notes) = Keymap::new(&settings.keys);
        let notes = notes
            .into_iter()
            .chain(key_notes)
            .chain(settings::footer_notes(&settings.footer))
            .map(|note| Note {
                text: safe_text(&note.text),
                ..note
            })
            .collect();
        let mut state = State {
            history: History::new(usize::try_from(settings.composer.history_size).unwrap_or(0)),
            settings,
            notes,
            keymap,
            ..State::default()
        };
        state.refresh_theme();
        state.redraws = 0;
        state
    }

    /// Change the state as `event` tells, at the time of now.
    pub fn update(&mut self, event: Event) {
        self.update_at(event, Instant::now());
    }

    /// Change the state as `event` tells, at the time `now`.
    pub fn update_at(&mut self, event: Event, now: Instant) {
        self.update_event(event, now);
        self.watch_requests();
        self.sync_plan_view();
        self.sync_review();
        self.sync_permission(now);
    }

    fn update_event(&mut self, event: Event, now: Instant) {
        self.now = Some(now);
        self.spinner_origin.get_or_insert(now);
        if matches!(event, Event::Key(_) | Event::Paste(_) | Event::Run(_)) {
            self.selection = None;
            self.previous_yank = self.yank.take();
            self.footer_message = None;
            self.footer_since = None;
        }
        // A screen that is too small takes only the keys of `app.cancel_or_quit`.
        if !self.screen_reader() && too_small(self.screen.columns, self.screen.rows) {
            match event {
                Event::Key(key)
                    if self
                        .keymap
                        .keys(Context::Global, "app.cancel_or_quit")
                        .contains(&key) =>
                {
                    self.run(registered("app.cancel_or_quit"), now);
                    return;
                }
                Event::Key(_)
                | Event::Paste(_)
                | Event::Mouse(_)
                | Event::Wheel { .. }
                | Event::WheelSteps { .. }
                | Event::Click(_)
                | Event::Select(_) => return,
                _ => {}
            }
        }
        match event {
            Event::Key(key) if self.screen_reader() && !self.reader_passthrough => {
                self.reader_key(key, now);
            }
            Event::Paste(text) if self.screen_reader() => self.reader_paste(&text),
            Event::Key(key)
                if self.focus() == Focus::Overlay(Overlay::ProtocolLog)
                    && self.protocol_log.is_searching() =>
            {
                self.protocol_log_search_key(key, now);
            }
            Event::Key(key)
                if self.focus() == Focus::Overlay(Overlay::TranscriptViewer)
                    && self.viewer_input_open() =>
            {
                self.viewer_input_key(key, now);
            }
            Event::Key(key)
                if self.focus() == Focus::Overlay(Overlay::TranscriptViewer)
                    && (self.viewer_list_open() || self.viewer_media_open()) =>
            {
                if self.viewer_media_open() {
                    self.viewer_media_key(key, now);
                } else {
                    self.viewer_list_key(key, now);
                }
            }
            Event::Key(key) if self.install_running() && key == Key::plain(KeyCode::Esc) => {
                self.cancel_install();
            }
            Event::Key(key) if self.review_input_open() => self.review_input_key(key, now),
            Event::Key(key) if self.full_view_scroll_action(key).is_some() => {
                if let Some(id) = self.full_view_scroll_action(key) {
                    self.scroll_permission(id);
                }
            }
            Event::Key(key) if self.question_key(key, now) => {}
            Event::Key(key) if !self.in_child_view() && self.vim_key(key, now) => {}
            Event::Key(key) => match self.keymap.dispatch(self.input_context(), key) {
                Dispatch::Action(action) if self.mention_open() => {
                    self.run_mention_key(key, action, now);
                }
                Dispatch::Action(action) => self.run(action, now),
                Dispatch::Text(text) => {
                    self.quit_armed = None;
                    match self.focus() {
                        Focus::Composer if self.in_child_view() => {}
                        Focus::Composer if text == '!' && self.starts_shell_mode() => {
                            self.start_shell_mode();
                        }
                        Focus::Composer
                            if text == '?'
                                && self.composer().is_empty()
                                && !self.composer().shell_mode() =>
                        {
                            self.run(registered("app.help"), now);
                        }
                        Focus::Composer => {
                            let cursor_before = self.composer().cursor();
                            let mention_trigger = text == '@'
                                && !self.composer().shell_mode()
                                && (cursor_before == 0
                                    || self.composer().text()[..cursor_before]
                                        .chars()
                                        .next_back()
                                        .is_some_and(char::is_whitespace));
                            self.edit_composer(|draft, _| draft.insert_char(text));
                            if let Some(session) = self.sessions.visible_mut() {
                                session.suggestions.clear();
                            }
                            if mention_trigger {
                                self.open_mention(cursor_before, now);
                            }
                        }
                        Focus::Overlay(Overlay::HistorySearch) => {
                            self.search.query.push(text);
                            self.search.selected = 0;
                        }
                        Focus::Overlay(Overlay::Palette) => {
                            self.palette.filter.push(text);
                            self.palette.selected = 0;
                        }
                        Focus::Overlay(Overlay::AgentPicker) => {
                            self.agent_picker.filter.push(text);
                            self.agent_picker.selected = 0;
                        }
                        Focus::Overlay(Overlay::ConfigList) => {
                            if text == ' ' {
                                self.config_list_space();
                            } else {
                                self.config_list.filter.push(text);
                                self.config_list.selected = 0;
                            }
                        }
                        Focus::Overlay(Overlay::ValuePicker) => {
                            self.value_picker.filter.push(text);
                            self.value_picker.selected = 0;
                        }
                        Focus::Overlay(Overlay::Queue) => {
                            self.queue_overlay.filter.push(text);
                            self.queue_overlay.selected = 0;
                        }
                        Focus::Overlay(Overlay::SubagentList) => {
                            self.subagent_list_filter(Some(text));
                        }
                        Focus::Dialog(Dialog::Rename) => self.rename_insert(&text.to_string()),
                        Focus::Overlay(Overlay::SessionList) => {
                            self.session_list.filter.push(text);
                            self.session_list.selected = 0;
                            self.maybe_load_next_session_page();
                        }
                        Focus::Overlay(Overlay::Login)
                            if !self.auth_methods.is_empty() && self.login.waiting.is_none() =>
                        {
                            self.login.filter.push(text);
                            self.login.selected = 0;
                        }
                        _ => {}
                    }
                }
                Dispatch::Unbound => {
                    if key == Key::plain(KeyCode::Backspace) {
                        match self.focus() {
                            Focus::Overlay(Overlay::HistorySearch) => {
                                self.search.query.pop();
                                self.search.selected = 0;
                            }
                            Focus::Overlay(Overlay::Palette) => {
                                self.palette.filter.pop();
                                self.palette.selected = 0;
                            }
                            Focus::Overlay(Overlay::AgentPicker) => {
                                self.agent_picker.filter.pop();
                                self.agent_picker.selected = 0;
                            }
                            Focus::Overlay(Overlay::ConfigList) => {
                                self.config_list.filter.pop();
                                self.config_list.selected = 0;
                            }
                            Focus::Overlay(Overlay::ValuePicker) => {
                                self.value_picker.filter.pop();
                                self.value_picker.selected = 0;
                            }
                            Focus::Overlay(Overlay::Queue) => {
                                self.queue_overlay.filter.pop();
                                self.queue_overlay.selected = 0;
                            }
                            Focus::Overlay(Overlay::SubagentList) => {
                                self.subagent_list_filter(None);
                            }
                            Focus::Overlay(Overlay::SessionList) => {
                                self.session_list.filter.pop();
                                self.session_list.selected = 0;
                                self.maybe_load_next_session_page();
                            }
                            Focus::Overlay(Overlay::Login)
                                if !self.auth_methods.is_empty()
                                    && self.login.waiting.is_none() =>
                            {
                                self.login.filter.pop();
                                self.login.selected = 0;
                            }
                            _ => {}
                        }
                    } else if self.focus() == Focus::Overlay(Overlay::ValuePicker)
                        && (key == Key::plain(KeyCode::Left) || key == Key::plain(KeyCode::Right))
                    {
                        self.model_picker_thought_key(key == Key::plain(KeyCode::Right));
                    }
                }
            },
            Event::Paste(text) if self.review_input_open() => {
                self.review_input_paste(&text, now);
            }
            Event::Paste(text) if self.question_focused() => self.question_paste(&text),
            Event::Paste(text) => {
                if self.focus() == Focus::Dialog(Dialog::Rename) {
                    self.rename_insert(&text);
                } else if self.focus() == Focus::Overlay(Overlay::ProtocolLog)
                    && self.protocol_log.is_searching()
                {
                    for ch in text.chars().filter(|c| !matches!(c, '\n' | '\r')) {
                        self.protocol_log.search_push(ch);
                    }
                } else if self.focus() == Focus::Composer && !self.vim_paste(&text) {
                    self.quit_armed = None;
                    self.mention.active = None;
                    // A paste in shell mode is only text or a paste chip.
                    if !self.composer().shell_mode()
                        && let Some(path) = attachments::clean_pasted_path(&text)
                    {
                        self.paste_request = Some(PasteRequest {
                            raw: text,
                            path,
                            max_image_bytes: self.settings.attachments.image_max_bytes,
                        });
                    } else {
                        self.paste_raw(&text);
                    }
                }
            }
            Event::Editor(outcome) => self.editor_done(outcome),
            Event::UrlOpen { request, outcome } => self.url_opened(request, outcome),
            Event::MediaOpen(outcome) => self.media_opened(outcome),
            Event::Resize { columns, rows } => {
                self.screen = ScreenSize { columns, rows };
                self.keep_composer_cursor_in_view();
                self.reanchor_transcripts();
                let (inner_width, body_height) = self.login_confirm_geometry();
                let ascii = self.settings.ui.ascii;
                if let Some(confirm) = self.login.confirm.as_mut() {
                    confirm.clamp_scroll(inner_width, body_height, ascii);
                }
            }
            Event::Focus(focused) => self.unfocused = !focused,
            Event::PaletteReport(tone) => self.palette_report(tone),
            // The terminal loop turns a mouse event into the next two events.
            Event::Mouse(_) => {}
            Event::Wheel { view, up } => self.wheel(view, up, 1, now),
            Event::WheelSteps { view, up, steps } => self.wheel(view, up, steps, now),
            Event::Click(click) => self.click(click, now),
            Event::Select(select) => self.select(select),
            Event::Run(action) => self.run(action, now),
            Event::Tick => {
                if self
                    .quit_armed
                    .is_some_and(|armed| now >= armed + SECOND_CTRL_C)
                {
                    self.quit_armed = None;
                }
                if self
                    .footer_since
                    .is_some_and(|since| now >= since + FOOTER_MESSAGE_TIME)
                {
                    self.footer_message = None;
                    self.footer_since = None;
                }
                self.kill_late_commands(now);
            }
            Event::Signal(signal) => self.end(Exit::Signal(signal)),
            // The old agent of a restart can report its end. It is of no use.
            Event::Agent(_) if self.pending_starts > 0 => {}
            Event::Agent(event) => self.agent(event),
            Event::AgentStarting => {
                self.pending_starts = self.pending_starts.saturating_sub(1);
                // The new adapter has no servers yet.
                self.mcp_sent.clear();
            }
            Event::Index(event) => self.apply_index_event(event, now),
            Event::ClipboardImage(outcome) => self.apply_clipboard_image(outcome),
            Event::PastedPath(outcome) => self.apply_pasted_path(outcome),
            Event::Shell(event) => self.apply_shell(event),
            Event::PromptResolved(resolved) => {
                let delivery = std::mem::take(&mut self.pending_delivery);
                let built =
                    attachments::build_prompt_content(&resolved.draft, &resolved.resolutions);
                let shell = std::mem::take(&mut self.pending_shell_blocks);
                self.finish_submit(resolved.session, resolved.draft, built, delivery, shell);
            }
            Event::RegistryIndex(load) => self.index_loaded(load),
            Event::Install { run, event } => self.install_event(run, event, now),
            Event::LoginCommand(outcome) => self.login_command_done(outcome),
        }
        self.sync_child_view();
        self.sync_slash();
        self.sync_mention();
        self.sync_login_hold();
    }

    fn sync_login_hold(&mut self) {
        let active = self.is_login_in_progress();
        if active != self.login_hold_sent {
            self.login_hold_sent = active;
            let resume = !active && !self.login_needed;
            self.commands
                .push(ModelCommand::SetLoginHold { active, resume });
            if resume {
                // The queues stayed as they were during the login. Send the
                // next prompt of each idle session now.
                let ids: Vec<SessionId> = self.sessions.live().map(|s| s.id.clone()).collect();
                for id in ids {
                    self.drain_ready_queue(id);
                }
            }
        }
    }

    /// The time of the event that the state applies now.
    fn clock(&self) -> Instant {
        self.now.unwrap_or_else(Instant::now)
    }

    /// Change the state as an event of the agent tells.
    fn agent(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Session(SessionEvent::SetupFailed { local, text, login }) => {
                self.setup_failed(local, &text, login);
            }
            AgentEvent::Session(SessionEvent::Closed { id }) => self.session_left(id),
            AgentEvent::Session(event @ SessionEvent::HistoryCut { .. }) => {
                let SessionEvent::HistoryCut { id, text } = &event else {
                    return;
                };
                self.opening.remove(id);
                let text = text.clone();
                self.sessions
                    .apply(event, self.clock(), &self.settings.transcript);
                self.history_cut(&text);
            }
            AgentEvent::Session(event @ SessionEvent::Loading { .. }) => {
                let SessionEvent::Loading {
                    id,
                    cwd,
                    additional_directories,
                } = &event
                else {
                    return;
                };
                let id = id.clone();
                if !self.opening.contains_key(&id) {
                    // `lott` did not open the session from the list: it takes
                    // the place of the starting session, as an opened one.
                    let opened = SessionEvent::Opened {
                        id: id.clone(),
                        cwd: cwd.clone(),
                        additional_directories: additional_directories.clone(),
                    };
                    self.agent(AgentEvent::Session(opened));
                    self.agent(AgentEvent::Session(SessionEvent::LoadStarted { id }));
                    return;
                }
                let had_live = self.visible().is_some();
                self.sessions
                    .apply(event, self.clock(), &self.settings.transcript);
                self.loading(&id);
                if !had_live && let Some(session) = self.sessions.visible_mut() {
                    session.draft = std::mem::take(&mut self.draft);
                }
            }
            AgentEvent::Session(SessionEvent::Update {
                session,
                time,
                update: SessionUpdate::ConfigOptions(options),
            }) => {
                self.apply_config_options(session, time, options);
            }
            AgentEvent::Session(SessionEvent::Update {
                session,
                time,
                update:
                    SessionUpdate::OptionSet {
                        option,
                        value,
                        outcome,
                    },
            }) => {
                self.apply_option_set(session, time, option, value, outcome);
            }
            AgentEvent::Session(SessionEvent::Ready { id }) => {
                if self
                    .reopening
                    .as_ref()
                    .is_some_and(|r| r.id.as_ref() == Some(&id))
                {
                    self.reopening = None;
                    if let Some(cmd) = self.post_login_action.take() {
                        self.run_failed_action(cmd);
                    }
                }
            }
            AgentEvent::Session(SessionEvent::OpenFailed {
                id,
                text,
                not_found,
                login,
            }) => {
                if self.start_open.as_ref() == Some(&id) {
                    if login {
                        self.start_open = None;
                        self.opening.remove(&id);
                        self.sessions.drop_session(&id);
                    } else {
                        self.start_open_failed(&id, &text, not_found);
                    }
                } else if !self
                    .reopening
                    .as_ref()
                    .is_some_and(|r| r.id.as_ref() == Some(&id))
                {
                    self.open_failed(id, &text, not_found);
                } else {
                    self.session_gone(&id);
                    let reopening = self.reopening.take().expect("checked above");
                    if !login {
                        let note_text = if not_found {
                            "The agent does not know this session".to_owned()
                        } else {
                            safe_text(&text)
                        };
                        let local = self.start_session_for(
                            self.directory.clone(),
                            reopening.saved.additional_directories.clone(),
                        );
                        if let Some(session) = self.sessions.visible_mut() {
                            session.timeline.push(model::Item::Note(model::Note {
                                kind: NoteKind::Warning,
                                text: note_text,
                            }));
                        }
                        self.reopening = Some(Reopening {
                            id: None,
                            local: Some(local),
                            saved: reopening.saved,
                            keep_timeline: false,
                        });
                    }
                }
            }
            AgentEvent::Session(event) => {
                let ended_request = match &event {
                    SessionEvent::Update {
                        session,
                        update: SessionUpdate::RequestEnded(id),
                        ..
                    } if self.permission_request() == Some(id) => self
                        .sessions
                        .get(session)
                        .and_then(|s| s.requests.iter().find(|r| r.id == *id))
                        .map(|r| withdrawn_text(r)),
                    _ => None,
                };
                let completed = match &event {
                    SessionEvent::Update {
                        update: SessionUpdate::QuestionComplete(id),
                        ..
                    } => Some(id.clone()),
                    _ => None,
                };
                let arrived = match &event {
                    SessionEvent::Update {
                        session,
                        update: SessionUpdate::RequestWaiting(request),
                        ..
                    } => Some((session.clone(), request.clone())),
                    _ => None,
                };
                let started_id = match &event {
                    SessionEvent::Started { id, .. } => Some(id.clone()),
                    _ => None,
                };
                let opened_id = match &event {
                    SessionEvent::Opened { id, .. } => Some(id.clone()),
                    _ => None,
                };
                let started_info = match &event {
                    SessionEvent::Started { local, id, .. } => Some((*local, id.clone())),
                    _ => None,
                };
                let had_live = self.visible().is_some();
                let started_first = matches!(&event, SessionEvent::Started { .. });
                let ready = match &event {
                    SessionEvent::Opened { id, .. }
                    | SessionEvent::Started { id, .. }
                    | SessionEvent::Loaded { id } => Some(id.clone()),
                    _ => None,
                };
                if let SessionEvent::Loaded { id } = &event {
                    self.opening.remove(id);
                }
                let titled = match &event {
                    SessionEvent::Update {
                        session,
                        update: SessionUpdate::Info { title, .. },
                        ..
                    } if !matches!(title, model::Field::Keep) => Some(session.clone()),
                    _ => None,
                };
                let turn_end = match &event {
                    SessionEvent::Update {
                        session,
                        time: Some(_),
                        update: SessionUpdate::State(report),
                    } if report.state == ReportedState::Idle => self
                        .sessions
                        .get(session)
                        .filter(|s| s.parent.is_none() && s.reported != ReportedState::Idle)
                        .map(|_| (session.clone(), report.stop_reason.clone())),
                    _ => None,
                };
                // A live report that needs the user while no request of the
                // session waits (v2). A request raises its own event.
                let needs_user = match &event {
                    SessionEvent::Update {
                        session,
                        time: Some(_),
                        update: SessionUpdate::State(report),
                    } if report.state == ReportedState::RequiresAction => self
                        .sessions
                        .get(session)
                        .filter(|s| {
                            s.reported != ReportedState::RequiresAction && s.requests.is_empty()
                        })
                        .map(|_| session.clone()),
                    _ => None,
                };
                let steering_reply = match &event {
                    SessionEvent::Update {
                        session,
                        update: SessionUpdate::PromptSent { .. } | SessionUpdate::PromptReturned(_),
                        ..
                    } => self
                        .sessions
                        .get(session)
                        .filter(|s| s.sending.is_some())
                        .map(|_| session.clone()),
                    _ => None,
                };
                self.sessions
                    .apply(event, self.clock(), &self.settings.transcript);
                if let Some(text) = ended_request {
                    self.say(text.to_owned());
                }
                if let Some(id) = completed {
                    self.browser_step_done(&id);
                }
                if let Some((session, request)) = arrived
                    && self
                        .sessions
                        .get(&session)
                        .is_some_and(|s| s.requests.iter().any(|r| r.id == request.id))
                {
                    self.track_request(Some(&session), &request.id);
                    if matches!(&request.kind, model::RequestKind::Question(q) if elicitation::unshowable(q))
                    {
                        self.refuse_question(Some(session), &request);
                    } else {
                        self.notifications.push(Notification {
                            event: settings::NotifyEvent::NeedsYou,
                            session: Some(session),
                        });
                    }
                }
                if !had_live && let Some(session) = self.sessions.visible_mut() {
                    session.draft = std::mem::take(&mut self.draft);
                    for note in self.pending_session_notes.drain(..) {
                        session.timeline.push(model::Item::Note(note));
                    }
                }
                if let Some(id) = opened_id
                    && let Some(reopening) = &mut self.reopening
                    && reopening.id.as_ref() == Some(&id)
                {
                    let timeline = reopening
                        .keep_timeline
                        .then(|| std::mem::take(&mut reopening.saved.timeline));
                    let draft = std::mem::take(&mut reopening.saved.draft);
                    let queue = std::mem::take(&mut reopening.saved.queue);
                    let title = reopening.saved.title.take();
                    self.sessions
                        .restore_session(&id, timeline, draft, queue, title);
                }
                if let Some((local, id)) = started_info
                    && self
                        .reopening
                        .as_ref()
                        .is_some_and(|r| r.local == Some(local))
                {
                    let reopening = self.reopening.take().expect("checked above");
                    self.sessions.restore_session(
                        &id,
                        None,
                        reopening.saved.draft,
                        reopening.saved.queue,
                        None,
                    );
                    if let Some(cmd) = self.post_login_action.take() {
                        let cmd = retarget_session_command(cmd, &id);
                        self.run_failed_action(cmd);
                    }
                }
                if let Some(id) = started_id {
                    self.index_session(&id);
                    self.start_session_defaults(&id);
                }
                if let Some(id) = titled {
                    self.index_session(&id);
                }
                if let Some(id) = ready {
                    self.queue_first_prompt(&id, started_first);
                    self.drain_ready_queue(id);
                }
                if let Some((id, stop_reason)) = turn_end {
                    // An end that sends a queued prompt raises no event.
                    let queued = self.sessions.get(&id).map_or(0, |s| s.queue.len());
                    self.after_turn_end(id.clone(), stop_reason.clone());
                    let sent = self
                        .sessions
                        .get(&id)
                        .is_some_and(|s| s.queue.len() < queued);
                    if !sent {
                        self.notify_turn_end(&id, stop_reason.as_ref());
                    }
                }
                if let Some(id) = needs_user {
                    self.notify_needs_user(&id);
                }
                if let Some(id) = steering_reply {
                    self.after_steering_reply(id);
                }
            }
            AgentEvent::Handshake(info) => {
                self.handshake = Some(HandshakeInfo {
                    name: info.name.as_deref().map(safe_text),
                    title: info.title.as_deref().map(safe_text),
                    version: info.version.as_deref().map(safe_text),
                    ..info
                });
            }
            AgentEvent::Abilities {
                abilities,
                auth_methods,
            } => {
                self.abilities = abilities;
                self.auth_methods = auth_methods;
                self.set_configured_providers();
            }
            AgentEvent::RequestWaiting(request) => {
                if matches!(&request.kind, model::RequestKind::Question(q) if elicitation::unshowable(q))
                {
                    self.refuse_question(None, &request);
                }
                self.track_request(None, &request.id);
                if !matches!(&request.kind, model::RequestKind::Question(q) if elicitation::unshowable(q))
                {
                    self.notifications.push(Notification {
                        event: settings::NotifyEvent::NeedsYou,
                        session: None,
                    });
                }
                self.requests.push(request);
            }
            AgentEvent::RequestEnded(id) => {
                if self.permission_request() == Some(&id)
                    && let Some(request) = self.requests.iter().find(|r| r.id == id)
                {
                    let text = withdrawn_text(request);
                    self.say(text.to_owned());
                }
                self.requests.retain(|request| request.id != id);
            }
            AgentEvent::QuestionComplete(id) => {
                model::complete_question(&mut self.requests, &id);
                self.browser_step_done(&id);
            }
            AgentEvent::LoginNeeded { command, retry } => {
                self.login_needed = true;
                if retry {
                    self.write_login_note("The agent still needs a login".to_owned());
                } else if !self.is_login_in_progress() {
                    self.open_login_view(command.map(|c| *c));
                }
            }
            AgentEvent::Authenticated => {
                if self.views.overlay() == Some(Overlay::Login)
                    || self.views.has_dialog(Dialog::LoginCommand)
                    || self.login.waiting.is_some()
                    || self.login.cancelled_wait
                {
                    if self.views.overlay() == Some(Overlay::Login) {
                        self.views.close_overlay();
                    }
                    self.views.close_dialog(Dialog::LoginCommand);
                    self.login.waiting = None;
                    self.login.cancelled_wait = false;
                    self.login.error = None;
                    self.login.confirm = None;
                    self.login_needed = false;
                    self.start_login_notice = None;
                    self.say("Logged in".to_owned());
                    if let Some(cmd) = self.login.failed_action.take() {
                        self.run_failed_action(cmd);
                    }
                }
            }
            AgentEvent::AuthFailed(text) => {
                if self.login.waiting.take().is_some()
                    || self.views.overlay() == Some(Overlay::Login)
                {
                    self.login.cancelled_wait = false;
                    self.login.error = Some(safe_text(&text));
                }
            }
            AgentEvent::LoggedOut => {
                self.say("Logged out".to_owned());
            }
            AgentEvent::LogoutFailed(text) => {
                self.say(safe_text(&text));
            }
            AgentEvent::Error(text) => {
                self.say(text.clone());
                self.error = Some(text);
            }
            AgentEvent::ProviderList(rows) => self.provider_list(rows),
            AgentEvent::ProviderListFailed(text) => self.provider_list_failed(&text),
            AgentEvent::ProviderSetFailed { id, text } => self.provider_set_failed(&id, &text),
            AgentEvent::ProviderDisabled => self.provider_disabled(),
            AgentEvent::SessionError { session, text } => {
                if self
                    .unarchiving
                    .as_ref()
                    .is_some_and(|stored| stored.id == session)
                {
                    self.unarchiving = None;
                }
                self.sessions.push_note(
                    &session,
                    model::Note {
                        kind: NoteKind::Error,
                        text: safe_text(&text),
                    },
                    false,
                );
                self.say(text.clone());
                self.error = Some(text);
            }
            AgentEvent::SessionDeleted(id) => self.session_deleted(&id),
            AgentEvent::SessionArchived(id) => self.session_archived(&id),
            AgentEvent::SessionUnarchived { id, found } => self.session_unarchived(&id, found),
            AgentEvent::TitleSet { session, title } => self.title_set(&session, title),
            AgentEvent::Message(text) => {
                self.say(text.clone());
                self.message = Some(text);
            }
            AgentEvent::SessionList {
                sessions,
                next_cursor,
            } if self.continue_scan.is_some() => self.continue_page(sessions, next_cursor),
            AgentEvent::SessionListFailed(text) if self.continue_scan.is_some() => {
                self.continue_failed(&text);
            }
            AgentEvent::SessionList {
                sessions,
                next_cursor,
            } => {
                self.session_list.append_page(sessions, next_cursor);
                self.maybe_load_next_session_page();
            }
            AgentEvent::SessionListFailed(text) => {
                let cursor = self.session_list.loading.take().flatten();
                let clean = safe_text(&text);
                self.error = Some(clean.clone());
                self.session_list.error = Some(ListError {
                    cursor,
                    text: clean,
                });
            }
            AgentEvent::LogEntry(entry) => {
                let ascii = self.settings.ui.ascii;
                if entry.ignored.is_some() {
                    self.note_ignored(entry.session.as_ref());
                }
                self.protocol_log.push_entry(*entry, ascii);
            }
            AgentEvent::ErrorLine(line) => {
                if self.agent_stderr.len() == auth::NO_METHOD_ERROR_LINES {
                    self.agent_stderr.pop_front();
                }
                self.agent_stderr.push_back(safe_text(&line));
                self.protocol_log.push_error(line);
            }
            AgentEvent::LogFileFault(note) => self.note_log_file_fault(note),
            AgentEvent::Failed(failure) => {
                self.pending_options.clear();
                self.pending_defaults.clear();
                self.session_list.loading = None;
                self.unarchiving = None;
                self.reopen_after_login = None;
                self.reopening = None;
                self.post_login_action = None;
                self.note_failure(&failure.kind);
                let name = self.agent_name().to_owned();
                self.notify_agent_failure(&name, &failure.kind);
                self.cut_loading_sessions();
                self.sessions.disconnect_all();
                self.connection.update(AgentEvent::Failed(failure));
            }
            event @ AgentEvent::Connected { .. } => {
                self.connection.update(event);
                self.registry_connected();
                if let Some(saved) = self.reopen_after_login.take() {
                    self.reopen_saved_session(saved);
                } else if let Some(saved) = self.take_disconnected_visible() {
                    self.reopen_saved_session(saved);
                } else if let Some(cmd) = self.post_login_action.take() {
                    if matches!(cmd, ModelCommand::NewSession { .. }) {
                        self.run_failed_action(cmd);
                    } else {
                        if self.sessions.live().next().is_none() {
                            self.start_session();
                        }
                        self.run_failed_action(cmd);
                    }
                } else if self.sessions.live().next().is_none() {
                    // A session that is live already needs no first session.
                    self.begin_first_session();
                }
                self.note_additional_directories();
            }
        }
    }

    /// Run `session.new`: enforce the live session limit, close the session
    /// list if open, and start a new session.
    fn new_session_action(&mut self) {
        if let Some(message) = self.live_limit_message() {
            self.say(message);
            return;
        }
        if self.views.overlay() == Some(Overlay::SessionList) {
            self.close_overlay();
        }
        self.start_session();
    }

    fn live_limit_message(&self) -> Option<String> {
        let limit = usize::try_from(self.settings.sessions.max_live).unwrap_or(usize::MAX);
        if self.sessions.live().count() >= limit {
            let noun = if limit == 1 {
                "live session"
            } else {
                "live sessions"
            };
            Some(format!("Close a session first ({limit} {noun})"))
        } else {
            None
        }
    }

    fn switch_session_next(&mut self) {
        if self.sessions.select_next() {
            self.child_view = None;
            self.mention.active = None;
        }
    }

    fn switch_session_previous(&mut self) {
        if self.sessions.select_previous() {
            self.child_view = None;
            self.mention.active = None;
        }
    }

    fn switch_session_next_waiting(&mut self) {
        if self.sessions.select_next_waiting() {
            self.child_view = None;
            self.mention.active = None;
        } else {
            self.say("No session waits for you".to_owned());
        }
    }

    /// Send `session/new` for the directory of the run. The new session is
    /// starting, and it is the visible session at once.
    fn start_session(&mut self) {
        if !matches!(self.connection, Connection::Connected { .. }) || self.abilities.no_sessions {
            return;
        }
        let _ = self.start_session_for(self.directory.clone(), self.additional_dirs.clone());
    }

    fn start_session_for(&mut self, cwd: PathBuf, additional_directories: Vec<PathBuf>) -> LocalId {
        // The draft of no session moves into the first session.
        let first = self.sessions.live().next().is_none();
        let local = self.sessions.start(
            cwd.clone(),
            additional_directories.clone(),
            &self.settings.transcript,
        );
        if first && let Some(session) = self.sessions.visible_mut() {
            session.draft = std::mem::take(&mut self.draft);
        }
        self.setup_failure = None;
        self.start_login_notice = None;
        self.commands.push(ModelCommand::NewSession {
            local,
            cwd,
            additional_directories,
        });
        local
    }

    /// The agent answered a setup request with an error.
    fn setup_failed(&mut self, local: Option<LocalId>, text: &str, login: bool) {
        let Some(failed) = self.sessions.fail_setup(local) else {
            return;
        };
        let text = safe_text(text);
        if let Some(source) = &failed.fork_source
            && let Some(session) = self.sessions.get_mut(source)
        {
            session
                .timeline
                .push(crate::model::Item::Note(crate::model::Note {
                    kind: crate::model::NoteKind::Error,
                    text: format!("Fork failed: {text}"),
                }));
        }
        if self.sessions.live().next().is_none() {
            // The draft stays in the composer. The queue is lost.
            self.draft = failed.draft;
            self.setup_failure = (!login).then_some(text);
        } else if !login {
            self.say(format!("Session failed: {text}"));
        }
    }

    /// The directory where `lott` started. Each new session has it.
    pub fn set_directory(&mut self, directory: PathBuf) {
        self.directory = directory;
    }

    /// The home directory of the user, shown as `~` in the session list.
    pub fn set_home(&mut self, home: Option<PathBuf>) {
        self.home = home;
    }

    /// The home directory of the user, if it is known.
    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    /// The working directory of this run.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Record the agent command (program, arguments and environment) for this run.
    pub fn set_agent_command(&mut self, command: AgentCommand) {
        self.agent_command = Some(command);
    }

    /// Take the commands for the agent. The loop sends them in order.
    pub fn take_commands(&mut self) -> Vec<ModelCommand> {
        let mut commands = std::mem::take(&mut self.commands);
        // The adapter gets the servers before the first setup request that
        // follows a change, so a reload applies to the next setup request.
        if self.settings.mcp_servers != self.mcp_sent
            && let Some(first) = commands.iter().position(is_setup)
        {
            self.mcp_sent.clone_from(&self.settings.mcp_servers);
            commands.insert(first, ModelCommand::SetMcpServers(self.mcp_sent.clone()));
        }
        commands
    }

    /// The error of the last session setup that failed while no session was
    /// live. The start view shows it.
    pub fn setup_failure(&self) -> Option<&str> {
        self.setup_failure.as_deref()
    }

    /// Write the failure as a note: in each live session for an exit, and
    /// in the visible session for a failed start or handshake.
    fn note_failure(&mut self, kind: &FailureKind) {
        if matches!(self.connection, Connection::Failed(_)) {
            // The first failure stays, and has its note.
            return;
        }
        let ids: Vec<SessionId> = match kind {
            FailureKind::Exit(_) => self.sessions.live().map(|s| s.id.clone()).collect(),
            FailureKind::Start { .. }
            | FailureKind::Handshake { .. }
            | FailureKind::NotAvailable { .. } => {
                self.visible().map(|s| s.id.clone()).into_iter().collect()
            }
        };
        let text = safe_text(&kind.to_string());
        for id in ids {
            self.sessions.apply(
                SessionEvent::Update {
                    session: id,
                    time: None,
                    update: SessionUpdate::Note(model::Note {
                        kind: NoteKind::Error,
                        text: text.clone(),
                    }),
                },
                self.clock(),
                &self.settings.transcript,
            );
        }
    }

    /// Start the agent again, or ask first when a live session still works.
    fn restart(&mut self) {
        if matches!(self.connection, Connection::Unselected) {
            return;
        }
        let working = self.sessions.live().filter(|s| works(s)).count();
        if working == 0 {
            self.start_again();
        } else {
            self.views.close_overlay();
            self.views.open_dialog(Dialog::Restart { working });
        }
    }

    /// The context of the keys: the context of the focus, or `popup` while
    /// the slash list or mention list is open.
    fn input_context(&self) -> Context {
        if self.slash_open() || self.mention_open() {
            Context::Popup
        } else {
            self.focus().context()
        }
    }

    /// The reason that `action` is not available now.
    fn unavailable(&self, action: &Action) -> Option<&'static str> {
        if self.screen_reader() && reader::WITHOUT_EFFECT.contains(&action.id) {
            return Some(reader::NOT_AVAILABLE);
        }
        let disconnected = !matches!(self.connection, Connection::Connected { .. });
        if self.in_child_view() && subagents::CHILD_ACTIONS.contains(&action.id) {
            return Some(subagents::NOT_POSSIBLE);
        }
        match action.id {
            "agent.login" if !matches!(self.connection, Connection::Connected { .. }) => {
                Some("The agent is not connected")
            }
            "diff.review" if self.visible().is_none() => Some(NO_SESSION),
            "review.comment" | "review.submit" if self.in_child_view() => {
                Some(review::NOT_FOR_SUBAGENT)
            }
            "agent.logout" if !self.abilities.logout => Some("The agent cannot log out"),
            "agent.logout" if !matches!(self.connection, Connection::Connected { .. }) => {
                Some("The agent is not connected")
            }
            "prompt.paste_image" if self.composer().shell_mode() => Some(NO_IMAGES_IN_SHELL),
            "session.new" | "session.fork" | "session.rename" | "session.delete"
            | "session.archive" | "view.fork_here"
                if disconnected =>
            {
                Some("The agent is not connected")
            }
            "providers.view" | "providers.disable" => self.providers_unavailable(action.id),
            "session.fork" if !self.abilities.fork_session => {
                Some("The agent cannot fork a session")
            }
            "view.fork_here" if !self.abilities.fork_session => {
                Some("The agent cannot fork a session")
            }
            "view.fork_here" if !self.viewer_has_fork_point() => Some(session_ops::NO_FORK_POINT),
            "session.rename" if !self.abilities.rename_session => {
                Some("The agent cannot rename a session")
            }
            "session.delete" if !self.abilities.delete_session => {
                Some("The agent cannot delete a session")
            }
            "session.archive" if !self.abilities.archive => {
                Some("The agent cannot archive a session")
            }
            "session.mode"
            | "session.mode_cycle"
            | "session.model"
            | "session.thought_level"
            | "session.thought_raise"
            | "session.thought_lower" => self.set_action_unavailable(action.id),
            _ => None,
        }
    }

    fn set_action_unavailable(&self, id: &str) -> Option<&'static str> {
        if self.in_child_view() {
            return Some(SUBAGENT_SETTINGS);
        }
        let Some(session) = self.visible() else {
            return Some(NO_SESSION);
        };
        if session.is_starting() {
            return Some(NOT_READY);
        }
        if matches!(self.connection, Connection::Failed(_)) {
            return Some(DISCONNECTED);
        }
        let (category, reason) = match id {
            "session.mode" | "session.mode_cycle" => ("mode", "The agent has no modes"),
            "session.model" => ("model", "The agent has no model choice"),
            "session.thought_level" | "session.thought_raise" | "session.thought_lower" => {
                ("thought_level", "The agent has no thought levels")
            }
            _ => return None,
        };
        config_ui::option_by_category(&session.config_options, category)
            .is_none()
            .then_some(reason)
    }

    /// The commands of the visible session.
    fn agent_commands(&self) -> &[model::AdvertisedCommand] {
        self.sessions
            .visible()
            .map_or(&[], |session| session.commands.as_slice())
    }

    /// The display name of the connected agent, or `"agent"` before connection.
    pub fn agent_name(&self) -> &str {
        match &self.connection {
            Connection::Connected { name } => name,
            _ => "agent",
        }
    }

    /// The text after `/` while the draft is a slash name.
    fn slash_query(&self) -> Option<&str> {
        if self.composer().shell_mode() {
            return None;
        }
        let text = self.composer().text();
        let query = text.strip_prefix('/')?;
        (!query.contains([' ', '\n'])).then_some(query)
    }

    /// The rows of the slash list for the draft.
    fn slash_matches(&self) -> Vec<SlashRow> {
        self.slash_query().map_or_else(Vec::new, |query| {
            commands::slash_rows(query, self.agent_name(), self.agent_commands())
        })
    }

    /// Whether the slash list shows.
    fn slash_open(&self) -> bool {
        self.focus() == Focus::Composer && !self.slash.dismissed && !self.slash_matches().is_empty()
    }

    /// A new draft starts a new selection, and opens the popup again.
    fn sync_slash(&mut self) {
        let text = self.composer().text();
        if self.slash.text != text {
            self.slash = SlashState {
                text: text.to_owned(),
                ..SlashState::default()
            };
        }
    }

    /// The slash list, while it shows.
    pub fn slash_list(&self) -> Option<SlashList> {
        self.slash_open().then(|| {
            let rows = self.slash_matches();
            SlashList {
                selected: self.slash.selected.min(rows.len() - 1),
                rows,
            }
        })
    }

    /// The input hint of the agent command that the draft names, while the
    /// draft has no argument.
    pub fn input_hint(&self) -> Option<String> {
        if self.composer().shell_mode() {
            return None;
        }
        let text = self.composer().text();
        let name = text.strip_prefix('/')?.trim_end_matches(' ');
        self.agent_commands()
            .iter()
            .find(|command| command.name == name)
            .and_then(|command| command.hint.clone())
    }

    fn run_popup(&mut self, id: &str, now: Instant) {
        let rows = self.slash_matches();
        let last = rows.len().saturating_sub(1);
        let selected = self.slash.selected.min(last);
        match id {
            "list.up" => self.slash.selected = selected.saturating_sub(1),
            "list.down" => self.slash.selected = (selected + 1).min(last),
            "list.page_up" => self.slash.selected = selected.saturating_sub(commands::PAGE),
            "list.page_down" => self.slash.selected = (selected + commands::PAGE).min(last),
            "list.first" => self.slash.selected = 0,
            "list.last" => self.slash.selected = last,
            "list.cancel" => self.slash.dismissed = true,
            "list.accept" => {
                let text = format!("{} ", rows[selected].name);
                self.edit_composer(|d, _| d.replace_text(&text));
            }
            "popup.submit" => {
                let text = rows[selected].name.clone();
                self.edit_composer(|d, _| d.replace_text(&text));
                self.submit(now);
            }
            _ => {}
        }
    }

    fn effective_run_dir(&self) -> PathBuf {
        if !self.directory.as_os_str().is_empty() {
            self.directory.clone()
        } else {
            self.visible()
                .and_then(|s| s.cwd.clone())
                .unwrap_or_default()
        }
    }

    fn effective_additional_dirs(&self) -> Vec<PathBuf> {
        self.visible()
            .and_then(|s| s.additional_directories.clone())
            .unwrap_or_default()
    }

    fn mention_open(&self) -> bool {
        self.focus() == Focus::Composer && self.mention.active.is_some()
    }

    fn open_mention(&mut self, at_byte: usize, now: Instant) {
        self.mention.active = Some(ActiveMention {
            at_byte,
            last_query: String::new(),
            selected: 0,
        });
        self.maybe_request_index(now);
    }

    fn maybe_request_index(&mut self, now: Instant) {
        let run_dir = self.effective_run_dir();
        let additional_dirs = self.effective_additional_dirs();
        let roots = (run_dir.clone(), additional_dirs.clone());
        let roots_changed = self.mention.index.roots.as_ref() != Some(&roots);
        let needs_build = if !self.mention.index.has_completed {
            !self.mention.index.building || roots_changed
        } else if roots_changed {
            true
        } else {
            !self.mention.index.building
                && self.mention.index.completed_at.is_some_and(|t| {
                    now.saturating_duration_since(t) > attachments::INDEX_REFRESH_AGE
                })
        };
        if needs_build {
            self.mention.index.generation += 1;
            self.mention.index.roots = Some(roots);
            self.mention.index.building = true;
            if !self.mention.index.has_completed || roots_changed {
                self.mention.index.partial.clear();
                if roots_changed {
                    self.mention.index.entries.clear();
                    self.mention.index.dir_entries.clear();
                    self.mention.index.requested_dirs.clear();
                    self.mention.index.has_completed = false;
                    self.mention.index.at_limit = false;
                }
            }
            self.index_requests.push(IndexRequest::Build {
                generation: self.mention.index.generation,
                run_dir,
                additional_dirs,
            });
        }
    }

    fn apply_index_event(&mut self, event: IndexEvent, now: Instant) {
        match event {
            IndexEvent::Batch {
                generation,
                entries,
            } => {
                if generation == self.mention.index.generation && !self.mention.index.has_completed
                {
                    self.mention.index.partial.extend(entries);
                }
            }
            IndexEvent::Finished {
                generation,
                entries,
                at_limit,
            } => {
                if generation == self.mention.index.generation {
                    self.mention.index.entries = entries;
                    self.mention.index.partial.clear();
                    self.mention.index.dir_entries.clear();
                    self.mention.index.requested_dirs.clear();
                    self.mention.index.at_limit = at_limit;
                    self.mention.index.building = false;
                    self.mention.index.has_completed = true;
                    self.mention.index.completed_at = Some(now);
                }
            }
            IndexEvent::DirEntries {
                generation,
                entries,
                ..
            } => {
                if generation == self.mention.index.generation {
                    for entry in entries {
                        let known = self
                            .mention
                            .index
                            .entries
                            .iter()
                            .chain(self.mention.index.dir_entries.iter())
                            .any(|existing| existing.path == entry.path);
                        if !known {
                            self.mention.index.dir_entries.push(entry);
                        }
                    }
                }
            }
        }
    }

    fn mention_query(&self) -> Option<&str> {
        let active = self.mention.active.as_ref()?;
        let draft = self.composer();
        let text = draft.text();
        let cursor = draft.cursor();
        if active.at_byte >= text.len()
            || text.as_bytes().get(active.at_byte) != Some(&b'@')
            || cursor <= active.at_byte
        {
            return None;
        }
        let query = text.get(active.at_byte + 1..cursor)?;
        if query
            .chars()
            .any(|c| c.is_whitespace() || composer::is_chip_char(c))
        {
            return None;
        }
        Some(query)
    }

    fn sync_mention(&mut self) {
        let Some(query) = self.mention_query().map(str::to_owned) else {
            self.mention.active = None;
            return;
        };
        if let Some(active) = &mut self.mention.active
            && active.last_query != query
        {
            active.last_query = query.clone();
            active.selected = 0;
        }
        if self.mention.index.has_completed
            && self.mention.index.at_limit
            && let Some(slash) = query.rfind('/')
        {
            let dir_prefix = &query[..=slash];
            if !dir_prefix.is_empty() && !self.mention.index.requested_dirs.contains(dir_prefix) {
                self.mention
                    .index
                    .requested_dirs
                    .insert(dir_prefix.to_owned());
                let (run_dir, additional_dirs) =
                    self.mention.index.roots.clone().unwrap_or_else(|| {
                        (self.effective_run_dir(), self.effective_additional_dirs())
                    });
                self.index_requests.push(IndexRequest::ReadDir {
                    generation: self.mention.index.generation,
                    run_dir,
                    additional_dirs,
                    dir_prefix: dir_prefix.to_owned(),
                });
            }
        }
    }

    fn mention_matches(&self, query: &str) -> Vec<IndexEntry> {
        if !self.mention.index.has_completed {
            attachments::match_and_sort_entries(&self.mention.index.partial, query)
                .into_iter()
                .cloned()
                .collect()
        } else if self.mention.index.dir_entries.is_empty() {
            attachments::match_and_sort_entries(&self.mention.index.entries, query)
                .into_iter()
                .cloned()
                .collect()
        } else {
            let mut combined = Vec::with_capacity(
                self.mention.index.entries.len() + self.mention.index.dir_entries.len(),
            );
            combined.extend(self.mention.index.entries.iter().cloned());
            combined.extend(self.mention.index.dir_entries.iter().cloned());
            attachments::match_and_sort_entries(&combined, query)
                .into_iter()
                .cloned()
                .collect()
        }
    }

    /// The mention popup, while it is open.
    pub fn mention_list(&self) -> Option<MentionList> {
        if !self.mention_open() {
            return None;
        }
        let query = self.mention_query()?.to_owned();
        let rows = self.mention_matches(&query);
        let active = self.mention.active.as_ref()?;
        let selected = active.selected.min(rows.len().saturating_sub(1));
        Some(MentionList {
            query,
            rows,
            selected,
            indexing: self.mention.index.building && !self.mention.index.has_completed,
            at_limit: self.mention.index.has_completed && self.mention.index.at_limit,
        })
    }

    fn run_mention_key(&mut self, key: Key, action: &'static Action, now: Instant) {
        let id = action.id;
        if id == "popup.submit" {
            self.run_mention_popup("list.accept");
        } else if id == "list.accept" && key == Key::plain(KeyCode::Tab) {
            self.run_mention_popup("mention.complete");
        } else if id == "mention.complete" || id.starts_with("list.") {
            self.run_mention_popup(id);
        } else {
            self.run(action, now);
        }
    }

    fn run_mention_popup(&mut self, id: &str) {
        let Some(list) = self.mention_list() else {
            return;
        };
        let last = list.rows.len().saturating_sub(1);
        let selected = list.selected.min(last);
        match id {
            "list.up" => {
                if let Some(active) = &mut self.mention.active {
                    active.selected = selected.saturating_sub(1);
                }
            }
            "list.down" => {
                if let Some(active) = &mut self.mention.active {
                    active.selected = (selected + 1).min(last);
                }
            }
            "list.page_up" => {
                if let Some(active) = &mut self.mention.active {
                    active.selected = selected.saturating_sub(attachments::MENTION_POPUP_MAX_ROWS);
                }
            }
            "list.page_down" => {
                if let Some(active) = &mut self.mention.active {
                    active.selected = (selected + attachments::MENTION_POPUP_MAX_ROWS).min(last);
                }
            }
            "list.first" => {
                if let Some(active) = &mut self.mention.active {
                    active.selected = 0;
                }
            }
            "list.last" => {
                if let Some(active) = &mut self.mention.active {
                    active.selected = last;
                }
            }
            "list.cancel" => {
                self.mention.active = None;
            }
            "list.accept" => {
                self.accept_mention_row(list.rows.get(selected));
            }
            "mention.complete" => match list.rows.get(selected) {
                Some(entry) if entry.is_dir => {
                    if let Some(at_byte) = self.mention.active.as_ref().map(|a| a.at_byte) {
                        let cursor = self.composer().cursor();
                        let dir_path = entry.path.clone();
                        self.edit_composer(|d, _| {
                            d.replace_range_with_text(at_byte + 1, cursor, &dir_path);
                        });
                    }
                }
                row => self.accept_mention_row(row),
            },
            _ => {}
        }
    }

    fn accept_mention_row(&mut self, row: Option<&IndexEntry>) {
        if let Some(entry) = row
            && let Some(at_byte) = self.mention.active.as_ref().map(|a| a.at_byte)
        {
            let cursor = self.composer().cursor();
            let chip = Chip::mention_entry(&entry.path, entry.absolute_path.clone(), entry.is_dir);
            self.edit_composer(|d, _| d.replace_range_with_chip_and_space(at_byte, cursor, chip));
        }
        self.mention.active = None;
    }

    fn paste_raw(&mut self, text: &str) {
        let lines = self.settings.composer.paste_chip_lines;
        let chars = self.settings.composer.paste_chip_chars;
        self.edit_composer(|draft, _| draft.paste(text, lines, chars));
    }

    fn can_attach_image(&self) -> bool {
        matches!(self.connection, Connection::Connected { .. }) && self.abilities.image_prompt
    }

    fn attach_image_bytes(&mut self, bytes: Arc<[u8]>) {
        if !self.can_attach_image() {
            self.show_message(attachments::AGENT_NO_IMAGES.to_owned());
            return;
        }
        let Some(mime) = attachments::detect_image_mime(&bytes) else {
            self.show_message(attachments::UNSUPPORTED_IMAGE.to_owned());
            return;
        };
        let size = bytes.len() as u64;
        let limit = self.settings.attachments.image_max_bytes;
        if size > limit {
            self.show_message(attachments::image_too_large_message(size, limit));
            return;
        }
        let number = self.composer().next_image_number();
        self.insert_chip(Chip::image_data(number, mime, bytes));
    }

    fn apply_clipboard_image(&mut self, outcome: ClipboardImageOutcome) {
        match outcome {
            ClipboardImageOutcome::NoProgram => {
                self.show_message(attachments::INSTALL_CLIPBOARD_PROGRAM.to_owned());
            }
            ClipboardImageOutcome::NoImage => {
                self.show_message(attachments::NO_CLIPBOARD_IMAGE.to_owned());
            }
            ClipboardImageOutcome::UnsupportedFormat => {
                if !self.can_attach_image() {
                    self.show_message(attachments::AGENT_NO_IMAGES.to_owned());
                } else {
                    self.show_message(attachments::UNSUPPORTED_IMAGE.to_owned());
                }
            }
            ClipboardImageOutcome::Image(bytes) => self.attach_image_bytes(bytes),
        }
    }

    fn apply_pasted_path(&mut self, outcome: PastedPathOutcome) {
        match outcome {
            PastedPathOutcome::NotFound { raw } => self.paste_raw(&raw),
            PastedPathOutcome::Image {
                mime_type: _,
                size,
                data,
            } => {
                if !self.can_attach_image() {
                    self.show_message(attachments::AGENT_NO_IMAGES.to_owned());
                    return;
                }
                let limit = self.settings.attachments.image_max_bytes;
                if size > limit {
                    self.show_message(attachments::image_too_large_message(size, limit));
                    return;
                }
                let Some(bytes) = data else {
                    self.show_message(attachments::image_too_large_message(size, limit));
                    return;
                };
                let Some(detected) = attachments::detect_image_mime(&bytes) else {
                    self.show_message(attachments::UNSUPPORTED_IMAGE.to_owned());
                    return;
                };
                let number = self.composer().next_image_number();
                self.insert_chip(Chip::image_data(number, detected, bytes));
            }
            PastedPathOutcome::File { raw, path, is_dir } => {
                let run_dir = self.effective_run_dir();
                if !run_dir.as_os_str().is_empty()
                    && let Ok(rel) = path.strip_prefix(&run_dir)
                    && !rel.as_os_str().is_empty()
                {
                    let display = rel.to_string_lossy().into_owned();
                    let chip = Chip::mention_entry(&display, path, is_dir);
                    self.insert_chip(chip);
                    return;
                }
                for additional in self.effective_additional_dirs() {
                    if !additional.as_os_str().is_empty()
                        && path.starts_with(&additional)
                        && path != additional
                    {
                        let display = path.to_string_lossy().into_owned();
                        let chip = Chip::mention_entry(&display, path, is_dir);
                        self.insert_chip(chip);
                        return;
                    }
                }
                self.paste_raw(&raw);
            }
        }
    }

    /// Take pending file index requests for the host layer.
    pub fn take_index_requests(&mut self) -> Vec<IndexRequest> {
        std::mem::take(&mut self.index_requests)
    }

    /// Take and clear a pending `prompt.paste_image` request.
    pub fn take_clipboard_image_request(&mut self) -> bool {
        std::mem::take(&mut self.clipboard_image_requested)
    }

    /// Take a pending bracketed paste path inspection request.
    pub fn take_paste_request(&mut self) -> Option<PasteRequest> {
        self.paste_request.take()
    }

    /// Take a submitted draft awaiting mention file resolution on disk.
    pub fn take_pending_prompt(&mut self) -> Option<PendingPrompt> {
        self.pending_prompt.take().map(|p| *p)
    }

    /// The palette, while its overlay is open.
    pub fn palette(&self) -> Option<PaletteView> {
        (self.views.overlay() == Some(Overlay::Palette)).then(|| {
            let rows = self.palette_matches();
            PaletteView {
                filter: self.palette.filter.clone(),
                selected: self.palette.selected.min(rows.len().saturating_sub(1)),
                rows,
            }
        })
    }

    fn palette_matches(&self) -> Vec<PaletteRow> {
        commands::palette_rows(&self.palette.filter, &self.keymap, |action| {
            self.unavailable(action)
        })
    }

    fn run_palette(&mut self, id: &str, now: Instant) {
        let rows = self.palette_matches();
        let last = rows.len().saturating_sub(1);
        let selected = self.palette.selected.min(last);
        match id {
            "list.up" => self.palette.selected = selected.saturating_sub(1),
            "list.down" => self.palette.selected = (selected + 1).min(last),
            "list.page_up" => self.palette.selected = selected.saturating_sub(commands::PAGE),
            "list.page_down" => self.palette.selected = (selected + commands::PAGE).min(last),
            "list.first" => self.palette.selected = 0,
            "list.last" => self.palette.selected = last,
            "list.cancel" => {
                self.close_overlay();
            }
            "list.accept" => {
                // A row that is not available shows its reason and runs nothing.
                let Some(row) = rows.get(selected).filter(|row| row.unavailable.is_none()) else {
                    return;
                };
                self.close_overlay();
                self.run(row.action, now);
            }
            _ => {}
        }
    }

    /// The help, while its overlay is open.
    pub fn help(&self) -> Option<HelpView> {
        (self.views.overlay() == Some(Overlay::Help)).then(|| {
            let context = self.help.context.unwrap_or(Context::Composer);
            let rows = commands::help_rows(context, &self.keymap);
            HelpView {
                selected: self.help.selected.min(rows.len().saturating_sub(1)),
                rows,
                hint: (self.settings.ui.mouse != settings::Mouse::Off)
                    .then_some(commands::SHIFT_SELECT_HINT),
            }
        })
    }

    fn run_help(&mut self, id: &str) {
        let context = self.help.context.unwrap_or(Context::Composer);
        let last = commands::help_rows(context, &self.keymap)
            .len()
            .saturating_sub(1);
        let selected = self.help.selected.min(last);
        match id {
            "list.up" => self.help.selected = selected.saturating_sub(1),
            "list.down" => self.help.selected = (selected + 1).min(last),
            "list.page_up" => self.help.selected = selected.saturating_sub(commands::PAGE),
            "list.page_down" => self.help.selected = (selected + commands::PAGE).min(last),
            "list.first" => self.help.selected = 0,
            "list.last" => self.help.selected = last,
            "list.cancel" => {
                self.close_overlay();
            }
            _ => {}
        }
    }

    /// Open the agent picker at the start, when no agent has started yet.
    pub fn open_agent_picker(&mut self) {
        if self.agent_started {
            return;
        }
        self.connection = Connection::Unselected;
        self.picker_active = true;
        self.views.open_overlay(Overlay::AgentPicker);
        self.request_index();
    }

    /// Record the agent selected for this run (from the command line or
    /// `default_agent`). Once set, the agent picker cannot open.
    pub fn set_selected_agent(&mut self, agent: SelectedAgent) {
        self.selected_agent = Some(agent);
        self.agent_started = true;
        self.picker_active = false;
        if self.views.overlay() == Some(Overlay::AgentPicker) {
            self.views.close_overlay();
        }
        if matches!(self.connection, Connection::Unselected) {
            self.connection = Connection::Connecting;
        }
    }

    /// The agent chosen for this run, if one has been selected.
    pub fn selected_agent(&self) -> Option<&SelectedAgent> {
        self.selected_agent.as_ref()
    }

    /// The identity of the agent for its state files, once an agent is chosen.
    pub fn agent_identity(&self) -> Option<String> {
        self.selected_agent.as_ref().map(SelectedAgent::identity)
    }

    /// Update the registry status shown in the agent picker.
    pub fn set_registry_status(&mut self, status: RegistryStatus) {
        self.agent_picker.registry_status = status;
    }

    /// Update the registry entries shown in the agent picker, keeping the
    /// user's filter and selection.
    pub fn set_registry_entries(&mut self, entries: Vec<RegistryEntry>) {
        let current_key = self
            .agent_picker_rows()
            .0
            .get(self.agent_picker.selected)
            .map(|row| {
                (
                    matches!(row.kind, AgentRowKind::Named { .. }),
                    row.id.clone(),
                )
            });
        self.agent_picker.registry_entries = entries;
        let (rows, _) = self.agent_picker_rows();
        if let Some(key) = current_key
            && let Some(pos) = rows.iter().position(|row| {
                (matches!(row.kind, AgentRowKind::Named { .. }), &row.id) == (key.0, &key.1)
            })
        {
            self.agent_picker.selected = pos;
        } else {
            self.agent_picker.selected =
                self.agent_picker.selected.min(rows.len().saturating_sub(1));
        }
    }

    fn agent_picker_rows(&self) -> (Vec<AgentPickerRow>, bool) {
        catalog::picker_rows(
            &self.settings.agents,
            &self.agent_picker.registry_entries,
            &self.agent_picker.filter,
        )
    }

    /// The agent picker view, while its overlay is open.
    pub fn agent_picker(&self) -> Option<AgentPickerView> {
        (self.views.overlay() == Some(Overlay::AgentPicker)).then(|| {
            let (rows, has_any_agent) = self.agent_picker_rows();
            AgentPickerView {
                filter: self.agent_picker.filter.clone(),
                selected: self.agent_picker.selected.min(rows.len().saturating_sub(1)),
                rows,
                status: self.agent_picker.registry_status.clone(),
                has_any_agent,
            }
        })
    }

    /// Take a pending command to start an agent selected from the picker.
    pub fn take_start_agent(&mut self) -> Option<AgentCommand> {
        self.pending_start.take()
    }

    /// Hint lines shown below `Agent failed to start` on the start view.
    pub fn failure_hints(&self) -> Vec<String> {
        let Connection::Failed(failure) = &self.connection else {
            return Vec::new();
        };
        match &failure.kind {
            FailureKind::NotAvailable { reasons } => {
                let mut hints = vec![format!("Not available here: {}", reasons.join("; "))];
                if reasons.iter().any(|r| r == "needs npx") {
                    hints.push("Install Node.js".to_owned());
                }
                if reasons.iter().any(|r| r == "needs uvx") {
                    hints.push("Install uv".to_owned());
                }
                hints
            }
            FailureKind::Start {
                program,
                not_found: true,
                ..
            } if self
                .selected_agent
                .as_ref()
                .is_some_and(SelectedAgent::is_named) =>
            {
                if program.contains('/') {
                    vec![format!("Looked for {program}")]
                } else {
                    vec![format!("Looked for {program} in PATH")]
                }
            }
            _ => Vec::new(),
        }
    }

    fn close_overlay(&mut self) {
        self.views.close_focus();
        self.resume_list_closed();
        if self.picker_active && !self.agent_started && self.views.overlay().is_none() {
            self.views.open_overlay(Overlay::AgentPicker);
        }
        if self.focus() == Focus::Dialog(Dialog::LoginCommand) {
            let now = self.clock();
            if let Some(confirm) = self.login.confirm.as_mut() {
                confirm.opened_at = now;
            }
        }
    }

    fn run_agent_picker(&mut self, id: &str) {
        let (rows, _) = self.agent_picker_rows();
        let last = rows.len().saturating_sub(1);
        let selected = self.agent_picker.selected.min(last);
        match id {
            "list.up" => self.agent_picker.selected = selected.saturating_sub(1),
            "list.down" => self.agent_picker.selected = (selected + 1).min(last),
            "list.page_up" => {
                self.agent_picker.selected = selected.saturating_sub(commands::PAGE);
            }
            "list.page_down" => {
                self.agent_picker.selected = (selected + commands::PAGE).min(last);
            }
            "list.first" => self.agent_picker.selected = 0,
            "list.last" => self.agent_picker.selected = last,
            "list.cancel" => self.end(Exit::Quit),
            "list.accept" => {
                let Some(row) = rows.get(selected) else {
                    return;
                };
                match row.kind {
                    AgentRowKind::Named { .. } => {
                        let protocol = self.settings.protocol;
                        let Some(command) = self
                            .settings
                            .agents
                            .get(&row.id)
                            .and_then(|agent| catalog::named_agent_command(agent, protocol))
                        else {
                            return;
                        };
                        self.selected_agent = Some(SelectedAgent::Named {
                            name: row.id.clone(),
                        });
                        self.agent_command = Some(command.clone());
                        self.agent_started = true;
                        self.picker_active = false;
                        self.connection = Connection::Connecting;
                        self.views.close_overlay();
                        self.pending_start = Some(command);
                    }
                    AgentRowKind::Registry { .. } => {
                        let Some(entry) = self
                            .agent_picker
                            .registry_entries
                            .iter()
                            .find(|e| e.id == row.id)
                        else {
                            return;
                        };
                        if let Some(reason) = &entry.quarantine {
                            self.show_message(format!(
                                "This agent is quarantined: {}",
                                safe_text(reason)
                            ));
                        } else if let RegistryAvailability::Unavailable(reasons) =
                            &entry.availability
                        {
                            self.show_message(format!(
                                "Not available here: {}",
                                reasons.join("; ")
                            ));
                        } else {
                            let entry = entry.clone();
                            self.begin_start(entry, start::Origin::Picker, self.clock());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Ask the terminal loop to stop the agent and start it again.
    fn start_again(&mut self) {
        // Each request that the loop takes gives one start event.
        if !self.restart {
            self.restart = true;
            self.pending_starts += 1;
        }
        self.connection.restart();
        self.unarchiving = None;
        // The agent that would answer a setup request is gone.
        self.commands.clear();
        if let Some(failed) = self.sessions.drop_starting().pop()
            && self.sessions.live().next().is_none()
        {
            self.draft = failed.draft;
        }
        // The new agent tells these again in its handshake.
        self.abilities = Abilities::default();
        self.handshake = None;
        self.auth_methods.clear();
        self.agent_stderr.clear();
        self.requests.clear();
        self.login_needed = false;
        self.pending_options.clear();
        self.pending_defaults.clear();
        self.child_view = None;
        self.login_hold_sent = false;
        self.start_login_notice = None;
    }

    /// Run the action. An action that a later task implements does nothing.
    fn run(&mut self, action: &'static Action, now: Instant) {
        self.run_with(action, "", now);
    }

    /// Run the action with the text that a client command took after its
    /// slash name.
    fn run_with(&mut self, action: &'static Action, argument: &str, now: Instant) {
        let armed = self.quit_armed.take();
        if self.focus() == Focus::Dialog(Dialog::Rename) && self.run_rename(action.id) {
            return;
        }
        if let Some(reason) = self.unavailable(action) {
            self.say(reason.to_owned());
            return;
        }
        if self.run_permission(action.id, now) {
            return;
        }
        if self.screen_reader() {
            if self.reader_action(action.id, argument) {
                return;
            }
            let views = self.reader_views();
            self.run_action(action, argument, armed, now);
            self.reader_close_view(views);
        } else {
            self.run_action(action, argument, armed, now);
        }
    }

    /// Run the action after the checks of [`Self::run_with`].
    fn run_action(
        &mut self,
        action: &'static Action,
        argument: &str,
        armed: Option<Instant>,
        now: Instant,
    ) {
        match action.id {
            "session.close" => self.close_action(),
            "session.fork" => self.fork_action(),
            "view.fork_here" => self.fork_here_action(),
            "session.rename" => self.rename_action(argument),
            "session.delete" => self.delete_action(),
            "session.archive" => self.archive_action(),
            "confirm.yes" if self.focus() == Focus::Dialog(Dialog::Confirm) => self.confirm_yes(),
            "confirm.no" if self.focus() == Focus::Dialog(Dialog::Confirm) => self.confirm_no(),
            "session.config" => {
                self.config_list = ConfigListState::default();
                self.views.open_overlay(Overlay::ConfigList);
            }
            "session.mode" => self.run_category_action("mode", argument),
            "session.model" => self.run_category_action("model", argument),
            "session.thought_level" => self.run_category_action("thought_level", argument),
            "theme.pick" => self.theme_action(argument),
            "session.mode_cycle" => self.cycle_mode(),
            "session.thought_raise" => self.step_thought(true),
            "session.thought_lower" => self.step_thought(false),
            action::CANCEL_OR_QUIT => self.cancel_or_quit(armed, now),
            action::QUIT => self.quit(),
            action::REDRAW => {
                // A redraw is not a step of the cancel table.
                self.quit_armed = armed;
                self.redraws += 1;
            }
            action::SUSPEND => {
                self.quit_armed = armed;
                self.suspend = true;
            }
            "session.new" => self.new_session_action(),
            "session.next" => self.switch_session_next(),
            "session.previous" => self.switch_session_previous(),
            "session.next_waiting" => self.switch_session_next_waiting(),
            "session.list" => self.open_session_list(),
            "subagent.view" => self.open_subagent_list(),
            "providers.view" => self.open_providers(),
            "transcript.view" => self.open_viewer(None),
            "transcript.find" => self.find(argument),
            "transcript.copy_last" => self.copy_last(),
            "transcript.export" => self.export(argument),
            "plan.toggle" => self.toggle_plan(),
            "plan.view" => self.open_plan_view(),
            "diff.review" => self.open_review(),
            id if self.focus() == Focus::Overlay(Overlay::Review) => self.run_review(id),
            "transcript.thoughts_toggle" => self.toggle_thoughts(),
            "transcript.detail_toggle" => self.toggle_detail(),
            // The login command dialog scrolls its own text with these keys.
            id @ ("transcript.scroll_up"
            | "transcript.scroll_down"
            | "transcript.top"
            | "transcript.bottom")
                if self.focus() == Focus::Dialog(Dialog::LoginCommand) =>
            {
                self.run_login_confirm(id, now);
            }
            "transcript.scroll_up" => self.scroll_transcript_up(),
            "transcript.scroll_down" => self.scroll_transcript_down(),
            "transcript.top" => self.scroll_transcript_top(),
            "transcript.bottom" => self.scroll_transcript_bottom(),
            "app.protocol_log" => {
                if self.views.overlay() == Some(Overlay::ProtocolLog) {
                    self.protocol_log.cancel_search();
                    self.close_overlay();
                } else {
                    self.protocol_log.open();
                    self.views.open_overlay(Overlay::ProtocolLog);
                }
            }
            "app.status" => {
                self.status_scroll = 0;
                self.views.open_overlay(Overlay::Status);
            }
            "config.reload" => {
                self.reload_requested = true;
            }
            "app.palette" => {
                if self.views.overlay() != Some(Overlay::Palette) {
                    self.palette = Palette::default();
                }
                self.views.open_overlay(Overlay::Palette);
            }
            "app.help" => {
                let context = self.input_context();
                self.help = Help {
                    context: Some(context),
                    selected: 0,
                };
                self.views.open_overlay(Overlay::Help);
            }
            "queue.open" => {
                self.queue_overlay = QueueOverlayState::default();
                self.views.open_overlay(Overlay::Queue);
            }
            "view.close" if matches!(self.focus(), Focus::Overlay(Overlay::TranscriptViewer)) => {
                self.close_overlay();
            }
            "view.close" if self.focus() == Focus::Overlay(Overlay::PlanView) => {
                self.close_overlay();
            }
            id if self.focus() == Focus::Overlay(Overlay::PlanView) => self.run_plan_view(id),
            id if self.focus() == Focus::Overlay(Overlay::TranscriptViewer) => {
                self.run_viewer(id);
            }
            "view.close" if self.focus() == Focus::Overlay(Overlay::Status) => {
                self.views.close_focus();
            }
            "view.copy_item" if self.focus() == Focus::Overlay(Overlay::Status) => {
                self.pending_copy = Some(CopyRequest {
                    text: self.status_lines().join("\n"),
                    label: "Copied the status".to_owned(),
                });
            }
            id if self.focus() == Focus::Overlay(Overlay::Status) => self.run_status(id),
            id if self.focus() == Focus::Overlay(Overlay::ProtocolLog) => {
                self.run_protocol_log(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::SessionList) => {
                self.run_session_list(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::SubagentList) => {
                self.run_subagent_list(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::Providers) => self.run_providers(id),
            id if self.focus() == Focus::Overlay(Overlay::HistorySearch) => {
                self.run_history_search(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::Palette) => self.run_palette(id, now),
            id if self.focus() == Focus::Overlay(Overlay::Help) => self.run_help(id),
            id if self.focus() == Focus::Overlay(Overlay::AgentPicker) => {
                self.run_agent_picker(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::ConfigList) => {
                self.run_config_list(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::ThemePicker) => {
                self.run_theme_picker(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::ValuePicker) => {
                self.run_value_picker(id);
            }
            id if self.focus() == Focus::Overlay(Overlay::Queue) => self.run_queue_overlay(id),
            id if self.mention_open()
                && (id.starts_with("list.")
                    || id == "popup.submit"
                    || id == "mention.complete") =>
            {
                let mapped = if id == "popup.submit" {
                    "list.accept"
                } else {
                    id
                };
                self.run_mention_popup(mapped);
            }
            id if self.focus() == Focus::Overlay(Overlay::Login) => {
                self.run_login(id, now);
            }
            id if self.focus() == Focus::Dialog(Dialog::LoginCommand) => {
                self.run_login_confirm(id, now);
            }
            id if self.slash_open() && (id.starts_with("list.") || id == "popup.submit") => {
                self.run_popup(id, now);
            }
            "app.interrupt" if self.in_child_view() && self.focus() == Focus::Composer => {
                self.close_child_view();
            }
            "app.interrupt" => self.interrupt(),
            "confirm.yes" if self.focus() == Focus::Dialog(Dialog::UpdateChoice) => {
                self.update_choice_yes(now);
            }
            "list.up" if self.focus() == Focus::Dialog(Dialog::UpdateChoice) => {
                self.select_update_choice(false);
            }
            "list.down" if self.focus() == Focus::Dialog(Dialog::UpdateChoice) => {
                self.select_update_choice(true);
            }
            "confirm.no" if self.focus() == Focus::Dialog(Dialog::UpdateChoice) => {
                self.update_choice_no();
            }
            "confirm.yes" if self.focus() == Focus::Dialog(Dialog::Consent) => {
                self.consent_yes(now);
            }
            "list.up" if self.focus() == Focus::Dialog(Dialog::Consent) => {
                self.scroll_consent(-1);
            }
            "list.down" if self.focus() == Focus::Dialog(Dialog::Consent) => {
                self.scroll_consent(1);
            }
            "confirm.no" if self.focus() == Focus::Dialog(Dialog::Consent) => {
                self.consent_no();
            }
            "confirm.yes" if matches!(self.focus(), Focus::Dialog(Dialog::Quit { .. })) => {
                self.end(Exit::Quit);
            }
            "confirm.yes" if matches!(self.focus(), Focus::Dialog(Dialog::Restart { .. })) => {
                self.views.close_focus();
                self.start_again();
            }
            "confirm.yes" if matches!(self.focus(), Focus::Dialog(Dialog::Logout)) => {
                self.views.close_focus();
                self.commands.push(ModelCommand::Logout);
            }
            "agent.login" => self.open_login_view(None),
            "agent.logout" => {
                self.views.close_overlay();
                self.views.open_dialog(Dialog::Logout);
            }
            "agent.restart" => self.restart(),
            "confirm.no" if matches!(self.focus(), Focus::Dialog(_)) => {
                self.views.close_focus();
            }
            id if self.focus() == Focus::Composer && !self.in_child_view() => {
                self.run_composer(id, now);
            }
            _ => {}
        }
    }

    fn run_composer(&mut self, id: &str, now: Instant) {
        match id {
            "edit.char_left" => self.edit_composer(|d, _| d.char_left()),
            "edit.char_right" => self.edit_composer(|d, _| d.char_right()),
            "edit.word_left" => self.edit_composer(|d, _| d.word_left()),
            "edit.word_right" => self.edit_composer(|d, _| d.word_right()),
            "edit.line_start" => self.edit_composer(|d, _| d.line_start()),
            "edit.line_end" => self.edit_composer(|d, _| d.line_end()),
            "edit.up" => self.up(self.composer_text_width()),
            "edit.down" => self.down(self.composer_text_width()),
            "edit.delete_back" => self.delete_back(),
            "edit.delete_forward" => self.edit_composer(|d, _| d.delete_forward()),
            "edit.delete_forward_or_quit" => {
                if self.composer().is_empty() {
                    self.quit();
                } else {
                    self.edit_composer(|d, _| d.delete_forward());
                }
            }
            "edit.delete_word_back" => {
                let killed = self.edit_composer(|d, _| d.delete_word_back());
                self.kill(killed);
            }
            "edit.delete_word_forward" => {
                let killed = self.edit_composer(|d, _| d.delete_word_forward());
                self.kill(killed);
            }
            "edit.kill_line_end" => {
                let killed = self.edit_composer(|d, _| d.kill_line_end());
                self.kill(killed);
            }
            "edit.kill_line_start" => {
                let killed = self.edit_composer(|d, _| d.kill_line_start());
                self.kill(killed);
            }
            "edit.yank" => self.yank(),
            "edit.yank_cycle" => self.yank_cycle(),
            "edit.undo" => self.edit_composer(|d, _| d.undo()),
            "edit.redo" => self.edit_composer(|d, _| d.redo()),
            "prompt.newline" => self.edit_composer(|d, _| d.insert_newline()),
            "prompt.submit" if self.composer().shell_mode() => self.run_shell_draft(now),
            "prompt.send_now" if self.composer().shell_mode() => self.run_shell_draft(now),
            "prompt.submit" => {
                let continued = self.edit_composer(|d, _| d.continue_backslash());
                if !continued {
                    self.submit(now);
                }
            }
            "prompt.send_now" => self.send_now(now),
            "queue.pull_last" => self.pull_last(),
            "prompt.stash" => {
                if self.edit_composer(|d, _| d.stash()) == StashOutcome::Full {
                    self.say(STASH_FULL.to_owned());
                }
            }
            "prompt.history_search" => {
                self.search = Search::default();
                self.views.open_overlay(Overlay::HistorySearch);
            }
            "prompt.expand_paste" => {
                if !self.edit_composer(|d, _| d.expand_paste()) {
                    self.say("No pasted text at the cursor".to_owned());
                }
            }
            "prompt.accept_suggestion" => {
                if self.composer().is_empty()
                    && let Some(text) = self.suggestion()
                {
                    self.edit_composer(|d, _| d.replace_text(&text));
                    if let Some(session) = self.sessions.visible_mut() {
                        session.suggestions.clear();
                    }
                }
            }
            "prompt.editor" => {
                self.editor_request = Some(self.composer().entry_text());
                self.editor_is_viewer = false;
            }
            "prompt.paste_image" => self.clipboard_image_requested = true,
            _ => {}
        }
    }

    /// `prompt.submit`: send the draft as a prompt in an idle session, or add
    /// it to the queue of a busy or starting session. A client command runs its
    /// action instead. A draft that no session can take stays in the composer.
    fn submit(&mut self, now: Instant) {
        self.composer_mut().vim_reset();
        self.mention.active = None;
        if self.draft_is_blank() {
            return;
        }
        // A client command runs its action. Each chip counts as its chip text
        // in the argument, and `lott` reads no file for it.
        let entry_text = self.composer().entry_text();
        let commands = self.agent_commands();
        if let Slash::Client(action, argument) = commands::resolve(&entry_text, commands) {
            let argument = argument.to_owned();
            self.composer_mut().clear();
            self.run_with(action, &argument, now);
            return;
        }
        let Some(session) = self.visible() else {
            self.say(NO_SESSION.to_owned());
            return;
        };
        if matches!(self.connection, Connection::Failed(_)) || session.disconnected {
            self.say(DISCONNECTED.to_owned());
            return;
        }
        let id = session.id.clone();
        self.begin_submit(id, PendingDelivery::Submit);
    }

    /// `prompt.send_now`: send the draft (or the first queued prompt when the
    /// draft is empty) into the session.
    fn send_now(&mut self, now: Instant) {
        self.composer_mut().vim_reset();
        self.mention.active = None;
        let blank = self.draft_is_blank();
        let has_queued = self.visible().is_some_and(|s| !s.queue.is_empty());
        if blank && !has_queued {
            return;
        }
        let Some(session) = self.visible() else {
            self.say(NO_SESSION.to_owned());
            return;
        };
        if matches!(self.connection, Connection::Failed(_)) {
            self.say(DISCONNECTED.to_owned());
            return;
        }
        if session.is_starting() {
            if !blank {
                self.submit(now);
            } else if let Some(visible) = self.sessions.visible_mut() {
                visible.queue_paused = false;
            }
            return;
        }
        if session.activity() == Activity::Idle {
            if !blank {
                self.submit(now);
            } else {
                let id = session.id.clone();
                if let Some((content, draft)) =
                    self.sessions.visible_mut().and_then(|s| s.remove_queued(0))
                {
                    let text = submitted_text(&content, draft.as_ref());
                    self.send_prompt(id, content, text);
                }
            }
            return;
        }
        if self.abilities.steering {
            if session.sending.is_some() {
                self.say(WAIT_FOR_LAST_PROMPT.to_owned());
                return;
            }
            let id = session.id.clone();
            if !blank {
                self.begin_submit(id, PendingDelivery::Steer);
                return;
            }
            let Some((content, draft)) =
                self.sessions.visible_mut().and_then(|s| s.remove_queued(0))
            else {
                return;
            };
            self.prompt_ids += 1;
            let prompt = PromptId(self.prompt_ids);
            if let Some(visible) = self.sessions.visible_mut() {
                visible.queue_paused = false;
                visible.sending = Some(SendingPrompt {
                    prompt,
                    content: content.clone(),
                    draft,
                });
            }
            self.commands.push(ModelCommand::SendNow {
                session: id,
                prompt,
                content,
            });
        } else {
            if session.interrupting {
                self.say(WAITING_TO_STOP.to_owned());
                return;
            }
            let id = session.id.clone();
            if !blank {
                self.begin_submit(id, PendingDelivery::InterruptAndSend);
                return;
            }
            if let Some(visible) = self.sessions.visible_mut() {
                let id = visible.id.clone();
                visible.queue_paused = false;
                visible.send_on_end = true;
                visible.interrupt();
                self.commands.push(ModelCommand::Interrupt(id));
            }
        }
    }

    /// Take the active draft, resolve any mention chips via the host, and
    /// finish delivery according to `delivery`.
    fn begin_submit(&mut self, session: SessionId, delivery: PendingDelivery) {
        let run_dir = self.effective_run_dir();
        let taken = self.composer_mut().take_draft();
        // The shell chips of this moment belong to this prompt. A command that
        // ends while the mentions resolve belongs to the next prompt.
        let shell = self.take_shell_blocks(&session);
        let targets = attachments::mention_targets(&taken, &run_dir);
        if targets.is_empty() {
            let built = attachments::build_prompt_content(&taken, &[]);
            self.finish_submit(session, taken, built, delivery, shell);
        } else {
            self.pending_shell_blocks = shell;
            self.pending_delivery = delivery;
            self.pending_prompt = Some(Box::new(PendingPrompt {
                session,
                draft: taken,
                targets,
                embed: self.settings.attachments.embed,
                embed_max_bytes: self.settings.attachments.embed_max_bytes,
                can_embed: self.abilities.embedded_context,
            }));
        }
    }

    fn submit_target_mut(&mut self, session: &SessionId) -> Option<&mut Session> {
        if session.0.is_empty() {
            self.sessions.visible_mut()
        } else {
            self.sessions.get_mut(session)
        }
    }

    fn finish_submit(
        &mut self,
        session: SessionId,
        draft: Draft,
        mut built: attachments::BuiltPrompt,
        delivery: PendingDelivery,
        shell: Vec<ContentBlock>,
    ) {
        // The output of the ended `!` commands comes before the other blocks.
        let mut blocks = shell;
        blocks.append(&mut built.blocks);
        built.blocks = blocks;
        if let Some(message) = attachments::missing_files_message(&built.missing_files) {
            self.say(message);
        } else if built.invisible_removed > 0 {
            let noun = if built.invisible_removed == 1 {
                "character"
            } else {
                "characters"
            };
            self.say(format!(
                "Removed {} invisible {noun}",
                built.invisible_removed
            ));
        }
        self.add_history(&built.history_text);
        if let Some(visible) = self.sessions.visible_mut() {
            visible.suggestions.clear();
        }
        let disconnected = matches!(self.connection, Connection::Failed(_));
        let Some((id, starting, idle, sending_busy)) =
            self.submit_target_mut(&session).map(|target| {
                (
                    target.id.clone(),
                    target.is_starting() || target.is_loading(),
                    target.activity() == Activity::Idle,
                    target.sending.is_some(),
                )
            })
        else {
            return;
        };
        match delivery {
            PendingDelivery::Submit => {
                if starting || !idle || disconnected {
                    let mut queued = 0;
                    if let Some(target) = self.submit_target_mut(&session) {
                        target.enqueue_back(built.blocks, Some(draft));
                        if disconnected {
                            target.queue_paused = true;
                        }
                        queued = target.queue.len();
                    }
                    if self.screen_reader() && queued > 0 {
                        self.say(format!("Queued. {queued} in the queue."));
                    }
                } else {
                    self.send_prompt(id, built.blocks, built.history_text);
                    self.note_typed_prompt();
                }
            }
            PendingDelivery::Steer => {
                if starting || disconnected {
                    if let Some(target) = self.submit_target_mut(&session) {
                        target.enqueue_back(built.blocks, Some(draft));
                        if disconnected {
                            target.queue_paused = true;
                        }
                    }
                } else if idle {
                    self.send_prompt(id, built.blocks, built.history_text);
                    self.note_typed_prompt();
                } else if sending_busy || !self.abilities.steering {
                    if let Some(target) = self.submit_target_mut(&session) {
                        target.enqueue_front(built.blocks, Some(draft));
                    }
                } else {
                    self.prompt_ids += 1;
                    let prompt = PromptId(self.prompt_ids);
                    if let Some(target) = self.submit_target_mut(&session) {
                        target.queue_paused = false;
                        target.sending = Some(SendingPrompt {
                            prompt,
                            content: built.blocks.clone(),
                            draft: Some(draft),
                        });
                    }
                    self.commands.push(ModelCommand::SendNow {
                        session: id,
                        prompt,
                        content: built.blocks,
                    });
                }
            }
            PendingDelivery::InterruptAndSend => {
                if starting || disconnected {
                    if let Some(target) = self.submit_target_mut(&session) {
                        target.enqueue_back(built.blocks, Some(draft));
                        if disconnected {
                            target.queue_paused = true;
                        }
                    }
                } else if idle {
                    self.send_prompt(id, built.blocks, built.history_text);
                    self.note_typed_prompt();
                } else if let Some(target) = self.submit_target_mut(&session) {
                    target.enqueue_front(built.blocks, Some(draft));
                    target.queue_paused = false;
                    target.send_on_end = true;
                    target.interrupt();
                    self.commands.push(ModelCommand::Interrupt(id));
                }
            }
        }
    }

    /// Whether the draft has only white space and no attachment.
    fn draft_is_blank(&self) -> bool {
        let draft = self.composer();
        let attachment = draft
            .chips()
            .iter()
            .any(|chip| matches!(chip.kind, ChipKind::Mention { .. } | ChipKind::Image { .. }));
        !attachment && draft.entry_text().trim().is_empty()
    }

    /// Send `content` as the prompt of `session`. The activity becomes `running`
    /// at once, so that a second prompt waits.
    fn send_prompt(&mut self, session: SessionId, content: PromptContent, submitted_text: String) {
        self.prompt_ids += 1;
        if let Some(target) = self.sessions.get_mut(&session) {
            target.queue_paused = false;
        }
        let prompt = PromptId(self.prompt_ids);
        // The timeline keeps the chips of the prompt, not the file text or the image bytes.
        let echo = model::timeline_prompt_content(content.clone());
        self.commands.push(ModelCommand::Prompt {
            session: session.clone(),
            prompt,
            content,
        });
        let clock = self.clock();
        self.sessions.apply(
            SessionEvent::Update {
                session: session.clone(),
                time: Some(self.wall.unwrap_or_else(SystemTime::now)),
                update: SessionUpdate::PromptSent {
                    prompt,
                    content: echo,
                },
            },
            clock,
            &self.settings.transcript,
        );
        self.sessions.apply(
            SessionEvent::Update {
                session,
                time: Some(SystemTime::now()),
                update: SessionUpdate::State(StateReport {
                    state: ReportedState::Running,
                    stop_reason: None,
                    background: None,
                }),
            },
            clock,
            &self.settings.transcript,
        );
        self.submitted = Some(submitted_text);
    }

    /// Send the first queued prompt of a session that just became ready and is
    /// idle, unless its queue is paused.
    fn drain_ready_queue(&mut self, id: SessionId) {
        if matches!(self.connection, Connection::Failed(_)) || self.is_login_in_progress() {
            return;
        }
        let next = self.sessions.get_mut(&id).and_then(|session| {
            if session.is_starting()
                || session.is_loading()
                || session.activity() != Activity::Idle
                || session.queue_paused
                || session.sending.is_some()
            {
                return None;
            }
            session.remove_queued(0)
        });
        if let Some((content, draft)) = next {
            let text = submitted_text(&content, draft.as_ref());
            self.send_prompt(id, content, text);
        }
    }

    /// After a live turn ends: send the next queued prompt on a normal end or
    /// after a send-now interrupt, and pause a non-empty queue on each other end.
    /// If a steering reply is still pending, defer this decision until it arrives.
    fn after_turn_end(&mut self, id: SessionId, stop_reason: Option<StopReason>) {
        self.index_session(&id);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let send_on_end = std::mem::take(&mut session.send_on_end);
        if session.sending.is_some() {
            session.deferred_turn_end = Some(DeferredTurnEnd {
                stop_reason,
                send_on_end,
            });
            return;
        }
        self.finish_turn_end(id, stop_reason, send_on_end);
    }

    /// After a pending steering reply resolves while the session is already
    /// idle, apply any deferred turn-end queue action.
    fn after_steering_reply(&mut self, id: SessionId) {
        let deferred = self.sessions.get_mut(&id).and_then(|session| {
            if session.sending.is_some() || session.reported != ReportedState::Idle {
                return None;
            }
            session.deferred_turn_end.take()
        });
        if let Some(deferred) = deferred {
            self.finish_turn_end(id, deferred.stop_reason, deferred.send_on_end);
        }
    }

    fn finish_turn_end(
        &mut self,
        id: SessionId,
        stop_reason: Option<StopReason>,
        send_on_end: bool,
    ) {
        let disconnected = matches!(self.connection, Connection::Failed(_));
        // The queue stays as it is while a login is in progress.
        let login = self.is_login_in_progress();
        let next = self.sessions.get_mut(&id).and_then(|session| {
            let normal = matches!(stop_reason, None | Some(StopReason::EndTurn));
            if send_on_end || (normal && !session.queue_paused) {
                if disconnected || login {
                    return None;
                }
                session.remove_queued(0)
            } else {
                if !normal && !session.queue.is_empty() {
                    session.queue_paused = true;
                }
                None
            }
        });
        if let Some((content, draft)) = next {
            let text = submitted_text(&content, draft.as_ref());
            self.send_prompt(id, content, text);
        }
    }

    /// `queue.pull_last`: move the last queued prompt of the visible session to
    /// the draft when the draft is empty.
    fn pull_last(&mut self) {
        let Some(last) = self
            .visible()
            .and_then(|session| session.queue.len().checked_sub(1))
        else {
            return;
        };
        self.pull_queued(last);
    }

    /// Move the queued prompt at `index` of the visible session to the draft.
    /// Return `true` when the prompt moved.
    fn pull_queued(&mut self, index: usize) -> bool {
        let Some(len) = self.visible().map(|session| session.queue.len()) else {
            return false;
        };
        if index >= len {
            return false;
        }
        if !self.composer().is_empty() {
            self.say(CLEAR_DRAFT_FIRST.to_owned());
            return false;
        }
        let Some((content, saved)) = self
            .sessions
            .visible_mut()
            .and_then(|session| session.remove_queued(index))
        else {
            return false;
        };
        if let Some(draft) = saved {
            self.edit_composer(|current, _| current.load_draft(draft));
        } else {
            let text: String = content
                .into_iter()
                .filter_map(|block| match block {
                    ContentBlock::Text(text) => Some(text),
                    _ => None,
                })
                .collect();
            self.edit_composer(|current, _| current.replace_text(&text));
        }
        true
    }

    /// The text of the background row of the live area. `None`: no row.
    /// The row counts the work of the last state report by type: terminals,
    /// tool calls, subagents and other work. A type with no work does not show.
    pub fn background_row(&self) -> Option<String> {
        let work = self.on_screen()?.background.as_ref()?;
        let mut counts = [0usize; 4];
        for item in work {
            let index = match item {
                model::BackgroundWork::Terminal(_) => 0,
                model::BackgroundWork::ToolCall(_) => 1,
                model::BackgroundWork::Subagent(_) => 2,
                model::BackgroundWork::Other(_) => 3,
            };
            counts[index] += 1;
        }
        let words = [
            ("terminal", "terminals"),
            ("tool call", "tool calls"),
            ("subagent", "subagents"),
            ("other", "other"),
        ];
        let parts: Vec<String> = counts
            .into_iter()
            .zip(words)
            .filter(|(count, _)| *count > 0)
            .map(|(count, (one, many))| format!("{count} {}", if count == 1 { one } else { many }))
            .collect();
        (!parts.is_empty()).then(|| format!("Background: {}", parts.join(", ")))
    }

    /// The rows of the queue in the live area of the visible session: the
    /// sending row, the row `Queue paused`, one row for each of the first 3
    /// queued prompts, and `+<N> more`.
    pub fn queue_rows(&self) -> Vec<LiveRow> {
        if self.in_child_view() {
            return Vec::new();
        }
        let Some(session) = self.visible() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        if let Some(sending) = session.sending_content() {
            rows.push(LiveRow {
                kind: LiveRowKind::Sending,
                text: turn::prompt_preview(sending),
                fact: Some("sending".to_owned()),
            });
        }
        if session.queue_paused && !session.queue.is_empty() {
            let fact = self
                .keymap
                .hint(Context::Composer, "prompt.send_now", "send", |_| false)
                .map(|hint| hint.to_string());
            rows.push(LiveRow {
                kind: LiveRowKind::Paused,
                text: "Queue paused".to_owned(),
                fact,
            });
        }
        let last = session.queue.len().min(3).saturating_sub(1);
        let edit = self
            .keymap
            .hint(Context::Composer, "queue.pull_last", "edit", |_| false);
        for (index, prompt) in session.queue.iter().take(3).enumerate() {
            let fact = match &edit {
                // The last queued prompt is the one that `queue.pull_last` takes.
                Some(hint) if index == last && session.queue.len() <= 3 => {
                    format!("queued {} {hint}", self.dot())
                }
                _ => "queued".to_owned(),
            };
            rows.push(LiveRow {
                kind: LiveRowKind::Queued,
                text: turn::prompt_preview(prompt),
                fact: Some(fact),
            });
        }
        if session.queue.len() > 3 {
            rows.push(LiveRow {
                kind: LiveRowKind::More,
                text: format!("+{} more", session.queue.len() - 3),
                fact: None,
            });
        }
        rows
    }

    /// The middle dot of a fact: `·`, ASCII `-`.
    fn dot(&self) -> &'static str {
        if self.settings.ui.ascii { "-" } else { "·" }
    }

    /// The footer hint of `prompt.send_now` while the visible session is busy.
    pub fn send_now_hint(&self) -> Option<Hint> {
        let session = self.visible().filter(|session| !session.is_starting())?;
        if session.activity() == Activity::Idle {
            return None;
        }
        let effect = if self.protocol_version() == Some(2) {
            "send now"
        } else if self.abilities.steering {
            "steer"
        } else {
            "interrupt and send"
        };
        self.keymap
            .hint(Context::Composer, "prompt.send_now", effect, |_| false)
    }

    /// The protocol version that the handshake selected. `None`: no
    /// handshake yet.
    pub fn protocol_version(&self) -> Option<u8> {
        self.handshake.as_ref().map(|handshake| handshake.protocol)
    }

    /// The rows of the queue overlay for the current filter.
    fn queue_overlay_rows(&self) -> Vec<QueueRow> {
        let Some(session) = self.visible() else {
            return Vec::new();
        };
        let filter = self.queue_overlay.filter.to_lowercase();
        session
            .queue
            .iter()
            .enumerate()
            .map(|(index, content)| QueueRow {
                index,
                text: format!("Queued {}: {}", index + 1, turn::prompt_preview(content)),
            })
            .filter(|row| filter.is_empty() || row.text.to_lowercase().contains(&filter))
            .collect()
    }

    /// The queue overlay, while it is open.
    pub fn queue_view(&self) -> Option<QueueView> {
        (self.views.overlay() == Some(Overlay::Queue)).then(|| {
            let rows = self.queue_overlay_rows();
            let empty = self
                .visible()
                .is_none_or(|session| session.queue.is_empty());
            QueueView {
                filter: self.queue_overlay.filter.clone(),
                selected: self
                    .queue_overlay
                    .selected
                    .min(rows.len().saturating_sub(1)),
                rows,
                empty,
            }
        })
    }

    fn run_queue_overlay(&mut self, id: &str) {
        let rows = self.queue_overlay_rows();
        let last = rows.len().saturating_sub(1);
        let selected = self.queue_overlay.selected.min(last);
        match id {
            "list.up" => self.queue_overlay.selected = selected.saturating_sub(1),
            "list.down" => self.queue_overlay.selected = (selected + 1).min(last),
            "list.page_up" => {
                self.queue_overlay.selected = selected.saturating_sub(commands::PAGE);
            }
            "list.page_down" => {
                self.queue_overlay.selected = (selected + commands::PAGE).min(last);
            }
            "list.first" => self.queue_overlay.selected = 0,
            "list.last" => self.queue_overlay.selected = last,
            "list.cancel" => {
                self.views.close_focus();
            }
            "list.accept" => {
                let Some(row) = rows.get(selected) else {
                    return;
                };
                if self.pull_queued(row.index) {
                    self.views.close_focus();
                }
            }
            "queue.remove" => {
                let Some(row) = rows.get(selected) else {
                    return;
                };
                let target = row.index;
                if let Some(visible) = self.sessions.visible_mut() {
                    visible.remove_queued(target);
                }
                let remaining = self.queue_overlay_rows().len();
                self.queue_overlay.selected = selected.min(remaining.saturating_sub(1));
            }
            "queue.move_up" => {
                let Some(row) = rows.get(selected) else {
                    return;
                };
                let target = row.index;
                if target == 0 {
                    return;
                }
                let moved = target - 1;
                if let Some(visible) = self.sessions.visible_mut() {
                    visible.swap_queued(target, moved);
                }
                let updated = self.queue_overlay_rows();
                if let Some(pos) = updated.iter().position(|r| r.index == moved) {
                    self.queue_overlay.selected = pos;
                }
            }
            "queue.move_down" => {
                let Some(row) = rows.get(selected) else {
                    return;
                };
                let target = row.index;
                let len = self.visible().map_or(0, |s| s.queue.len());
                if target + 1 >= len {
                    return;
                }
                let moved = target + 1;
                if let Some(visible) = self.sessions.visible_mut() {
                    visible.swap_queued(target, moved);
                }
                let updated = self.queue_overlay_rows();
                if let Some(pos) = updated.iter().position(|r| r.index == moved) {
                    self.queue_overlay.selected = pos;
                }
            }
            _ => {}
        }
    }

    /// `app.interrupt`: do the first step of the interrupt table that
    /// applies. The steps of the child view, the shell mode and the `!`
    /// command belong to later tasks.
    fn interrupt(&mut self) {
        if self.views.close_focus() {
            return;
        }
        if self.composer().shell_mode() {
            self.composer_mut().set_shell_mode(false);
            return;
        }
        if let Some(id) = self.visible().and_then(|s| s.running_shell()).map(|c| c.id) {
            self.interrupt_shell(id);
            return;
        }
        self.interrupt_turn();
    }

    /// Interrupt the turn of the visible session.
    pub(crate) fn interrupt_turn(&mut self) {
        let Some(session) = self.visible() else {
            return;
        };
        if session.is_starting() || session.activity() == Activity::Idle {
            return;
        }
        if session.interrupting {
            self.say(WAITING_TO_STOP.to_owned());
            return;
        }
        let id = session.id.clone();
        if let Some(visible) = self.sessions.visible_mut() {
            visible.interrupt();
        }
        self.commands.push(ModelCommand::Interrupt(id));
    }

    /// Count a message that `lott` ignored in the note of the session that the
    /// message names, or else of the visible session.
    fn note_ignored(&mut self, session: Option<&SessionId>) {
        let label = match self.keymap.first_key("app.protocol_log") {
            Some(key) => format!("{} log", key.label()),
            None => "/log".to_owned(),
        };
        let ascii = self.settings.ui.ascii;
        let named = session.is_some_and(|id| self.sessions.get(id).is_some());
        let target = match session {
            Some(id) if named => self.sessions.get_mut(id),
            _ => self.sessions.visible_mut(),
        };
        if let Some(target) = target {
            target.note_ignored(&label, ascii);
        }
    }

    /// The status row of the visible session at `now`: the text after the
    /// spinner, and whether the spinner shows. `None`: no row.
    pub fn status_row(&self, now: Instant) -> Option<StatusRow> {
        let session = self.on_screen().filter(|session| !session.is_starting())?;
        let elapsed = turn::format_elapsed(session.elapsed(now).unwrap_or_default());
        let options = if self.settings.ui.ascii {
            safety::DisplayOptions::ascii()
        } else {
            safety::DisplayOptions::unicode()
        };
        let act = session.act(options);
        let dot = if self.settings.ui.ascii {
            " - "
        } else {
            " · "
        };
        let (spinner, text) = if session.interrupting {
            (false, format!("{act}{dot}{elapsed}"))
        } else {
            match session.activity() {
                Activity::Idle => return None,
                Activity::RequiresAction => (false, format!("{act}{dot}{elapsed}")),
                Activity::Unknown => (false, "State unknown".to_owned()),
                activity => {
                    let name = match (&session.reported, activity) {
                        (ReportedState::Other(name), _) => format!(" ({})", safe_text(name)),
                        _ => String::new(),
                    };
                    (true, format!("{act}{name}{dot}{elapsed}"))
                }
            }
        };
        Some(StatusRow { spinner, text })
    }

    /// The labels of the rule of the composer, from the left: `shell` in
    /// shell mode, the vim mode label, then `stash`.
    pub fn border_labels(&self) -> Vec<String> {
        let mut labels = Vec::new();
        if self.composer().shell_mode() {
            labels.push("shell".to_owned());
        }
        labels.extend(vim_keys::label(self));
        if self.composer().has_stash() {
            labels.push("stash".to_owned());
        }
        labels
    }

    /// Whether a typed `!` starts shell mode or shows a footer message: the
    /// setting is on and the draft is empty and not yet in shell mode.
    fn starts_shell_mode(&self) -> bool {
        self.settings.shell.enabled
            && !self.in_child_view()
            && !self.composer().shell_mode()
            && self.composer().is_empty()
    }

    fn start_shell_mode(&mut self) {
        if self.visible().is_none() {
            self.show_message(NO_SESSION.to_owned());
            return;
        }
        self.composer_mut().set_shell_mode(true);
        if let Some(session) = self.sessions.visible_mut() {
            session.suggestions.clear();
        }
    }

    /// `edit.delete_back`: in an empty shell draft it ends shell mode. At
    /// the start of a draft that is not in shell mode it removes the newest
    /// shell chip.
    fn delete_back(&mut self) {
        let draft = self.composer();
        if draft.shell_mode() && draft.is_empty() {
            self.composer_mut().set_shell_mode(false);
            return;
        }
        if !draft.shell_mode()
            && draft.cursor() == 0
            && let Some(session) = self.sessions.visible_mut()
            && session.shell_chips.pop().is_some()
        {
            return;
        }
        self.edit_composer(|d, _| d.delete_back());
    }

    /// `prompt.submit` and `prompt.send_now` in shell mode: run the draft as
    /// a command of the visible session.
    fn run_shell_draft(&mut self, now: Instant) {
        self.composer_mut().vim_reset();
        let command = self.composer().entry_text();
        if command.trim().is_empty() {
            return;
        }
        let Some(session) = self.visible() else {
            self.show_message(NO_SESSION.to_owned());
            return;
        };
        if session.running_shell().is_some() {
            self.show_message(COMMAND_RUNS.to_owned());
            return;
        }
        self.add_history_of_kind(composer::KIND_SHELL, &command);
        self.composer_mut().clear();
        self.shell_ids += 1;
        let id = self.shell_ids;
        let directory = self.effective_run_dir();
        if let Some(session) = self.sessions.visible_mut() {
            session
                .timeline
                .push(model::Item::ShellCommand(ShellCommand::new(
                    id,
                    command.clone(),
                    now,
                )));
        }
        self.shell_requests.push(ShellRequest::Start {
            id,
            command,
            directory,
        });
    }

    /// Send `SIGINT` to the command. A second request within the kill time
    /// sends `SIGKILL` at once.
    fn interrupt_shell(&mut self, id: u64) {
        if self.shell_kills.remove(&id).is_some() {
            self.shell_requests.push(ShellRequest::Kill(id));
        } else {
            self.shell_requests.push(ShellRequest::Interrupt(id));
            self.shell_kills
                .insert(id, self.clock() + shell::SHELL_KILL_TIME);
        }
    }

    /// Send `SIGKILL` to each command whose time after the `SIGINT` is over.
    fn kill_late_commands(&mut self, now: Instant) {
        let late: Vec<u64> = self
            .shell_kills
            .iter()
            .filter(|(_, at)| now >= **at)
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            self.shell_kills.remove(&id);
            self.shell_requests.push(ShellRequest::Kill(id));
        }
    }

    /// Send `SIGKILL` to each command that runs in a session that closes, or
    /// in one of its child sessions.
    fn kill_session_commands(&mut self, id: &SessionId) {
        let mut ids: Vec<&SessionId> = vec![id];
        ids.extend(self.sessions.children(id).map(|child| &child.id));
        let running: Vec<u64> = ids
            .into_iter()
            .filter_map(|id| self.sessions.get(id))
            .filter_map(Session::running_shell)
            .map(|command| command.id)
            .collect();
        for id in running {
            self.shell_kills.remove(&id);
            self.shell_requests.push(ShellRequest::Kill(id));
        }
    }

    /// Apply the news of a command to its item and, at its end, add its chip.
    fn apply_shell(&mut self, event: ShellEvent) {
        let id = match &event {
            ShellEvent::Output { id, .. }
            | ShellEvent::Ended { id, .. }
            | ShellEvent::NotStarted { id, .. } => *id,
        };
        let attach = self.settings.shell.attach_output;
        for session in self.sessions.all_mut() {
            let Some(command) = session.shell_command_mut(id) else {
                continue;
            };
            // News after the end of a command has no effect.
            if !command.running() {
                return;
            }
            match event {
                ShellEvent::Output { bytes, .. } => command.output.push(&bytes),
                ShellEvent::Ended { exit, duration, .. } => {
                    command.output.finish();
                    command.duration = Some(duration);
                    command.state = match exit {
                        ShellExit::Code(code) => ShellState::Exited(code),
                        ShellExit::Signal(name) => ShellState::Signaled(name),
                    };
                    self.shell_kills.remove(&id);
                    if attach {
                        session.shell_chips.push(id);
                    }
                }
                ShellEvent::NotStarted { error, .. } => {
                    command.state = ShellState::NotStarted(safe_text(&error));
                    self.shell_kills.remove(&id);
                }
            }
            return;
        }
    }

    /// The `text` blocks of the shell chips of `session`. The chips go.
    fn take_shell_blocks(&mut self, session: &SessionId) -> Vec<ContentBlock> {
        // Each command keeps at most `shell.attach_max_chars` characters. The
        // output of all the commands of one prompt has at most
        // `MAX_ATTACHED_CHARS` characters. The newest commands come first.
        let each = self
            .settings
            .shell
            .attach_max_chars
            .min(shell::MAX_ATTACHED_CHARS);
        let mut left = shell::MAX_ATTACHED_CHARS;
        // A starting session has an empty ID, and it is the visible session.
        let Some(session) = self.submit_target_mut(session) else {
            return Vec::new();
        };
        let mut blocks: Vec<ContentBlock> = std::mem::take(&mut session.shell_chips)
            .into_iter()
            .rev()
            .filter_map(|id| session.shell_command(id))
            .map(|command| {
                let size = command.output.plain_text().chars().count() as u64;
                let share = each.min(size).min(left);
                left -= share;
                ContentBlock::Text(command.prompt_text(share))
            })
            .collect();
        blocks.reverse();
        blocks
    }

    /// The shell chips of the visible session, the oldest first, as
    /// `[Shell: <command>]`. A command line of more than 30 characters shows
    /// as its first 30 characters and an ellipsis.
    pub fn shell_chips(&self) -> Vec<String> {
        let Some(session) = self.visible() else {
            return Vec::new();
        };
        let ellipsis = if self.settings.ui.ascii {
            "..."
        } else {
            "\u{2026}"
        };
        session
            .shell_chips
            .iter()
            .filter_map(|id| session.shell_command(*id))
            .map(|command| {
                let line = safe_text(command.first_line());
                let text = if line.chars().count() > 30 {
                    format!("{}{ellipsis}", line.chars().take(30).collect::<String>())
                } else {
                    line
                };
                format!("[Shell: {text}]")
            })
            .collect()
    }

    /// Take the requests for the host about `!` commands.
    pub fn take_shell_requests(&mut self) -> Vec<ShellRequest> {
        std::mem::take(&mut self.shell_requests)
    }

    fn kill(&mut self, killed: Option<Fragment>) {
        if let Some(killed) = killed {
            self.kill_ring.push(killed);
        }
    }

    fn yank(&mut self) {
        let Some(entry) = self.kill_ring.get(0).cloned() else {
            self.edit_composer(|d, _| d.break_run());
            return;
        };
        let (start, end) = self.edit_composer(|d, _| d.insert_fragment(&entry));
        self.yank = Some(Yank {
            index: 0,
            start,
            end,
        });
    }

    fn yank_cycle(&mut self) {
        let Some(previous) = self.previous_yank else {
            self.edit_composer(|d, _| d.break_run());
            return;
        };
        let index = (previous.index + 1) % self.kill_ring.len().max(1);
        let Some(entry) = self.kill_ring.get(index).cloned() else {
            return;
        };
        let (start, end) = self
            .edit_composer(|d, _| d.replace_with_fragment(previous.start, previous.end, &entry));
        self.yank = Some(Yank { index, start, end });
    }

    /// The step of `edit.up`: a cursor action, or on the first visual row a
    /// step in the history.
    fn up(&mut self, width: usize) {
        if self.composer().layout(width).cursor_row > 0 {
            self.edit_composer(|d, width| d.move_up(width));
            return;
        }
        let history = std::mem::take(&mut self.history);
        let shell = self.composer().shell_mode();
        self.edit_composer(|d, width| {
            let entries = if shell {
                history.shells()
            } else {
                history.prompts()
            };
            d.history_up(&entries, width);
        });
        self.history = history;
    }

    fn down(&mut self, width: usize) {
        let layout = self.composer().layout(width);
        if layout.cursor_row + 1 < layout.rows.len() {
            self.edit_composer(|d, width| d.move_down(width));
            return;
        }
        let history = std::mem::take(&mut self.history);
        let shell = self.composer().shell_mode();
        self.edit_composer(|d, _| {
            let entries = if shell {
                history.shells()
            } else {
                history.prompts()
            };
            d.history_down(&entries);
        });
        self.history = history;
    }

    fn run_history_search(&mut self, id: &str) {
        let rows = self.search_entries().len();
        let page = 10;
        match id {
            "list.up" => self.search.selected = self.search.selected.saturating_sub(1),
            "list.down" => {
                self.search.selected = (self.search.selected + 1).min(rows.saturating_sub(1))
            }
            "list.page_up" => self.search.selected = self.search.selected.saturating_sub(page),
            "list.page_down" => {
                self.search.selected = (self.search.selected + page).min(rows.saturating_sub(1));
            }
            "list.first" => self.search.selected = 0,
            "list.last" => self.search.selected = rows.saturating_sub(1),
            "list.cancel" => {
                self.close_overlay();
            }
            "list.accept" => {
                let Some(text) = self.search_entries().into_iter().nth(self.search.selected) else {
                    return;
                };
                if self.edit_composer(|d, _| d.use_history_entry(&text)) {
                    self.close_overlay();
                } else {
                    self.say(STASH_FULL.to_owned());
                }
            }
            _ => {}
        }
    }

    /// The texts of the entries that match the query, the newest first.
    fn search_entries(&self) -> Vec<String> {
        let query = self.search.query.to_lowercase();
        let entries = if self.composer().shell_mode() {
            self.history.shells()
        } else {
            self.history.prompts()
        };
        entries
            .into_iter()
            .filter(|text| text.to_lowercase().contains(&query))
            .map(str::to_owned)
            .collect()
    }

    /// The rows of the history search, while its overlay is open.
    pub fn history_search(&self) -> Option<HistorySearchView> {
        (self.views.overlay() == Some(Overlay::HistorySearch)).then(|| {
            let entries = self.search_entries();
            HistorySearchView {
                query: self.search.query.clone(),
                selected: self.search.selected.min(entries.len().saturating_sub(1)),
                entries,
            }
        })
    }

    /// Whether the history has an entry of the kind `prompt`.
    pub fn has_prompt_history(&self) -> bool {
        !self.history.prompts().is_empty()
    }

    /// The history.
    pub fn history(&self) -> &History {
        &self.history
    }

    /// Replace the history with `entries`, the oldest first, as read from
    /// the history file. Only the newest `composer.history_size` entries stay.
    pub fn load_history(&mut self, entries: Vec<HistoryEntry>) {
        let limit = usize::try_from(self.settings.composer.history_size).unwrap_or(0);
        self.history = History::from_entries(limit, entries);
    }

    /// Add a prompt to the history, with the working directory and the time
    /// of now. The submit path calls it for each draft that it takes.
    /// Return whether the history took the entry.
    pub fn add_history(&mut self, text: &str) -> bool {
        self.add_history_of_kind(composer::KIND_PROMPT, text)
    }

    fn add_history_of_kind(&mut self, kind: &str, text: &str) -> bool {
        let cwd = self
            .visible()
            .and_then(|session| session.cwd.clone())
            .or_else(|| std::env::current_dir().ok())
            .map(|path| safe_text(&path.to_string_lossy()))
            .unwrap_or_default();
        let entry = if kind == composer::KIND_SHELL {
            HistoryEntry::shell(text, &cwd, SystemTime::now())
        } else {
            HistoryEntry::prompt(text, &cwd, SystemTime::now())
        };
        let added = self.history.add(entry);
        self.history_dirty |= added;
        added
    }

    /// Whether the history changed since the last call. The loop then writes
    /// the history file.
    pub fn take_history_dirty(&mut self) -> bool {
        std::mem::take(&mut self.history_dirty)
    }

    /// The footer message of the last action, such as `Stash is full`.
    pub fn footer_message(&self) -> Option<&str> {
        self.footer_message.as_deref()
    }

    /// The prompt suggestion that the composer shows: the text of the first
    /// usable suggestion of the visible session.
    pub fn suggestion(&self) -> Option<String> {
        if self.composer().shell_mode() {
            return None;
        }
        // The placeholder shows a suggestion only while the agent is connected.
        if !matches!(self.connection, Connection::Connected { .. }) {
            return None;
        }
        self.visible()?
            .suggestions
            .iter()
            .find_map(usable_suggestion)
    }

    /// Insert a chip at the cursor of the active draft, as one edit group.
    /// The attachments of `prompt-attachments` use it.
    pub fn insert_chip(&mut self, chip: composer::Chip) {
        self.edit_composer(|draft, _| draft.insert_chip(chip));
    }

    /// Take the draft that waits for the external editor.
    pub fn take_editor_request(&mut self) -> Option<String> {
        self.editor_request.take()
    }

    fn editor_done(&mut self, outcome: EditorOutcome) {
        if !matches!(outcome, EditorOutcome::Saved(_)) {
            self.editor_is_viewer = false;
        }
        let message = match outcome {
            EditorOutcome::NoEditor => "Set VISUAL or EDITOR".to_owned(),
            EditorOutcome::CouldNotStart(error) => {
                format!("Could not start the editor: {}", safe_text(&error))
            }
            EditorOutcome::Exited(status) => format!("Editor exited with status {status}"),
            EditorOutcome::Signal(name) => {
                format!("Editor stopped by signal {}", safe_text(&name))
            }
            EditorOutcome::Saved(_) if std::mem::take(&mut self.editor_is_viewer) => return,
            EditorOutcome::Saved(bytes) => {
                match String::from_utf8(bytes) {
                    Ok(content) => self.edit_composer(|d, _| d.apply_editor_text(&content)),
                    Err(_) => self.say("The file is not UTF-8 text".to_owned()),
                }
                return;
            }
        };
        self.say(message);
    }

    /// The columns of the text of the composer: 4 before it and 4 after it.
    fn composer_text_width(&self) -> usize {
        usize::from(self.screen.columns.saturating_sub(8)).max(1)
    }

    fn composer_visible_rows(&self) -> usize {
        composer::row_limit(self.settings.composer.max_rows, self.screen.rows)
    }

    fn edit_composer<R>(&mut self, edit: impl FnOnce(&mut Draft, usize) -> R) -> R {
        let width = self.composer_text_width();
        let visible_rows = self.composer_visible_rows();
        let now = self.now;
        // The vim mode is off in the screen reader mode.
        let vim = self.settings.composer.vim && !self.screen_reader();
        let draft = self.composer_mut();
        if let Some(now) = now {
            draft.set_time(now);
        }
        let result = edit(draft, width);
        if vim {
            // An action from outside the vim mode keeps the vim cursor rules.
            draft.vim_settle();
        }
        draft.keep_cursor_in_view(width, visible_rows);
        result
    }

    fn keep_composer_cursor_in_view(&mut self) {
        let width = self.composer_text_width();
        let visible_rows = self.composer_visible_rows();
        self.composer_mut().keep_cursor_in_view(width, visible_rows);
    }

    fn composer_mut(&mut self) -> &mut Draft {
        if let Some(session) = self.sessions.visible_mut() {
            &mut session.draft
        } else {
            &mut self.draft
        }
    }

    /// Do the first step of the cancel table that applies. Only the last
    /// step, the quit hint, arms the second `Ctrl+C`.
    fn cancel_or_quit(&mut self, armed: Option<Instant>, now: Instant) {
        if armed.is_some_and(|armed| now.saturating_duration_since(armed) < SECOND_CTRL_C) {
            self.quit();
            return;
        }
        if self.views.overlay() == Some(Overlay::AgentPicker) {
            self.quit_armed = Some(now);
            return;
        }
        if self.focus() == Focus::Overlay(Overlay::Login) {
            self.cancel_login_view();
            return;
        }
        if self.focus() == Focus::Dialog(Dialog::LoginCommand) {
            self.views.close_focus();
            self.login.confirm = None;
            self.views.open_overlay(Overlay::Login);
            return;
        }
        if self.views.close_focus() {
            if self.picker_active && !self.agent_started && self.views.overlay().is_none() {
                self.views.open_overlay(Overlay::AgentPicker);
            }
            return;
        }
        if let Some(id) = self.visible().and_then(|s| s.running_shell()).map(|c| c.id) {
            self.interrupt_shell(id);
            return;
        }
        let shell = self.composer().shell_mode();
        if self.composer().is_empty() && !shell {
            let busy = self
                .visible()
                .is_some_and(|s| !s.is_starting() && s.activity() != Activity::Idle);
            if busy {
                self.interrupt_turn();
            } else {
                self.quit_armed = Some(now);
            }
        } else if shell {
            let text = self.composer().entry_text();
            self.add_history_of_kind(composer::KIND_SHELL, &text);
            self.composer_mut().clear();
            self.composer_mut().vim_reset();
        } else {
            let (text, _) = composer::remove_invisible(&self.composer().entry_text());
            self.add_history(&text);
            self.composer_mut().clear();
            self.composer_mut().vim_reset();
        }
    }

    /// Quit, or ask first when a live session still works.
    fn quit(&mut self) {
        let working = self.sessions.live().filter(|s| works(s)).count();
        if working == 0 {
            self.end(Exit::Quit);
        } else {
            // The overlay closes, so that the confirmation has the focus.
            self.views.close_overlay();
            self.views.open_dialog(Dialog::Quit { working });
        }
    }

    fn end(&mut self, exit: Exit) {
        // The first cause of the end stays.
        self.exit = self.exit.or(Some(exit));
    }

    /// The cause of the end, after an event ends the run.
    pub fn exit(&self) -> Option<Exit> {
        self.exit
    }

    /// Give the wall time of the next events. The time stamps of the footer
    /// messages use it. Without it, they use the time of the system.
    pub fn set_wall_time(&mut self, wall: SystemTime) {
        self.wall = Some(wall);
    }

    /// Give the offset of the local time from UTC, in seconds. The time of a
    /// user message uses it. Without it, the local time is UTC.
    pub fn set_utc_offset(&mut self, seconds: i32) {
        self.utc_offset = seconds;
    }

    /// The key that the row under a cut diff names for `diff.review`, by the
    /// key rule of the hints.
    fn review_key(&self) -> Option<Key> {
        self.keymap
            .hint_key(Context::Global, "diff.review", |_| false)
    }

    /// What the screen decides about the look of the rows of the transcript.
    pub(crate) fn face(&self, spinner_step: Option<usize>, now: Instant) -> transcript::Face<'_> {
        transcript::Face {
            icons: self.icon_form(),
            utc_offset: self.utc_offset,
            spinner_step,
            now: Some(now),
            band_diff: None,
            review_key: self.review_key(),
        }
    }

    /// Show `message` in the footer and keep it, with its wall time, in the
    /// list of the last [`FOOTER_LOG_SIZE`] messages. Each occurrence gets
    /// its own entry.
    fn show_message(&mut self, message: String) {
        let wall = self.wall.unwrap_or_else(SystemTime::now);
        self.footer_log.push_back((wall, message.clone()));
        self.footer_count += 1;
        while self.footer_log.len() > FOOTER_LOG_SIZE {
            self.footer_log.pop_front();
        }
        self.footer_message = Some(message);
    }

    /// Keep the ID of the prompt that `send_prompt` sent last, for the screen
    /// reader mode.
    fn note_typed_prompt(&mut self) {
        if self.screen_reader() {
            self.typed_prompts.push(PromptId(self.prompt_ids));
        }
    }

    /// Whether the prompt `id` went from the composer to the agent with no
    /// queue. The screen reader mode does not print such a prompt again.
    pub fn typed_prompt(&self, id: PromptId) -> bool {
        self.typed_prompts.contains(&id)
    }

    /// The count of the footer messages of the run. It changes with each new
    /// message, also when the text is the same.
    pub fn footer_count(&self) -> u64 {
        self.footer_count
    }

    /// The last footer messages, the newest first, each with its time as
    /// `HH:MM:SS` in UTC.
    pub fn footer_messages(&self) -> Vec<String> {
        self.footer_log
            .iter()
            .rev()
            .map(|(wall, message)| {
                let secs = wall
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    % 86_400;
                format!(
                    "{:02}:{:02}:{:02} {message}",
                    secs / 3600,
                    secs / 60 % 60,
                    secs % 60
                )
            })
            .collect()
    }

    /// The step of the one spinner clock at `now`. Each spinner of the
    /// screen takes its frame from it, so that all show the same frame.
    /// `None` with `ui.animations = false`.
    pub fn spinner_step(&self, now: Instant) -> Option<usize> {
        if !self.settings.ui.animations {
            return None;
        }
        let origin = self.spinner_origin.unwrap_or(now);
        let elapsed = now.saturating_duration_since(origin);
        Some(usize::try_from(elapsed.as_millis() / SPINNER_FRAME.as_millis()).unwrap_or(0))
    }

    /// The time at which a timed part of the state ends. The loop sends
    /// [`Event::Tick`] at that time.
    pub fn deadline(&self) -> Option<Instant> {
        let quit = self.quit_armed.map(|armed| armed + SECOND_CTRL_C);
        // The spinner and the elapsed time of the status row change on time.
        // Without animations, the elapsed time is the one cause of a change.
        let frame = if self.settings.ui.animations {
            Some(SPINNER_FRAME)
        } else {
            self.on_screen()
                .and_then(|session| session.elapsed(self.clock()))
                .map(|elapsed| {
                    Duration::from_secs(1)
                        .saturating_sub(Duration::from_millis(u64::from(elapsed.subsec_millis())))
                })
        };
        let status = self
            .status_row(self.clock())
            .filter(|row| row.spinner)
            .zip(frame)
            .map(|(_, frame)| self.clock() + frame);
        // An active compaction item in the visible session animates its spinner.
        let compaction = self
            .visible()
            .filter(|session| self.settings.ui.animations && session.has_active_compaction())
            .map(|_| self.clock() + SPINNER_FRAME);
        let message = self.footer_since.map(|since| since + FOOTER_MESSAGE_TIME);
        // The spinner of an in-progress tool call moves on time.
        let tools = self
            .visible()
            .filter(|session| {
                self.settings.ui.animations
                    && !session.is_loading()
                    && session.has_in_progress_tool_call()
            })
            .map(|_| self.clock() + SPINNER_FRAME);
        // The elapsed time of an open tool call or of a working child changes
        // each second.
        let seconds = self
            .on_screen()
            .filter(|session| !session.is_loading() && session.has_running_time())
            .map(|_| self.clock() + Duration::from_secs(1));
        let status = [status, tools, seconds].into_iter().flatten().min();
        let kill = self.shell_kills.values().copied().min();
        // The spinner of a `!` command changes on time.
        let command = self
            .visible()
            .filter(|session| self.settings.ui.animations && session.running_shell().is_some())
            .map(|_| self.clock() + SPINNER_FRAME);
        [quit, status, compaction, message, kill, command]
            .into_iter()
            .flatten()
            .min()
    }

    /// Whether the footer shows `Ctrl+C again to quit`.
    pub fn quit_hint(&self) -> bool {
        self.quit_armed.is_some()
    }

    /// The count of the requests to draw each cell of the screen again.
    pub fn redraws(&self) -> u64 {
        self.redraws
    }

    /// The overlay and the dialogs.
    pub fn views(&self) -> &Views {
        &self.views
    }

    /// The view that has the focus.
    pub fn focus(&self) -> Focus {
        match self.views.focus() {
            Focus::Composer if self.permission.is_question() => Focus::Dialog(Dialog::Question),
            Focus::Composer if self.permission.is_shown() => Focus::Dialog(Dialog::Permission),
            Focus::Overlay(_) if self.permission.is_connection_question() => {
                Focus::Dialog(Dialog::Question)
            }
            focus => focus,
        }
    }

    /// The active draft of the composer: the draft of the visible session, or
    /// the pre-session draft while no session is live.
    pub fn composer(&self) -> &Draft {
        match self.visible() {
            Some(session) => &session.draft,
            None => &self.draft,
        }
    }

    /// The text of the active draft of the composer.
    pub fn draft(&self) -> String {
        self.composer().entry_text()
    }

    /// The placeholder text of the composer, or `None` while the draft is not
    /// empty.
    pub fn placeholder(&self) -> Option<String> {
        if self.composer().shell_mode() {
            return self
                .composer()
                .is_empty()
                .then(|| SHELL_PLACEHOLDER.to_owned());
        }
        if !self.composer().is_empty() {
            return None;
        }
        match &self.connection {
            Connection::Connected { .. } if self.visible().is_some_and(|s| s.lost) => {
                Some(safety::ascii_form(LOST_PLACEHOLDER, self.settings.ui.ascii))
            }
            Connection::Connected { .. } => self
                .suggestion()
                .or_else(|| Some(composer::placeholder(&self.connection))),
            // The first screen shows the state of the connection.
            Connection::Unselected | Connection::Connecting => None,
            Connection::Failed(_) => Some(composer::placeholder(&self.connection)),
        }
    }

    /// Take the draft passed to `prompt.submit`, if one is pending.
    pub fn take_submitted(&mut self) -> Option<String> {
        self.submitted.take()
    }

    /// Whether the terminal has the focus. A terminal that sent no focus
    /// report counts as focused.
    pub fn focused(&self) -> bool {
        !self.unfocused
    }

    /// Take and clear a pending request to stop the agent and start it again.
    /// The loop sends [`Event::AgentStarting`] after the old agent stops.
    pub fn take_restart(&mut self) -> bool {
        std::mem::take(&mut self.restart)
    }

    /// Take and clear a pending `app.suspend` request.
    pub fn take_suspend(&mut self) -> bool {
        std::mem::take(&mut self.suspend)
    }

    /// The session that the main screen shows: the session that the user sees.
    pub fn visible(&self) -> Option<&Session> {
        self.sessions.visible()
    }

    /// The session on screen: the child session when a child view is open,
    /// otherwise the visible session.
    pub fn on_screen(&self) -> Option<&Session> {
        if let Some(child_id) = &self.child_view
            && let Some(child) = self.sessions.get(child_id)
        {
            return Some(child);
        }
        self.sessions.visible()
    }

    /// The session on screen, to change.
    fn on_screen_mut(&mut self) -> Option<&mut Session> {
        if let Some(id) = self.child_view.clone()
            && self.sessions.get(&id).is_some()
        {
            return self.sessions.get_mut(&id);
        }
        self.sessions.visible_mut()
    }

    /// Open or close a child view for `id` (used by `subagents` and tests).
    pub fn set_child_view(&mut self, id: Option<SessionId>) {
        self.child_view = id;
        let now = self.clock();
        self.sync_permission(now);
    }

    fn in_child_view(&self) -> bool {
        self.on_screen().is_some_and(|s| s.parent.is_some())
    }

    /// The last pending value for `option` of `session`, if any.
    fn pending_option_value(&self, session: &SessionId, option: &str) -> Option<&OptionValue> {
        self.pending_options
            .get(session)?
            .iter()
            .rev()
            .find_map(|p| (p.option == option).then_some(&p.value))
    }

    /// The footer text and pending state of the option of `category` on the
    /// session on screen (`mode`, `model`, `thought_level`).
    pub fn footer_option(&self, category: &str) -> Option<(String, bool)> {
        let session = self.on_screen()?;
        let option = config_ui::option_by_category(&session.config_options, category)?;
        let pending = self.pending_option_value(&session.id, &option.id);
        config_ui::footer_option(session, category, pending)
    }

    /// The config list overlay state, while it is open.
    pub fn config_list(&self) -> Option<ConfigListView> {
        (self.views.overlay() == Some(Overlay::ConfigList)).then(|| {
            let read_only = self.in_child_view();
            let (rows, has_any_option) = match self.on_screen() {
                Some(session) => config_ui::config_list_rows(
                    &session.config_options,
                    &self.config_list.filter,
                    |id| self.pending_option_value(&session.id, id),
                ),
                None => (Vec::new(), false),
            };
            let selected = self.config_list.selected.min(rows.len().saturating_sub(1));
            ConfigListView {
                filter: self.config_list.filter.clone(),
                rows,
                selected,
                read_only,
                has_any_option,
            }
        })
    }

    /// The value picker overlay state, while it is open.
    pub fn value_picker(&self) -> Option<ValuePickerView> {
        if self.views.overlay() != Some(Overlay::ValuePicker) {
            return None;
        }
        let session = self.visible()?;
        let option = session
            .config_options
            .iter()
            .find(|o| o.is_supported() && o.id == self.value_picker.option_id)?;
        let pending = self.pending_option_value(&session.id, &option.id);
        let effective = config_ui::effective_value(option, pending)?;
        let thought_level = if self.value_picker_is_model() {
            config_ui::option_by_category(&session.config_options, "thought_level").and_then(|tl| {
                let tl_pending = self.pending_option_value(&session.id, &tl.id);
                let tl_eff = config_ui::effective_value(tl, tl_pending)?;
                Some(config_ui::value_display_name(tl, &tl_eff))
            })
        } else {
            None
        };
        Some(config_ui::value_picker_view(
            option,
            &effective,
            thought_level,
            &self.value_picker.filter,
            self.value_picker.selected,
        ))
    }

    fn value_picker_is_model(&self) -> bool {
        let Some(session) = self.visible() else {
            return false;
        };
        config_ui::option_by_category(&session.config_options, "model")
            .is_some_and(|opt| opt.id == self.value_picker.option_id)
    }

    fn send_set_option(
        &mut self,
        session: SessionId,
        option: String,
        value: OptionValue,
        from_defaults: bool,
    ) {
        self.pending_options
            .entry(session.clone())
            .or_default()
            .push(PendingOptionSet {
                option: option.clone(),
                value: value.clone(),
                from_defaults,
            });
        self.commands.push(ModelCommand::SetOption {
            session,
            option,
            value,
        });
    }

    fn run_category_action(&mut self, category: &str, argument: &str) {
        let Some(session) = self.visible() else {
            return;
        };
        let session_id = session.id.clone();
        let Some(option) =
            config_ui::option_by_category(&session.config_options, category).cloned()
        else {
            return;
        };
        let pending = self.pending_option_value(&session_id, &option.id).cloned();
        let Some(effective) = config_ui::effective_value(&option, pending.as_ref()) else {
            return;
        };
        if argument.is_empty() {
            let start = config_ui::current_choice_index(&option, &effective);
            self.open_value_picker(option.id, start, false);
            return;
        }
        let Some(target) = config_ui::find_value_by_arg(&option, argument) else {
            self.say(format!("No value {argument}"));
            return;
        };
        if target != effective {
            self.send_set_option(session_id, option.id, target, false);
        }
    }

    fn open_value_picker(&mut self, option_id: String, selected: usize, return_to_config: bool) {
        self.value_picker = ValuePickerState {
            option_id,
            filter: String::new(),
            selected,
            return_to_config,
        };
        self.views.open_overlay(Overlay::ValuePicker);
    }

    fn cycle_mode(&mut self) {
        let Some(session) = self.visible() else {
            return;
        };
        let session_id = session.id.clone();
        let Some(option) = config_ui::option_by_category(&session.config_options, "mode").cloned()
        else {
            return;
        };
        let pending = self.pending_option_value(&session_id, &option.id).cloned();
        let Some(effective) = config_ui::effective_value(&option, pending.as_ref()) else {
            return;
        };
        if let Some(next) = config_ui::step_mode_cycle(&option, &effective) {
            self.send_set_option(session_id, option.id, next, false);
        }
    }

    fn step_thought(&mut self, raise: bool) {
        let Some(session) = self.visible() else {
            return;
        };
        let session_id = session.id.clone();
        let Some(option) =
            config_ui::option_by_category(&session.config_options, "thought_level").cloned()
        else {
            return;
        };
        let pending = self.pending_option_value(&session_id, &option.id).cloned();
        let Some(effective) = config_ui::effective_value(&option, pending.as_ref()) else {
            return;
        };
        match config_ui::step_thought(&option, &effective, raise) {
            config_ui::ThoughtStep::Set(next) => {
                self.send_set_option(session_id, option.id, next, false);
            }
            config_ui::ThoughtStep::AtHighest => self.say("Highest thought level".to_owned()),
            config_ui::ThoughtStep::AtLowest => self.say("Lowest thought level".to_owned()),
            config_ui::ThoughtStep::Nothing => {}
        }
    }

    fn model_picker_thought_key(&mut self, raise: bool) {
        if !self.value_picker_is_model() {
            return;
        }
        // With no thought level option, Left and Right have no effect and write
        // no footer message.
        let has_thought = self.visible().is_some_and(|session| {
            config_ui::option_by_category(&session.config_options, "thought_level").is_some()
        });
        if !has_thought {
            return;
        }
        if self
            .set_action_unavailable("session.thought_raise")
            .is_none()
        {
            self.step_thought(raise);
        }
    }

    fn config_list_space(&mut self) {
        let Some(view) = self.config_list() else {
            return;
        };
        if view.read_only {
            return;
        }
        if let Some(row) = view.rows.get(view.selected)
            && row.is_boolean
        {
            self.toggle_config_boolean(&row.id);
            return;
        }
        self.config_list.filter.push(' ');
        self.config_list.selected = 0;
    }

    fn toggle_config_boolean(&mut self, option_id: &str) {
        if self.in_child_view() || matches!(self.connection, Connection::Failed(_)) {
            return;
        }
        let Some(session) = self.visible() else {
            return;
        };
        if session.is_starting() {
            return;
        }
        let session_id = session.id.clone();
        let Some(option) = session
            .config_options
            .iter()
            .find(|o| o.id == option_id)
            .cloned()
        else {
            return;
        };
        let pending = self.pending_option_value(&session_id, &option.id).cloned();
        if let Some(OptionValue::Boolean(on)) =
            config_ui::effective_value(&option, pending.as_ref())
        {
            self.send_set_option(session_id, option.id, OptionValue::Boolean(!on), false);
        }
    }

    fn run_config_list(&mut self, id: &str) {
        let Some(view) = self.config_list() else {
            return;
        };
        let last = view.rows.len().saturating_sub(1);
        let selected = view.selected.min(last);
        match id {
            "list.up" => self.config_list.selected = selected.saturating_sub(1),
            "list.down" => self.config_list.selected = (selected + 1).min(last),
            "list.page_up" => self.config_list.selected = selected.saturating_sub(commands::PAGE),
            "list.page_down" => {
                self.config_list.selected = (selected + commands::PAGE).min(last);
            }
            "list.first" => self.config_list.selected = 0,
            "list.last" => self.config_list.selected = last,
            "list.cancel" => self.close_overlay(),
            "list.accept" => {
                if view.read_only {
                    return;
                }
                let Some(row) = view.rows.get(selected) else {
                    return;
                };
                if row.is_boolean {
                    self.toggle_config_boolean(&row.id);
                    return;
                }
                if matches!(self.connection, Connection::Failed(_)) {
                    return;
                }
                let Some(session) = self.visible() else {
                    return;
                };
                if session.is_starting() {
                    return;
                }
                let session_id = session.id.clone();
                let Some(option) = session
                    .config_options
                    .iter()
                    .find(|o| o.is_supported() && o.id == row.id)
                    .cloned()
                else {
                    return;
                };
                let pending = self.pending_option_value(&session_id, &option.id).cloned();
                let start = config_ui::effective_value(&option, pending.as_ref())
                    .map_or(0, |eff| config_ui::current_choice_index(&option, &eff));
                self.open_value_picker(option.id, start, true);
            }
            _ => {}
        }
    }

    fn run_value_picker(&mut self, id: &str) {
        let Some(session) = self.visible() else {
            self.close_overlay();
            return;
        };
        let session_id = session.id.clone();
        let Some(option) = session
            .config_options
            .iter()
            .find(|o| o.is_supported() && o.id == self.value_picker.option_id)
            .cloned()
        else {
            if id == "list.cancel" {
                self.close_value_picker();
            }
            return;
        };
        let choices = config_ui::filtered_choices(&option, &self.value_picker.filter);
        let last = choices.len().saturating_sub(1);
        let selected = self.value_picker.selected.min(last);
        match id {
            "list.up" => self.value_picker.selected = selected.saturating_sub(1),
            "list.down" => self.value_picker.selected = (selected + 1).min(last),
            "list.page_up" => {
                self.value_picker.selected = selected.saturating_sub(commands::PAGE);
            }
            "list.page_down" => {
                self.value_picker.selected = (selected + commands::PAGE).min(last);
            }
            "list.first" => self.value_picker.selected = 0,
            "list.last" => self.value_picker.selected = last,
            "list.cancel" => self.close_value_picker(),
            "list.accept" => {
                if let Some(choice) = choices.get(selected) {
                    let pending = self.pending_option_value(&session_id, &option.id).cloned();
                    let effective = config_ui::effective_value(&option, pending.as_ref());
                    if effective.as_ref() != Some(&choice.value)
                        && !matches!(self.connection, Connection::Failed(_))
                    {
                        self.send_set_option(session_id, option.id, choice.value.clone(), false);
                    }
                }
                self.close_value_picker();
            }
            _ => {}
        }
    }

    fn close_value_picker(&mut self) {
        if self.value_picker.return_to_config {
            self.views.open_overlay(Overlay::ConfigList);
        } else {
            self.close_overlay();
        }
    }

    fn apply_config_options(
        &mut self,
        session_id: SessionId,
        time: Option<SystemTime>,
        options: Vec<model::ConfigOption>,
    ) {
        let old_mode = self
            .sessions
            .get(&session_id)
            .and_then(|s| config_ui::option_by_category(&s.config_options, "mode"))
            .and_then(|opt| {
                Some((
                    config_ui::current_value(opt)?,
                    config_ui::current_display_name(opt)?,
                ))
            });
        let old_model = self
            .sessions
            .get(&session_id)
            .and_then(|s| config_ui::option_by_category(&s.config_options, "model"))
            .and_then(|opt| {
                Some((
                    config_ui::current_value(opt)?,
                    config_ui::current_display_name(opt)?,
                ))
            });

        self.sessions.apply(
            SessionEvent::Update {
                session: session_id.clone(),
                time,
                update: SessionUpdate::ConfigOptions(options),
            },
            self.clock(),
            &self.settings.transcript,
        );

        let user_asked = self
            .pending_options
            .get(&session_id)
            .is_some_and(|pending| !pending.is_empty());
        if time.is_none() || user_asked {
            return;
        }
        let arrow = if self.settings.ui.ascii { "->" } else { "→" };
        let new_mode = self
            .sessions
            .get(&session_id)
            .and_then(|s| config_ui::option_by_category(&s.config_options, "mode"))
            .and_then(|opt| {
                Some((
                    config_ui::current_value(opt)?,
                    config_ui::current_display_name(opt)?,
                ))
            });
        let new_model = self
            .sessions
            .get(&session_id)
            .and_then(|s| config_ui::option_by_category(&s.config_options, "model"))
            .and_then(|opt| {
                Some((
                    config_ui::current_value(opt)?,
                    config_ui::current_display_name(opt)?,
                ))
            });
        let is_replay = time.is_none();
        if let (Some((old_val, old_name)), Some((new_val, new_name))) = (old_mode, new_mode)
            && old_val != new_val
        {
            self.sessions.push_note(
                &session_id,
                model::Note {
                    kind: NoteKind::Information,
                    text: format!("Mode: {old_name} {arrow} {new_name}"),
                },
                is_replay,
            );
        }
        if let (Some((old_val, old_name)), Some((new_val, new_name))) = (old_model, new_model)
            && old_val != new_val
        {
            self.sessions.push_note(
                &session_id,
                model::Note {
                    kind: NoteKind::Information,
                    text: format!("Model: {old_name} {arrow} {new_name}"),
                },
                is_replay,
            );
        }
    }

    fn apply_option_set(
        &mut self,
        session_id: SessionId,
        time: Option<SystemTime>,
        option: String,
        value: OptionValue,
        outcome: Result<Option<Vec<model::ConfigOption>>, String>,
    ) {
        let mut from_defaults = false;
        if let Some(pending) = self.pending_options.get_mut(&session_id) {
            let pos = pending
                .iter()
                .position(|p| p.option == option && p.value == value)
                .or_else(|| (!pending.is_empty()).then_some(0));
            if let Some(index) = pos {
                from_defaults = pending.remove(index).from_defaults;
            }
            if pending.is_empty() {
                self.pending_options.remove(&session_id);
            }
        }
        match &outcome {
            Ok(_) => {
                self.sessions.apply(
                    SessionEvent::Update {
                        session: session_id.clone(),
                        time,
                        update: SessionUpdate::OptionSet {
                            option,
                            value,
                            outcome,
                        },
                    },
                    self.clock(),
                    &self.settings.transcript,
                );
            }
            Err(text) => {
                let clean = safe_text(text);
                if from_defaults {
                    self.sessions.push_note(
                        &session_id,
                        model::Note {
                            kind: NoteKind::Error,
                            text: clean,
                        },
                        false,
                    );
                } else {
                    self.sessions.push_note(
                        &session_id,
                        model::Note {
                            kind: NoteKind::Error,
                            text: clean.clone(),
                        },
                        false,
                    );
                    self.say(clean);
                }
            }
        }
        if from_defaults {
            self.advance_defaults(&session_id);
        }
    }

    fn start_session_defaults(&mut self, session_id: &SessionId) {
        let Some(SelectedAgent::Named { name }) = &self.selected_agent else {
            return;
        };
        let Some(agent) = self.settings.agents.get(name) else {
            return;
        };
        if agent.session_defaults.is_empty() {
            return;
        }
        let entries: VecDeque<(String, String)> =
            config_ui::ordered_defaults(&agent.session_defaults).into();
        self.pending_defaults.insert(session_id.clone(), entries);
        self.advance_defaults(session_id);
    }

    fn advance_defaults(&mut self, session_id: &SessionId) {
        loop {
            let next = self
                .pending_defaults
                .get_mut(session_id)
                .and_then(VecDeque::pop_front);
            let Some((category, value_text)) = next else {
                self.pending_defaults.remove(session_id);
                if let Some(session) = self.sessions.get_mut(session_id)
                    && session.setup == Setup::ApplyingDefaults
                {
                    session.setup = Setup::Ready;
                }
                // The queue of the session now drains, as the capability `prompt-turn` states.
                self.drain_ready_queue(session_id.clone());
                return;
            };
            let Some(session) = self.sessions.get(session_id) else {
                self.pending_defaults.remove(session_id);
                return;
            };
            let found = config_ui::option_by_category(&session.config_options, &category).and_then(
                |option| {
                    let target = config_ui::find_value_by_arg(option, &value_text)?;
                    let current = config_ui::current_value(option)?;
                    Some((option.id.clone(), current, target))
                },
            );
            match found {
                None => {
                    self.sessions.push_note(
                        session_id,
                        model::Note {
                            kind: NoteKind::Warning,
                            text: format!(
                                "No {} value {}",
                                safe_text(&category),
                                safe_text(&value_text)
                            ),
                        },
                        false,
                    );
                }
                Some((_, current, target)) if current == target => {}
                Some((option_id, _, target)) => {
                    if let Some(session) = self.sessions.get_mut(session_id) {
                        session.setup = Setup::ApplyingDefaults;
                    }
                    self.send_set_option(session_id.clone(), option_id, target, true);
                    return;
                }
            }
        }
    }

    /// The state of the connection to the agent.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// The sessions of the run.
    pub fn sessions(&self) -> &Sessions {
        &self.sessions
    }

    /// The settings in effect.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The key map in effect.
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The notes that `lott` wrote, the oldest first.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Session notes waiting for the first live session to open.
    pub fn pending_session_notes(&self) -> &[model::Note] {
        &self.pending_session_notes
    }

    /// What the agent can do.
    pub fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    /// The ways to log in to the agent, in the order of the agent.
    pub fn auth_methods(&self) -> &[AuthMethod] {
        &self.auth_methods
    }

    /// The requests of the connection, not of a session, that wait for the user.
    pub fn requests(&self) -> &[PendingRequest] {
        &self.requests
    }

    /// The agent asked for a login.
    pub fn login_needed(&self) -> bool {
        self.login_needed
    }

    /// Whether a login is currently in progress: the login view or command
    /// confirmation is open, a login request is pending, or a login command
    /// child process is running.
    pub fn is_login_in_progress(&self) -> bool {
        self.views.overlay() == Some(Overlay::Login)
            || self.views.has_dialog(Dialog::LoginCommand)
            || self.login.waiting.is_some()
            || self.login.command_running
    }

    /// Notice shown on the start view when no session is visible (such as
    /// `Login needed · /login` or `The agent still needs a login`).
    pub fn start_login_notice(&self) -> Option<&str> {
        self.start_login_notice.as_deref()
    }

    /// The login view, while its overlay is open.
    pub fn login_view(&self) -> Option<LoginView> {
        (self.views.overlay() == Some(Overlay::Login)).then(|| {
            let rows = self.login.filtered_methods(&self.auth_methods);
            let program_name = self
                .agent_command
                .as_ref()
                .map(|cmd| auth::program_file_name(&cmd.program))
                .unwrap_or_else(|| self.agent_name().to_owned());
            LoginView {
                agent_name: self.agent_name().to_owned(),
                filter: self.login.filter.clone(),
                selected: self.login.selected.min(rows.len().saturating_sub(1)),
                rows,
                has_methods: !self.auth_methods.is_empty(),
                waiting: self.login.waiting.clone(),
                error: self.login.error.clone(),
                error_output: self.agent_stderr.iter().cloned().collect(),
                program_name: safe_text(&program_name),
            }
        })
    }

    /// The login command confirmation dialog view, while it is open.
    pub fn login_confirm(&self) -> Option<LoginCommandConfirmView> {
        (self.views.dialog() == Some(Dialog::LoginCommand))
            .then(|| self.login.confirm_view())
            .flatten()
    }

    /// Take a confirmed terminal login command for the terminal loop to run.
    pub fn take_login_command(&mut self) -> Option<LoginCommandRequest> {
        self.login.command_request.take()
    }

    fn open_login_view(&mut self, failed_action: Option<ModelCommand>) {
        self.login.reset_for_open(failed_action);
        self.start_login_notice = None;
        self.views.open_overlay(Overlay::Login);
    }

    fn run_login(&mut self, id: &str, now: Instant) {
        if self.login.waiting.is_some() {
            if id == "list.cancel" {
                self.cancel_login_view();
            }
            return;
        }
        let rows = self.login.filtered_methods(&self.auth_methods);
        let last = rows.len().saturating_sub(1);
        let selected = self.login.selected.min(last);
        match id {
            "list.up" => self.login.selected = selected.saturating_sub(1),
            "list.down" => self.login.selected = (selected + 1).min(last),
            "list.page_up" => self.login.selected = selected.saturating_sub(commands::PAGE),
            "list.page_down" => self.login.selected = (selected + commands::PAGE).min(last),
            "list.first" => self.login.selected = 0,
            "list.last" => self.login.selected = last,
            "list.cancel" => self.cancel_login_view(),
            "list.accept" => {
                if self.auth_methods.is_empty() {
                    return;
                }
                let Some(row) = rows.get(selected) else {
                    return;
                };
                let Some(method) = self.auth_methods.iter().find(|m| m.id == row.id).cloned()
                else {
                    return;
                };
                match method.kind {
                    AuthKind::Agent => {
                        self.login.error = None;
                        self.login.cancelled_wait = false;
                        self.login.waiting = Some(safe_text(&method.name));
                        self.commands
                            .push(ModelCommand::Authenticate { method: method.id });
                    }
                    AuthKind::Terminal { .. } | AuthKind::LegacyTerminal { .. } => {
                        let live_sessions = self.sessions.live().count();
                        if let Some(confirm) = auth::LoginState::build_confirm(
                            &method,
                            self.agent_command.as_ref(),
                            live_sessions,
                            now,
                        ) {
                            self.login.confirm = Some(confirm);
                            self.views.close_overlay();
                            self.views.open_dialog(Dialog::LoginCommand);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn cancel_login_view(&mut self) {
        if self.login.waiting.take().is_some() {
            self.login.cancelled_wait = true;
            self.commands.push(ModelCommand::CancelAuthenticate);
            return;
        }
        self.views.close_overlay();
        let had_failed_action = self.login.failed_action.take().is_some();
        self.login.confirm = None;
        self.login.error = None;
        self.login.filter.clear();
        if had_failed_action {
            let slash = commands::client_name(registered("agent.login"), self.agent_commands())
                .unwrap_or_else(|| "/login".to_owned());
            self.write_login_note(safety::ascii_form(
                &format!("Login needed · {slash}"),
                self.settings.ui.ascii,
            ));
        }
    }

    fn login_confirm_geometry(&self) -> (usize, usize) {
        // The band keeps its title row and its empty last row.
        let body_height = self.band_room(false).saturating_sub(2).max(1);
        (self.band_width(), body_height)
    }

    fn run_login_confirm(&mut self, id: &str, now: Instant) {
        let (inner_width, body_height) = self.login_confirm_geometry();
        let ascii = self.settings.ui.ascii;
        let half = isize::try_from((body_height / 2).max(1)).unwrap_or(1);
        let Some(confirm) = self.login.confirm.as_mut() else {
            self.views.close_dialog(Dialog::LoginCommand);
            return;
        };
        let guarded = now.saturating_duration_since(confirm.opened_at) < auth::KEY_GUARD;
        match id {
            "list.up" => confirm.move_up(inner_width, body_height, ascii),
            "list.down" => confirm.move_down(inner_width, body_height, ascii),
            "transcript.scroll_up" => confirm.scroll_by(-half, inner_width, body_height, ascii),
            "transcript.scroll_down" => confirm.scroll_by(half, inner_width, body_height, ascii),
            "transcript.top" => confirm.scroll_top(),
            "transcript.bottom" => confirm.scroll_bottom(inner_width, body_height, ascii),
            "confirm.toggle" => {
                if guarded {
                    return;
                }
                confirm.toggle_selected(inner_width, body_height, ascii);
            }
            "confirm.no" => {
                self.views.close_focus();
                self.login.confirm = None;
                self.views.open_overlay(Overlay::Login);
            }
            "confirm.yes" => {
                if guarded {
                    return;
                }
                let confirm = self.login.confirm.take().expect("checked above");
                self.views.close_focus();
                let request = auth::LoginState::build_request(
                    &confirm,
                    self.agent_command.as_ref(),
                    self.directory.clone(),
                );
                self.login.command_request = Some(request);
                self.login.command_running = true;
            }
            _ => {}
        }
    }

    fn login_command_done(&mut self, outcome: LoginCommandOutcome) {
        self.login.command_running = false;
        match outcome {
            LoginCommandOutcome::Succeeded => {
                if self.views.overlay() == Some(Overlay::Login) {
                    self.views.close_overlay();
                }
                self.views.close_dialog(Dialog::LoginCommand);
                let saved = self
                    .sessions
                    .visible()
                    .filter(|s| !s.is_starting())
                    .map(|s| SavedSession {
                        id: s.id.clone(),
                        cwd: s.cwd.clone().unwrap_or_else(|| self.directory.clone()),
                        additional_directories: s
                            .additional_directories
                            .clone()
                            .unwrap_or_default(),
                        timeline: s.timeline.clone(),
                        draft: s.draft.clone(),
                        queue: s.queue.clone(),
                        title: s.title.clone(),
                    });
                let failed = self.login.failed_action.take().filter(|cmd| {
                    match command_session(cmd) {
                        // A failed action for a different live session of the
                        // process before MUST NOT run.
                        Some(target) => saved.as_ref().is_some_and(|s| s.id == *target),
                        None => true,
                    }
                });
                self.reopen_after_login = saved;
                self.post_login_action = failed;
                self.login.confirm = None;
                self.login.error = None;
                self.login.waiting = None;
                self.login.cancelled_wait = false;
                self.start_login_notice = None;
                self.sessions.clear();
                self.start_again();
            }
            LoginCommandOutcome::Failed(cause) => {
                self.login.confirm = None;
                self.login.error = Some(safe_text(&format!("Login failed: {cause}")));
                self.views.open_overlay(Overlay::Login);
            }
        }
    }

    fn reopen_saved_session(&mut self, saved: SavedSession) {
        if self.abilities.resume_session || self.abilities.load_session {
            let id = saved.id.clone();
            let cwd = saved.cwd.clone();
            let additional_directories = saved.additional_directories.clone();
            let keep_timeline = self.abilities.resume_session;
            self.reopening = Some(Reopening {
                id: Some(id.clone()),
                local: None,
                saved,
                keep_timeline,
            });
            self.commands.push(ModelCommand::ReopenSession {
                id,
                cwd,
                additional_directories,
            });
        } else {
            let local = self
                .start_session_for(self.directory.clone(), saved.additional_directories.clone());
            self.reopening = Some(Reopening {
                id: None,
                local: Some(local),
                saved,
                keep_timeline: false,
            });
        }
    }

    fn run_failed_action(&mut self, command: ModelCommand) {
        match command {
            ModelCommand::NewSession {
                cwd,
                additional_directories,
                ..
            } => {
                let first = self.sessions.live().next().is_none();
                let local = self.sessions.start(
                    cwd.clone(),
                    additional_directories.clone(),
                    &self.settings.transcript,
                );
                if first && let Some(session) = self.sessions.visible_mut() {
                    session.draft = std::mem::take(&mut self.draft);
                }
                self.setup_failure = None;
                self.start_login_notice = None;
                self.commands
                    .push(ModelCommand::Retry(Box::new(ModelCommand::NewSession {
                        local,
                        cwd,
                        additional_directories,
                    })));
            }
            ModelCommand::Prompt {
                session,
                prompt,
                content,
            } => {
                if self.sessions.get(&session).is_none() {
                    return;
                }
                self.sessions.apply(
                    SessionEvent::Update {
                        session: session.clone(),
                        time: Some(SystemTime::now()),
                        update: SessionUpdate::State(StateReport {
                            state: ReportedState::Running,
                            stop_reason: None,
                            background: None,
                        }),
                    },
                    self.clock(),
                    &self.settings.transcript,
                );
                self.commands
                    .push(ModelCommand::Retry(Box::new(ModelCommand::Prompt {
                        session,
                        prompt,
                        content,
                    })));
            }
            other => {
                self.commands.push(ModelCommand::Retry(Box::new(other)));
            }
        }
    }

    fn write_login_note(&mut self, text: String) {
        let text = safe_text(&text);
        if let Some(session) = self.sessions.visible_mut().filter(|s| !s.is_starting()) {
            session.timeline.push(model::Item::Note(model::Note {
                kind: NoteKind::Warning,
                text,
            }));
        } else {
            self.start_login_notice = Some(text);
        }
    }

    /// The text of the last failed request of `lott`.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The last short message for the user.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The stored sessions that the agent listed last.
    pub fn stored_sessions(&self) -> &[StoredSession] {
        &self.session_list.stored
    }

    /// The session list overlay view at the current clock time.
    pub fn session_list(&self) -> Option<SessionListView> {
        self.session_list_at(SystemTime::now())
    }

    /// The session list overlay view at `now`.
    pub fn session_list_at(&self, now: SystemTime) -> Option<SessionListView> {
        (self.views.overlay() == Some(Overlay::SessionList)).then(|| {
            let options = if self.settings.ui.ascii {
                safety::DisplayOptions::ascii()
            } else {
                safety::DisplayOptions::unicode()
            };
            session_list::build_view(
                &self.session_list,
                &self.session_index,
                self.agent_identity().as_deref(),
                &self.sessions,
                self.home.as_deref(),
                self.abilities.list_sessions,
                matches!(self.connection, Connection::Connected { .. }),
                now,
                options,
            )
        })
    }

    fn open_session_list(&mut self) {
        self.session_list.reset();
        self.stored_from_index();
        self.views.open_overlay(Overlay::SessionList);
        if matches!(self.connection, Connection::Connected { .. }) && self.abilities.list_sessions {
            self.send_session_list_request(None);
        }
    }

    fn send_session_list_request(&mut self, cursor: Option<String>) {
        if !matches!(self.connection, Connection::Connected { .. }) || !self.abilities.list_sessions
        {
            return;
        }
        let cwd = (self.session_list.scope == SessionScope::ThisDirectory)
            .then(|| self.effective_run_dir());
        let archived = self.session_list.scope == SessionScope::Archived;
        self.session_list.error = None;
        self.session_list.loading = Some(cursor.clone());
        self.commands.push(ModelCommand::ListSessions {
            cwd,
            cursor,
            archived,
        });
    }

    fn maybe_load_next_session_page(&mut self) {
        if self.views.overlay() != Some(Overlay::SessionList)
            || !matches!(self.connection, Connection::Connected { .. })
            || !self.abilities.list_sessions
            || self.session_list.loading.is_some()
            || self.session_list.error.is_some()
        {
            return;
        }
        let Some(cursor) = self.session_list.next_cursor.clone() else {
            return;
        };
        let Some(view) = self.session_list() else {
            return;
        };
        let session_count = view.rows.iter().filter(|row| row.is_session()).count();
        let selected = self
            .session_list
            .selected
            .min(session_count.saturating_sub(1));
        let remaining = session_count.saturating_sub(1).saturating_sub(selected);
        if session_count == 0 || remaining <= PAGE_PREFETCH_THRESHOLD {
            self.send_session_list_request(Some(cursor));
        }
    }

    fn run_session_list(&mut self, id: &str) {
        let Some(view) = self.session_list() else {
            return;
        };
        let last = view.rows.len().saturating_sub(1);
        let selected = self.session_list.selected.min(last);
        match id {
            "list.up" => {
                self.session_list.selected = selected.saturating_sub(1);
                self.maybe_load_next_session_page();
            }
            "list.down" => {
                self.session_list.selected = (selected + 1).min(last);
                self.maybe_load_next_session_page();
            }
            "list.page_up" => {
                self.session_list.selected = selected.saturating_sub(commands::PAGE);
                self.maybe_load_next_session_page();
            }
            "list.page_down" => {
                self.session_list.selected = (selected + commands::PAGE).min(last);
                self.maybe_load_next_session_page();
            }
            "list.first" => {
                self.session_list.selected = 0;
                self.maybe_load_next_session_page();
            }
            "list.last" => {
                self.session_list.selected = last;
                self.maybe_load_next_session_page();
            }
            "list.cancel" => {
                self.close_overlay();
                // With no live session, the list makes a new one.
                if self.sessions.live().next().is_none() {
                    self.start_session();
                }
            }
            "sessions.scope" => {
                self.session_list.scope = self.session_list.scope.next(self.abilities.archive);
                self.session_list.clear_stored();
                self.stored_from_index();
                if matches!(self.connection, Connection::Connected { .. })
                    && self.abilities.list_sessions
                {
                    self.send_session_list_request(None);
                }
            }
            "list.accept" => match view.rows.get(selected) {
                Some(SessionListRow::Live { place, .. }) => {
                    let place = place.clone();
                    self.sessions.select_place(place);
                    self.child_view = None;
                    self.mention.active = None;
                    self.close_overlay();
                }
                Some(SessionListRow::Error(_)) => {
                    if let Some(err) = self.session_list.error.take() {
                        self.send_session_list_request(err.cursor);
                    }
                }
                Some(SessionListRow::Stored { id, .. }) => {
                    let stored = self
                        .session_list
                        .stored
                        .iter()
                        .find(|stored| stored.id == *id)
                        .cloned();
                    if let Some(stored) = stored {
                        if self.session_list.scope == SessionScope::Archived {
                            self.open_archived(stored);
                        } else {
                            self.open_stored(stored);
                        }
                    }
                }
                Some(
                    SessionListRow::Loading | SessionListRow::Disconnected | SessionListRow::Empty,
                )
                | None => {}
            },
            _ => {}
        }
    }

    /// Give the facts of the status view that the host layer knows.
    pub fn set_status_context(&mut self, context: StatusContext) {
        self.status_context = context;
    }

    /// The facts of the status view that the host layer gave.
    pub fn status_context(&self) -> &StatusContext {
        &self.status_context
    }

    /// The lines of the status view for the state now.
    pub fn status_lines(&self) -> Vec<String> {
        let visible = self.sessions.visible();
        let id = visible
            .filter(|session| !session.is_starting())
            .map(|s| &s.id);
        let directory = id
            .and_then(|id| self.sessions.working_directory(id))
            .unwrap_or(&self.directory);
        let additional = id.map_or(&[][..], |id| self.sessions.additional_directories(id));
        let mut lines = status::lines(&status::StatusInput {
            context: &self.status_context,
            handshake: self.handshake.as_ref(),
            abilities: &self.abilities,
            auth_methods: self.auth_methods.iter().map(|m| m.name.as_str()).collect(),
            session: id.map(|id| id.0.as_str()),
            directory,
            additional_directories: additional,
            live_sessions: self.sessions.live().count(),
            ascii: self.settings.ui.ascii,
            mcp_servers: &self.settings.mcp_servers,
        });
        // The messages end the view, after the capabilities.
        lines.push("Messages".to_owned());
        let list = self.footer_messages();
        if list.is_empty() {
            lines.push("No messages".to_owned());
        }
        lines.extend(list);
        lines
    }

    /// The protocol log and its view state.
    pub fn protocol_log(&self) -> &ProtocolLog {
        &self.protocol_log
    }

    /// Set the transient footer message.
    pub fn set_footer_message(&mut self, message: impl Into<String>) {
        self.say(message.into());
    }

    /// Show `message` in the footer for [`FOOTER_MESSAGE_TIME`]. A new
    /// message replaces the old one and starts the time again.
    fn say(&mut self, message: String) {
        self.footer_since = Some(self.now.unwrap_or_else(Instant::now));
        self.show_message(safe_text(&message));
    }

    /// Take the events that the user can ask to be told about.
    pub fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.notifications)
    }

    /// Take a pending clipboard copy request, if any.
    pub fn take_copy(&mut self) -> Option<CopyRequest> {
        self.pending_copy.take()
    }

    /// Take and clear a pending `config.reload` request.
    pub fn take_reload(&mut self) -> bool {
        std::mem::take(&mut self.reload_requested)
    }

    /// Apply reloaded settings and any notes produced during reload.
    pub fn apply_reload(
        &mut self,
        settings: Settings,
        notes: Vec<Note>,
        log_fault: Option<String>,
    ) {
        let (keymap, key_notes) = Keymap::new(&settings.keys);
        let footer_notes = settings::footer_notes(&settings.footer);
        if settings.ui.theme != self.settings.ui.theme {
            self.look.chosen = None;
        }
        self.settings = settings;
        self.refresh_theme();
        self.keymap = keymap;
        self.notes.extend(
            notes
                .into_iter()
                .chain(key_notes)
                .chain(footer_notes)
                .map(|note| Note {
                    text: safe_text(&note.text),
                    ..note
                }),
        );
        if let Some(fault) = log_fault {
            self.note_log_file_fault(fault);
        }
    }

    /// Record a log file fault note in the visible session, or queue it for
    /// the first session that opens.
    pub fn note_log_file_fault(&mut self, text: impl Into<String>) {
        let note = model::Note {
            kind: model::NoteKind::Warning,
            text: safe_text(&text.into()),
        };
        if let Some(session) = self.sessions.visible_mut() {
            session.timeline.push(model::Item::Note(note));
        } else {
            self.pending_session_notes.push(note);
        }
    }

    /// The height of the transcript region on the current screen.
    pub fn transcript_height(&self) -> u16 {
        let total = self.screen.rows;
        // The footer and the footer rule above it.
        let footer = 2.min(total);
        let limit = composer::row_limit(self.settings.composer.max_rows, total);
        let text_rows = if self.composer().is_empty() {
            1
        } else {
            // The text of the draft has 8 columns less than the screen.
            let width = usize::from(self.screen.columns.saturating_sub(8)).max(1);
            self.composer().layout(width).rows.len().clamp(1, limit)
        };
        let composer_box = u16::try_from(text_rows)
            .unwrap_or(u16::MAX)
            .saturating_add(1)
            .min(total.saturating_sub(footer + 1));
        // The row of a child view replaces the text rows of the composer.
        let composer_box = if self.in_child_view() {
            2.min(total.saturating_sub(footer + 1))
        } else {
            composer_box
        };
        let left = total.saturating_sub(footer + composer_box);
        let room = left.saturating_sub(1).min(8);

        let live_rows = if self.visible().is_some() {
            let status = usize::from(self.status_row(self.clock()).is_some())
                + usize::from(self.subagents_row().is_some())
                + usize::from(self.background_row().is_some());
            let mut plan: usize = self.plan_rows(self.screen.columns).len();
            let mut queue = if self.in_child_view() {
                0
            } else {
                self.queue_rows().len()
            };
            let room_usize = usize::from(room);
            if status + plan + queue > room_usize {
                plan = plan.min(1);
            }
            if status + plan + queue > room_usize {
                queue = queue.min(1);
            }
            if status + plan + queue > room_usize {
                plan = 0;
            }
            if status + plan + queue > room_usize {
                queue = 0;
            }
            u16::try_from((status + plan + queue).min(room_usize)).unwrap_or(0)
        } else {
            0
        };

        let mut transcript_h = left.saturating_sub(live_rows).max(1.min(total));
        let permission_rows = self.permission_layout().map(|layout| {
            let rows = u16::try_from(layout.rows.len()).unwrap_or(u16::MAX);
            if layout.full {
                total
            } else {
                rows.saturating_add(2)
            }
        });
        if self.views.overlay().is_none()
            && (self.views.dialog().is_some() || permission_rows.is_some())
        {
            if let Some(rows) = self.band_transcript.get() {
                // The last draw says how many rows the band left.
                transcript_h = rows.max(1.min(total));
            } else {
                // Before a draw: the band, the empty row before it and the composer row.
                let dialog_rows = permission_rows.unwrap_or(4).saturating_add(2);
                let bottom = total.saturating_sub(footer);
                let top = 1.min(transcript_h);
                let used_by_dialog = dialog_rows.min(bottom.saturating_sub(top));
                transcript_h = bottom.saturating_sub(used_by_dialog).max(1.min(total));
            }
        }
        transcript_h
    }

    fn transcript_render_options(&self, width: u16) -> transcript::style::RenderOptions {
        transcript::render_options(&self.settings, width, &self.face(None, self.clock()))
    }

    /// Give `read` what the rows of `session` need at `now` on a screen of
    /// `width` columns. A frame and a scroll take it from here, so that both
    /// build the same rows. `band_diff` is the tool call whose diff the band
    /// shows.
    fn with_scene<R>(
        &self,
        session: &model::Session,
        width: u16,
        band_diff: Option<&model::ToolCallId>,
        now: Instant,
        read: impl FnOnce(&transcript::Scene<'_>) -> R,
    ) -> R {
        let child_title =
            |id: &model::SessionId| self.sessions.get(id).and_then(|child| child.title.clone());
        let message_label =
            |message: &model::SessionMessage| self.sessions.message_label(&session.id, message);
        read(&transcript::Scene {
            settings: &self.settings,
            width,
            child_title: &child_title,
            message_label: &message_label,
            face: transcript::Face {
                band_diff,
                ..self.face(self.spinner_step(now), now)
            },
        })
    }

    /// Move the transcript of the session on screen to the scroll that `next`
    /// gives for it and for the height of the transcript.
    fn scroll_on_screen(
        &mut self,
        next: impl FnOnce(
            &model::Session,
            &transcript::Scene<'_>,
            usize,
        ) -> Option<transcript::ScrollState>,
    ) {
        let viewport = usize::from(self.transcript_height());
        let scroll = self.on_screen().and_then(|session| {
            self.with_scene(
                session,
                self.screen.columns,
                self.band_diff_call(),
                self.clock(),
                |scene| next(session, scene, viewport),
            )
        });
        if let Some(scroll) = scroll
            && let Some(session) = self.on_screen_mut()
        {
            session.transcript.set_scroll(scroll);
        }
    }

    /// Keep the anchor of the transcript on screen after a change of its layout.
    fn reanchor_on_screen(&mut self) {
        self.scroll_on_screen(transcript::reanchor_on_resize);
    }

    fn toggle_thoughts(&mut self) {
        let Some(session) = self.on_screen_mut() else {
            return;
        };
        let (next, msg) = match session.transcript.thoughts {
            settings::Thoughts::Folded | settings::Thoughts::Hidden => {
                (settings::Thoughts::Shown, "Thoughts shown")
            }
            settings::Thoughts::Shown => (settings::Thoughts::Folded, "Thoughts folded"),
        };
        session.transcript.thoughts = next;
        self.reanchor_on_screen();
        self.show_message(msg.to_owned());
    }

    fn toggle_detail(&mut self) {
        let Some(session) = self.on_screen_mut() else {
            return;
        };
        let (next, msg) = match session.transcript.detail {
            settings::Detail::Quiet => (settings::Detail::Compact, "Compact detail"),
            settings::Detail::Compact => (settings::Detail::Full, "Full detail"),
            settings::Detail::Full => (settings::Detail::Quiet, "Quiet detail"),
        };
        session.transcript.detail = next;
        session.transcript.item_detail.clear();
        session.transcript.run_open.clear();
        self.reanchor_on_screen();
        self.show_message(msg.to_owned());
    }

    fn scroll_transcript_up(&mut self) {
        self.scroll_on_screen(transcript::scroll_up);
    }

    fn scroll_transcript_down(&mut self) {
        self.scroll_on_screen(transcript::scroll_down);
    }

    fn scroll_transcript_top(&mut self) {
        self.scroll_on_screen(transcript::scroll_top);
    }

    fn scroll_transcript_bottom(&mut self) {
        if let Some(session) = self.on_screen_mut() {
            transcript::scroll_bottom(session);
        }
    }

    fn reanchor_transcripts(&mut self) {
        let viewport = usize::from(self.transcript_height());
        let on_screen = self.on_screen().map(|session| &session.id);
        let scrolls: Vec<_> = self
            .sessions
            .all()
            .map(|session| {
                let band_diff = self
                    .band_diff_call()
                    .filter(|_| on_screen == Some(&session.id));
                let now = self.clock();
                self.with_scene(session, self.screen.columns, band_diff, now, |scene| {
                    transcript::reanchor_on_resize(session, scene, viewport)
                })
            })
            .collect();
        for (session, scroll) in self.sessions.live_mut().zip(scrolls) {
            if let Some(scroll) = scroll {
                session.transcript.set_scroll(scroll);
            }
        }
    }

    /// Render the visible transcript frame of the visible session for `(width, height)`.
    pub fn transcript_frame(&self, width: u16, height: u16) -> transcript::TranscriptFrame {
        self.transcript_frame_at(width, height, self.clock())
    }

    /// Render the visible transcript frame of the visible session for `(width, height)` at `now`.
    pub fn transcript_frame_at(
        &self,
        width: u16,
        height: u16,
        now: Instant,
    ) -> transcript::TranscriptFrame {
        match self.on_screen().filter(|session| !session.is_starting()) {
            Some(session) => self.with_scene(session, width, self.band_diff_call(), now, |scene| {
                transcript::render_session_frame(session, scene, height)
            }),
            None => transcript::TranscriptFrame::default(),
        }
    }

    fn protocol_log_viewport_rows(&self) -> usize {
        // Reserve the footer (1), the footer rule (1) and the title rule (1).
        // The sheet covers the composer.
        usize::from(self.screen.rows.saturating_sub(3)).max(1)
    }

    /// A key of the status view. Only the scroll actions have an effect.
    fn run_status(&mut self, id: &str) {
        let (_, viewport) = self.status_area();
        let viewport = usize::from(viewport);
        let last = self.status_rows().len().saturating_sub(viewport);
        let half = (viewport / 2).max(1);
        let scroll = self.status_scroll.min(last);
        self.status_scroll = match id {
            "view.up" => scroll.saturating_sub(1),
            "view.down" => (scroll + 1).min(last),
            "view.half_up" => scroll.saturating_sub(half),
            "view.half_down" => (scroll + half).min(last),
            "view.top" => 0,
            "view.bottom" => last,
            _ => scroll,
        };
    }

    /// The columns and rows of the status lines at the last draw. Before a
    /// draw, the screen size less the border, the composer, the footer rule
    /// and the footer.
    fn status_area(&self) -> (u16, u16) {
        match self.status_area.get() {
            (0, _) | (_, 0) => (
                self.screen.columns.saturating_sub(2).max(1),
                self.screen.rows.saturating_sub(7).max(1),
            ),
            area => area,
        }
    }

    /// The rows that the draw gives to the status lines: the lines, wrapped.
    pub fn status_rows(&self) -> Vec<String> {
        let (columns, _) = self.status_area();
        let mut rows: Vec<String> = Vec::new();
        let mut messages = false;
        for line in self.status_lines() {
            // One empty row is before each heading, except the first. The
            // lines after `Messages` are messages and never headings.
            if !messages && status::HEADINGS.contains(&line.as_str()) {
                messages = line == "Messages";
                if !rows.is_empty() {
                    rows.push(String::new());
                }
            }
            rows.extend(safety::wrap_to_width(&line, usize::from(columns)));
        }
        rows
    }

    /// The draw tells the rows that it left to the transcript above a band.
    pub fn set_band_transcript(&self, rows: Option<u16>) {
        self.band_transcript.set(rows);
    }

    /// The draw tells the size of the area of the status lines.
    pub fn set_status_area(&self, columns: u16, rows: u16) {
        self.status_area.set((columns, rows));
    }

    /// The first row of the status view that shows, kept in the range.
    pub fn status_scroll(&self) -> usize {
        let (_, rows) = self.status_area();
        let last = self.status_rows().len().saturating_sub(usize::from(rows));
        self.status_scroll.min(last)
    }

    /// The item of the cursor of the viewer of the visible session.
    pub fn viewer_cursor(&self) -> Option<usize> {
        transcript::viewer_cursor(self.on_screen()?)
    }

    fn run_protocol_log(&mut self, id: &str) {
        let viewport = self.protocol_log_viewport_rows();
        let half = (viewport / 2).max(1);
        let ascii = self.settings.ui.ascii;
        match id {
            "view.close" => {
                self.protocol_log.cancel_search();
                self.close_overlay();
            }
            "view.up" => self.protocol_log.move_up(1, viewport, ascii),
            "view.down" => self.protocol_log.move_down(1, viewport, ascii),
            "view.half_up" => self.protocol_log.move_up(half, viewport, ascii),
            "view.half_down" => self.protocol_log.move_down(half, viewport, ascii),
            "view.top" => self.protocol_log.move_top(viewport, ascii),
            "view.bottom" => self.protocol_log.move_bottom(viewport, ascii),
            "view.toggle_item" => self.protocol_log.toggle_item(viewport, ascii),
            "view.next_section" => self.protocol_log.next_section(),
            "view.search" => self.protocol_log.start_search(),
            "view.search_next" => {
                if let Some(matched) = self.protocol_log.search_step(true, viewport, ascii) {
                    if matched {
                        if self.footer_message.as_deref() == Some("No match") {
                            self.footer_message = None;
                        }
                    } else {
                        self.say("No match".to_owned());
                    }
                }
            }
            "view.search_previous" => {
                if let Some(matched) = self.protocol_log.search_step(false, viewport, ascii) {
                    if matched {
                        if self.footer_message.as_deref() == Some("No match") {
                            self.footer_message = None;
                        }
                    } else {
                        self.say("No match".to_owned());
                    }
                }
            }
            "view.copy_item" => {
                if let Some(copy) = self.protocol_log.copy_item(ascii) {
                    self.pending_copy = Some(copy);
                }
            }
            _ => {}
        }
    }

    fn protocol_log_search_key(&mut self, key: Key, now: Instant) {
        if key == Key::ctrl('c') {
            self.protocol_log.cancel_search();
            let armed = self.quit_armed.take();
            self.cancel_or_quit(armed, now);
            return;
        }
        match key.code {
            KeyCode::Esc => self.protocol_log.cancel_search(),
            KeyCode::Backspace => self.protocol_log.search_backspace(),
            KeyCode::Enter => {
                let viewport = self.protocol_log_viewport_rows();
                let ascii = self.settings.ui.ascii;
                match self.protocol_log.confirm_search(viewport, ascii) {
                    Ok(true) => {
                        if self.footer_message.as_deref() == Some("No match") {
                            self.footer_message = None;
                        }
                    }
                    Ok(false) => {}
                    Err(()) => {
                        self.say("No match".to_owned());
                    }
                }
            }
            KeyCode::Char(ch) if !key.modifiers.ctrl && !key.modifiers.alt => {
                self.protocol_log.search_push(ch);
            }
            _ => {}
        }
    }
}

/// The action with `id`. The ID is one of the registry.
fn registered(id: &str) -> &'static Action {
    action::action(id).expect("the action is in the registry")
}

/// Whether a live session still works: it is not idle, or it has a queued
/// prompt.
fn works(session: &Session) -> bool {
    session.activity() != Activity::Idle
        || !session.queue.is_empty()
        || session.running_shell().is_some()
}

/// The footer message when the stash cannot take a draft.
const STASH_FULL: &str = "Stash is full · send or clear the draft first";

/// The text of a suggestion that has only text blocks and not only white space.
fn usable_suggestion(suggestion: &PromptContent) -> Option<String> {
    let mut text = String::new();
    for block in suggestion {
        match block {
            ContentBlock::Text(part) => text.push_str(part),
            _ => return None,
        }
    }
    (!text.trim().is_empty()).then_some(text)
}

/// The submitted-text summary of a queued prompt when it is sent later.
fn submitted_text(content: &[ContentBlock], draft: Option<&Draft>) -> String {
    if let Some(draft) = draft {
        composer::remove_invisible(&draft.entry_text()).0
    } else {
        content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

/// `true` for a command that sends a session setup request.
fn is_setup(command: &ModelCommand) -> bool {
    match command {
        ModelCommand::Retry(inner) => is_setup(inner),
        _ => matches!(
            command,
            ModelCommand::NewSession { .. }
                | ModelCommand::OpenSession { .. }
                | ModelCommand::ReopenSession { .. }
                | ModelCommand::ForkSession { .. }
        ),
    }
}

/// The live session that `command` targets, if any.
fn command_session(command: &ModelCommand) -> Option<&SessionId> {
    match command {
        ModelCommand::Prompt { session, .. }
        | ModelCommand::SendNow { session, .. }
        | ModelCommand::SetTitle { session, .. }
        | ModelCommand::SetOption { session, .. }
        | ModelCommand::CloseSession(session)
        | ModelCommand::Interrupt(session)
        | ModelCommand::CancelToolCall { session, .. }
        | ModelCommand::CancelTerminal { session, .. } => Some(session),
        ModelCommand::Retry(inner) => command_session(inner),
        ModelCommand::NewSession { .. }
        | ModelCommand::OpenSession { .. }
        | ModelCommand::ReopenSession { .. }
        | ModelCommand::ForkSession { .. }
        | ModelCommand::DeleteSession(_)
        | ModelCommand::ArchiveSession(_)
        | ModelCommand::UnarchiveSession(_)
        | ModelCommand::ListSessions { .. }
        | ModelCommand::SetProvider { .. }
        | ModelCommand::ListProviders
        | ModelCommand::DisableProvider(_)
        | ModelCommand::AnswerPermission { .. }
        | ModelCommand::AnswerQuestion { .. }
        | ModelCommand::Authenticate { .. }
        | ModelCommand::CancelAuthenticate
        | ModelCommand::Logout
        | ModelCommand::SetMcpServers(_)
        | ModelCommand::SetLoginHold { .. } => None,
    }
}

/// Rewrite a session-scoped command to target `new_session` when reopening fell
/// back to a fresh session.
fn retarget_session_command(command: ModelCommand, new_session: &SessionId) -> ModelCommand {
    match command {
        ModelCommand::Prompt {
            prompt, content, ..
        } => ModelCommand::Prompt {
            session: new_session.clone(),
            prompt,
            content,
        },
        ModelCommand::SendNow {
            prompt, content, ..
        } => ModelCommand::SendNow {
            session: new_session.clone(),
            prompt,
            content,
        },
        ModelCommand::SetTitle { title, .. } => ModelCommand::SetTitle {
            session: new_session.clone(),
            title,
        },
        ModelCommand::SetOption { option, value, .. } => ModelCommand::SetOption {
            session: new_session.clone(),
            option,
            value,
        },
        other => other,
    }
}

/// The footer text for a request that the agent ended while it waited.
fn withdrawn_text(request: &PendingRequest) -> &'static str {
    match request.kind {
        model::RequestKind::Question(_) => elicitation::WITHDRAWN,
        model::RequestKind::Permission { .. } => permission::WITHDRAWN,
    }
}
