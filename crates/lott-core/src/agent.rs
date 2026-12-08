//! The port to an agent.
//!
//! An adapter implements [`AgentPort`] for one protocol version. The types here
//! hold no protocol type, so a new protocol version changes only its adapter.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::diagnostics::LogEntry;
use crate::model::{
    FormValue, LocalId, PendingRequest, PromptContent, PromptId, RequestId, SessionEvent,
    SessionId, TerminalId, ToolCallId,
};
use crate::settings::Protocol;

/// The command that starts the agent: a program, its arguments and environment
/// entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentCommand {
    /// A program name without `/` is found in `PATH`.
    pub program: OsString,
    /// Each argument goes to the program without change and without a shell.
    pub args: Vec<OsString>,
    /// Environment entries added to the environment of `lott`.
    pub env: BTreeMap<String, String>,
    /// The ACP version that `lott` asks the agent for.
    pub protocol: Protocol,
}

/// The port to an agent.
pub trait AgentPort {
    /// Start the agent and its handshake, and return at once.
    ///
    /// The adapter sends each [`AgentEvent`] to `events`. It starts the agent
    /// one time only, also after a failure or an exit. To start the agent
    /// again, the client stops the link and calls `connect` again.
    fn connect(
        &self,
        command: AgentCommand,
        events: Box<dyn Fn(AgentEvent) + Send>,
    ) -> Box<dyn AgentLink>;
}

/// A started connection to an agent.
pub trait AgentLink {
    /// Give a command to the adapter. The adapter sends it when the agent
    /// can take it, and drops it when the agent does not have the ability.
    fn send(&self, command: ModelCommand);

    /// Stop the agent. Return only after the agent process stops.
    fn stop(self: Box<Self>);
}

/// A command of the model to the agent. The adapter maps it to its protocol.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelCommand {
    /// Make a session.
    NewSession {
        /// The local ID of the starting session. The events for this
        /// request name it.
        local: LocalId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
    },
    /// Open a stored session, with its history when the agent can give it.
    OpenSession {
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
    },
    /// Reopen the visible session after an agent restart or terminal login:
    /// prefers `session/resume`, then `session/load`.
    ReopenSession {
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
    },
    /// Make a session with a copy of the conversation of a session.
    ForkSession {
        /// The local ID of the starting session of the fork.
        local: LocalId,
        id: SessionId,
        cwd: PathBuf,
        additional_directories: Vec<PathBuf>,
        /// The cursor of the source where the fork ends. `None`: the whole session.
        cursor: Option<crate::model::CursorId>,
    },
    /// Replace the MCP servers that the adapter sends in each setup request.
    /// The model sends it before the first setup request of a connection and
    /// after a change of the servers.
    SetMcpServers(Vec<crate::mcp::McpServer>),
    /// Close a live session. Its waiting requests get a cancel first.
    ///
    /// When the agent can close sessions, the session leaves at the result.
    /// If not, the adapter cancels a busy turn and drops the session at once.
    CloseSession(SessionId),
    /// Delete a stored session.
    DeleteSession(SessionId),
    /// Archive a session. A live session leaves the live set at the result.
    ArchiveSession(SessionId),
    /// Put an archived session back.
    UnarchiveSession(SessionId),
    /// Set one provider of the agent.
    SetProvider {
        id: String,
        provider: crate::settings::Provider,
    },
    /// Ask for the providers of the agent.
    ListProviders,
    /// Disable one provider until the agent restarts.
    DisableProvider(String),
    /// Ask for the stored sessions. With `archived`, ask for the archived
    /// sessions only. Each page of one list has the same `archived`.
    ListSessions {
        cwd: Option<PathBuf>,
        cursor: Option<String>,
        archived: bool,
    },
    SetTitle {
        session: SessionId,
        title: String,
    },
    /// Set the value of a config option.
    SetOption {
        session: SessionId,
        option: String,
        value: OptionValue,
    },
    /// Send a prompt. The adapter holds it while a turn of the session runs.
    Prompt {
        session: SessionId,
        prompt: PromptId,
        content: PromptContent,
    },
    /// Send a prompt into a busy session, in the best way that the agent has.
    SendNow {
        session: SessionId,
        prompt: PromptId,
        content: PromptContent,
    },
    /// Interrupt the turn of a session.
    Interrupt(SessionId),
    /// Stop one tool call that the agent lets `lott` stop.
    CancelToolCall {
        session: SessionId,
        tool_call: ToolCallId,
    },
    /// Stop one display terminal that the agent lets `lott` stop.
    CancelTerminal {
        session: SessionId,
        terminal: TerminalId,
    },
    /// Answer a permission request. `None` cancels it.
    AnswerPermission {
        request: RequestId,
        option: Option<String>,
    },
    AnswerQuestion {
        request: RequestId,
        answer: QuestionAnswer,
    },
    /// Log in with an agent method.
    Authenticate {
        method: String,
    },
    /// Cancel the pending login request.
    CancelAuthenticate,
    Logout,
    /// Replay a command once after a successful login. A `-32000` error to
    /// this request reports `retry: true` on [`AgentEvent::LoginNeeded`].
    Retry(Box<ModelCommand>),
    /// Tell the adapter whether a login is in progress so queued/held prompts
    /// stay unsent until login ends. Sends no protocol message.
    SetLoginHold {
        /// `true` while the login view, confirmation dialog, login request, or
        /// login command is active.
        active: bool,
        /// When `active` becomes `false`, whether held prompts should drain
        /// immediately (false when dismissing a `-32000` login view without
        /// authenticating).
        resume: bool,
    },
}

/// The new value of a config option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionValue {
    /// The ID of a value of a select option.
    Select(String),
    Boolean(bool),
}

/// The answer to a question.
#[derive(Clone, Debug, PartialEq)]
pub enum QuestionAnswer {
    /// The user sends the form with these values, in the order of the fields.
    Form(Vec<(String, FormValue)>),
    /// The user accepts the URL.
    AcceptUrl,
    Decline,
    Cancel,
}

/// What the agent can do. The adapter reads it from the handshake.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    pub list_sessions: bool,
    /// The agent can open a stored session with its history.
    pub load_session: bool,
    pub resume_session: bool,
    pub close_session: bool,
    pub delete_session: bool,
    pub fork_session: bool,
    pub rename_session: bool,
    pub additional_directories: bool,
    pub logout: bool,
    pub image_prompt: bool,
    pub audio_prompt: bool,
    pub embedded_context: bool,
    pub steering: bool,
    /// The agent accepts `stdio` MCP servers. In v1 every agent does.
    pub mcp_stdio: bool,
    /// The agent accepts `http` MCP servers.
    pub mcp_http: bool,
    /// The agent accepts `sse` MCP servers. Only in v1.
    pub mcp_sse: bool,
    /// The agent can archive and put back a session.
    pub archive: bool,
    /// The agent has providers that the client can set, list and disable.
    pub providers: bool,
    /// The agent offers no sessions. `lott` then starts none.
    pub no_sessions: bool,
}

/// A way to log in to the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthMethod {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: AuthKind,
}

/// How a login runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthKind {
    /// The agent does the login when `lott` asks for it.
    Agent,
    /// `lott` runs the agent program with these arguments and environment entries.
    Terminal {
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    /// `lott` runs `command` with these arguments and environment entries.
    LegacyTerminal {
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
}

/// A session that the agent stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredSession {
    pub id: SessionId,
    pub cwd: PathBuf,
    pub title: Option<String>,
    pub updated_at: Option<SystemTime>,
}

/// A provider that the agent reports in `providers/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderInfo {
    pub id: String,
    /// The agent does not allow the client to disable it.
    pub required: bool,
    /// The API type and the base URL in effect. `None`: the provider is disabled.
    pub current: Option<(String, String)>,
}

/// A change of the connection that the adapter reports.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentEvent {
    /// The handshake succeeded.
    Connected {
        /// The name of the agent for the user.
        name: String,
    },
    /// The connection failed. No event comes after a failure.
    Failed(AgentFailure),
    /// A change of the sessions.
    Session(SessionEvent),
    /// What the agent reported about itself. It comes before `Connected`.
    Handshake(crate::status::HandshakeInfo),
    /// What the agent can do and how to log in. It comes before `Connected`.
    Abilities {
        abilities: Abilities,
        auth_methods: Vec<AuthMethod>,
    },
    /// A request of the connection, not of a session, waits for the user.
    RequestWaiting(PendingRequest),
    /// The request of the connection with this ID no longer waits.
    RequestEnded(RequestId),
    /// The URL question of the connection with this ID is complete.
    QuestionComplete(RequestId),
    /// The agent needs a login (JSON-RPC error `-32000`).
    LoginNeeded {
        /// The command that failed with `-32000`, to replay once after login.
        command: Option<Box<ModelCommand>>,
        /// `true` when the failing request was already a post-login retry.
        retry: bool,
    },
    /// The `authenticate` request succeeded.
    Authenticated,
    /// The `authenticate` request failed with an error for the user.
    AuthFailed(String),
    /// The `logout` request succeeded.
    LoggedOut,
    /// The `logout` request failed with an error for the user.
    LogoutFailed(String),
    /// A request of `lott` failed. The text is for the user.
    Error(String),
    /// A request of `lott` for a session failed. The text is for the user. The
    /// timeline of a live session also gets an error note with it.
    SessionError { session: SessionId, text: String },
    /// A short message for the user, such as a result of an action.
    Message(String),
    /// The stored sessions that the agent listed, and the cursor of the next page.
    SessionList {
        sessions: Vec<StoredSession>,
        next_cursor: Option<String>,
    },
    /// A `session/list` request failed. The text is for the user.
    SessionListFailed(String),
    /// The providers that the agent listed.
    ProviderList(Vec<ProviderInfo>),
    /// A `providers/list` request failed. The text is for the user.
    ProviderListFailed(String),
    /// A `providers/set` request failed. The text is for the user.
    ProviderSetFailed { id: String, text: String },
    /// The agent disabled a provider.
    ProviderDisabled,
    /// The agent deleted the stored session, or no longer has it.
    SessionDeleted(SessionId),
    /// The agent archived the session, or no longer has it.
    SessionArchived(SessionId),
    /// The agent put the session back (`found`), or no longer has it.
    SessionUnarchived { id: SessionId, found: bool },
    /// The agent set the title of a session, live or stored.
    TitleSet {
        session: SessionId,
        title: Option<String>,
    },
    /// One bounded protocol log entry for the in-memory log.
    LogEntry(Box<LogEntry>),
    /// One line of standard error from the agent.
    ErrorLine(String),
    /// A fault opening or writing the log file.
    LogFileFault(String),
}

/// A failure of the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentFailure {
    pub kind: FailureKind,
    /// The last lines of the error output of the agent, the oldest first.
    pub error_output: Vec<String>,
}

/// The kind of a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// The agent process did not start.
    Start {
        program: String,
        /// The error of the system.
        error: String,
        /// `true` when the program did not exist (`NotFound`).
        not_found: bool,
    },
    /// The agent did not complete the handshake.
    Handshake {
        /// The cause for the user.
        cause: String,
    },
    /// The agent process exited or closed its output.
    Exit(ProcessEnd),
    /// A registry agent that cannot run on this system.
    NotAvailable { reasons: Vec<String> },
}

impl fmt::Display for FailureKind {
    /// The failure for the user: the summary line of the screen and of a note.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FailureKind::Start { program, error, .. } => {
                write!(f, "Agent failed to start: {program}: {error}")
            }
            FailureKind::Handshake { cause } => write!(f, "Handshake failed: {cause}"),
            FailureKind::Exit(end) => write!(f, "Agent exited: {end}"),
            FailureKind::NotAvailable { .. } => write!(f, "Agent failed to start"),
        }
    }
}

/// How a process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessEnd {
    /// The process exited with a status.
    Status(i32),
    /// A signal stopped the process.
    Signal(i32),
}

impl fmt::Display for ProcessEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProcessEnd::Status(status) => write!(f, "status {status}"),
            ProcessEnd::Signal(signal) => write!(f, "signal {signal}"),
        }
    }
}

/// The state of the connection to the agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    /// No agent has been selected yet (the agent picker is open).
    Unselected,
    /// The handshake has not ended.
    #[default]
    Connecting,
    Connected {
        name: String,
    },
    Failed(AgentFailure),
}

impl Connection {
    /// Start a new connection, after a failure too.
    pub(crate) fn restart(&mut self) {
        *self = Connection::Connecting;
    }

    pub(crate) fn update(&mut self, event: AgentEvent) {
        // A failure stays. The first failure tells the cause.
        if matches!(self, Connection::Failed(_)) {
            return;
        }
        *self = match event {
            AgentEvent::Connected { name } => Connection::Connected {
                name: safe_text(&name),
            },
            AgentEvent::Failed(failure) => Connection::Failed(safe_failure(failure)),
            _ => return,
        };
    }
}

/// Replace each control character, so that agent text cannot control the terminal.
pub fn safe_text(text: &str) -> String {
    crate::safety::clean_single_line(text, crate::safety::TextPlace::Plain)
}

fn safe_failure(failure: AgentFailure) -> AgentFailure {
    let kind = match failure.kind {
        FailureKind::Start {
            program,
            error,
            not_found,
        } => FailureKind::Start {
            program: safe_text(&program),
            error: safe_text(&error),
            not_found,
        },
        FailureKind::Handshake { cause } => FailureKind::Handshake {
            cause: safe_text(&cause),
        },
        exit @ FailureKind::Exit(_) => exit,
        FailureKind::NotAvailable { reasons } => FailureKind::NotAvailable {
            reasons: reasons.iter().map(|r| safe_text(r)).collect(),
        },
    };
    AgentFailure {
        kind,
        error_output: failure.error_output.iter().map(|l| safe_text(l)).collect(),
    }
}
