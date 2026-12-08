//! The ACP v2 connection as a machine with no input or output of its own:
//! lines and commands in, lines and model events out.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::SystemTime;

use agent_client_protocol::v2::schema::ErrorCode;
use lott_core::diagnostics::{Direction, EntryKind, IgnoreReason, ResponseOutcome, WireItem};
use lott_core::model::{
    ChildState, CompactionUpdate, ConfigOption, ContextUse, Field, LocalId, MessageKind, Note,
    NoteKind, Notice, PendingRequest, Plan, PromptContent, PromptId, Question, QuestionMode,
    ReportedState, RequestDetails, RequestId, RequestKind, SessionEvent, SessionId,
    SessionMessageUpdate, SessionUpdate, StopReason, SubagentUpdate, TerminalExit, TerminalId,
    TerminalUpdate, ToolCallId, ToolCallUpdate, ToolStatus, TurnError, timeline_prompt_content,
};
use lott_core::{
    Abilities, AgentEvent, AuthKind, AuthMethod, HandshakeInfo, McpServer, ModelCommand,
    OptionValue, QuestionAnswer,
};
use serde_json::{Value, json};

use super::read;
use super::write;
use crate::local_clock;
use crate::v1::machine::{
    child_state, compaction_status, cost, error_text, id_text, stored_session, suggestion,
    token_use,
};
use crate::v1::read::{self as shared, Object, has_object, list, object, patch, string, text};
use crate::v1::write as shared_write;

/// The footer message after the agent refused to stop a tool call.
pub const CANNOT_STOP_TOOL_CALL: &str = "The agent cannot stop this tool call";
/// The footer message after the agent refused to stop a terminal.
pub const CANNOT_STOP_TERMINAL: &str = "The agent cannot stop this terminal";
/// The cause of a prompt that a cancel dropped.
pub const CANCELLED: &str = "Cancelled";

/// One result of the machine.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    /// A line to write to the agent.
    Line(String),
    /// A change for the model.
    Event(AgentEvent),
    /// A line that `lott` ignored, in full or in part. The protocol log marks it.
    Ignored(String),
    /// The handshake failed, with the cause for the user.
    HandshakeFailed(String),
    /// The agent selected ACP v1. `lott` starts the agent again for v1.
    Downgrade,
}

/// The state of one ACP v2 connection.
#[derive(Debug)]
pub struct Machine {
    program: String,
    next_id: u64,
    connected: bool,
    pending: HashMap<u64, InFlight>,
    /// The pending requests that `lott` cancelled with `$/cancel_request`.
    cancelled: HashSet<u64>,
    abilities: Abilities,
    auth_methods: Vec<AuthMethod>,
    sessions: HashMap<SessionId, Known>,
    /// The requests of the agent that wait for the user, in their order.
    waiting: Vec<Waiting>,
    /// The URL questions that the user accepted and that the agent did not
    /// complete: the elicitation ID, the request and the session.
    accepted: Vec<(String, RequestId, Option<SessionId>)>,
    out: Vec<Output>,
    wire: Vec<WireItem>,
    /// The message in work lost a part.
    flawed: bool,
    last_list_id: Option<u64>,
    /// While a login is in progress, the prompts wait here.
    login_hold: bool,
    held: Vec<(ModelCommand, bool)>,
    /// The `data` of the error response in work.
    error_data: Option<Value>,
    /// The MCP servers of the configuration, in the order of the file.
    mcp_servers: Vec<McpServer>,
    /// The note for the setup request in work: the agent rejected the servers.
    rejection: Option<String>,
}

#[derive(Debug)]
struct InFlight {
    method: String,
    kind: Pending,
    /// The command to replay if the agent answers with `-32000`.
    command: Option<ModelCommand>,
    retry: bool,
    /// The names of the servers in a setup request, and its `params`.
    servers: Vec<String>,
    params: Option<Value>,
    /// The note of a request that follows a rejection of the servers.
    rejection: Option<String>,
}

#[derive(Debug)]
enum Pending {
    Initialize,
    Setup {
        local: Option<LocalId>,
        cwd: PathBuf,
        additional: Vec<PathBuf>,
    },
    /// `session/resume` with a replay.
    Open(SessionId),
    Prompt {
        session: SessionId,
        prompt: PromptId,
        content: PromptContent,
        /// The session was not idle when `lott` sent the prompt.
        busy: bool,
    },
    SetOption {
        session: SessionId,
        option: String,
        value: OptionValue,
    },
    List,
    /// `providers/set`, with the provider ID.
    SetProvider(String),
    ListProviders,
    DisableProvider,
    Login,
    Logout,
    Close(SessionId),
    Delete(SessionId),
    /// `session/archive`. A live session leaves at the result.
    Archive(SessionId),
    /// `session/unarchive`.
    Unarchive(SessionId),
    Title {
        session: SessionId,
        title: String,
        live: bool,
    },
    CancelToolCall(SessionId),
    CancelTerminal(SessionId),
}

impl Pending {
    /// The live session that owns the request.
    fn owner(&self) -> Option<&SessionId> {
        match self {
            Pending::Open(session)
            | Pending::Prompt { session, .. }
            | Pending::SetOption { session, .. }
            | Pending::CancelToolCall(session)
            | Pending::CancelTerminal(session)
            | Pending::Title {
                session,
                live: true,
                ..
            } => Some(session),
            Pending::Initialize
            | Pending::Setup { .. }
            | Pending::List
            | Pending::SetProvider(_)
            | Pending::ListProviders
            | Pending::DisableProvider
            | Pending::Login
            | Pending::Logout
            | Pending::Close(_)
            | Pending::Delete(_)
            | Pending::Archive(_)
            | Pending::Unarchive(_)
            | Pending::Title { live: false, .. } => None,
        }
    }
}

/// What the machine knows of a session.
#[derive(Debug)]
struct Known {
    parent: Option<SessionId>,
    /// Updates are history until `replay_complete` or the response.
    history: bool,
    /// One or more updates of the history arrived.
    replayed: bool,
    closing: bool,
    /// The state that the agent reported last.
    state: ReportedState,
    /// The agent lets `lott` cancel this child session.
    can_cancel: bool,
    /// The status of each tool call, and whether the agent lets `lott` stop it.
    calls: HashMap<ToolCallId, (ToolStatus, bool)>,
    /// Each display terminal: it ended, and the agent lets `lott` stop it.
    terminals: HashMap<TerminalId, (bool, bool)>,
}

impl Default for Known {
    fn default() -> Self {
        Known {
            parent: None,
            history: false,
            replayed: false,
            closing: false,
            state: ReportedState::Idle,
            can_cancel: false,
            calls: HashMap::new(),
            terminals: HashMap::new(),
        }
    }
}

#[derive(Debug)]
struct Waiting {
    raw: Value,
    id: RequestId,
    method: String,
    session: Option<SessionId>,
    kind: WaitingKind,
}

#[derive(Debug)]
enum WaitingKind {
    Permission { options: Vec<String> },
    Question { elicitation: Option<String> },
}

/// Wire metadata of one received line.
struct Received {
    kind: EntryKind,
    method: Option<String>,
    session_update: Option<String>,
    request_id: Option<String>,
    text: String,
    ignored: Option<IgnoreReason>,
}

fn code(code: ErrorCode) -> i64 {
    i64::from(i32::from(code))
}

impl Machine {
    /// A machine before the handshake. `program` is the file name of the
    /// agent program. It is the name of an agent that gives no name.
    pub fn new(program: &str) -> Self {
        Machine {
            program: program.to_owned(),
            next_id: 1,
            connected: false,
            pending: HashMap::new(),
            cancelled: HashSet::new(),
            abilities: Abilities::default(),
            auth_methods: Vec::new(),
            sessions: HashMap::new(),
            waiting: Vec::new(),
            accepted: Vec::new(),
            out: Vec::new(),
            wire: Vec::new(),
            flawed: false,
            last_list_id: None,
            login_hold: false,
            held: Vec::new(),
            error_data: None,
            mcp_servers: Vec::new(),
            rejection: None,
        }
    }

    /// Take the wire items recorded since the previous call, in order.
    pub fn take_wire(&mut self) -> Vec<WireItem> {
        std::mem::take(&mut self.wire)
    }

    /// Start the handshake: the `initialize` request.
    pub fn start(&mut self) -> Vec<Output> {
        self.request("initialize", write::initialize(), Pending::Initialize);
        self.take()
    }

    /// Apply one line of the agent output.
    pub fn receive(&mut self, line: &str) -> Vec<Output> {
        self.flawed = false;
        let wire_pos = self.wire.len();
        let time = SystemTime::now();
        let received = self.message(line);
        let ignored = received
            .ignored
            .or_else(|| self.flawed.then_some(IgnoreReason::ItemDropped));
        if ignored.is_some() {
            self.out.push(Output::Ignored(line.to_owned()));
        }
        let item = WireItem::Message {
            time,
            local_time: local_clock(time),
            direction: Direction::Receive,
            kind: received.kind,
            method: received.method,
            session_update: received.session_update,
            request_id: received.request_id,
            size: line.len(),
            text: received.text,
            ignored,
        };
        self.wire.insert(wire_pos, item);
        self.take()
    }

    /// Apply one command of the model. Before the handshake ends, a command
    /// has no effect.
    pub fn command(&mut self, command: ModelCommand) -> Vec<Output> {
        if self.connected {
            self.order(command, false);
        }
        self.take()
    }

    fn take(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.out)
    }

    fn message(&mut self, line: &str) -> Received {
        let received = |kind, ignored| Received {
            kind,
            method: None,
            session_update: None,
            request_id: None,
            text: line.to_owned(),
            ignored,
        };
        let invalid = || received(EntryKind::InvalidLine, Some(IgnoreReason::InvalidLine));
        let Ok(mut root) = serde_json::from_str::<Value>(line) else {
            return invalid();
        };
        // A batch: one error, and no message of it applies.
        if root.is_array() {
            self.respond_error(&Value::Null, None, ErrorCode::InvalidRequest, None);
            return invalid();
        }
        let Some(message) = root.as_object() else {
            return invalid();
        };
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return invalid();
        }
        let params = match message.get("params") {
            None | Some(Value::Null) => None,
            Some(params) => Some(params),
        };
        match (message.get("method"), message.get("id")) {
            (Some(Value::String(method)), Some(Value::Null)) => {
                self.respond_error(&Value::Null, Some(method), ErrorCode::InvalidRequest, None);
                Received {
                    method: Some(method.clone()),
                    ..received(EntryKind::Request, Some(IgnoreReason::Malformed))
                }
            }
            (Some(Value::String(method)), Some(id @ (Value::Number(_) | Value::String(_)))) => {
                let method_name = method.clone();
                let request_id = id_text(id);
                let ignored = self.agent_request(id.clone(), method, params);
                Received {
                    method: Some(method_name),
                    request_id,
                    ..received(EntryKind::Request, ignored)
                }
            }
            (Some(Value::String(method)), None) => {
                let method_name = method.clone();
                let session_update = (method == "session/update").then(|| {
                    params
                        .and_then(Value::as_object)
                        .and_then(|p| object(p, "update"))
                        .and_then(|u| string(u, "sessionUpdate"))
                });
                let ignored = self.notification(method, params);
                Received {
                    method: Some(method_name),
                    session_update: session_update.flatten(),
                    ..received(EntryKind::Notification, ignored)
                }
            }
            (None, Some(id)) if message.contains_key("result") || message.contains_key("error") => {
                let request_id = id_text(id);
                let outcome = match message.get("error") {
                    Some(error) => Err(shared::error(error)),
                    None => Ok(message.get("result").unwrap_or(&Value::Null)),
                };
                let kind = EntryKind::Response(match &outcome {
                    Ok(_) => ResponseOutcome::Ok,
                    Err(error) => ResponseOutcome::Error(error.code),
                });
                let ok = outcome.is_ok();
                self.error_data = message.get("error").and_then(|e| e.get("data")).cloned();
                let (method, ignored) = self.response(id, outcome);
                let text = if method.as_deref() == Some("initialize")
                    && ok
                    && redact_initialize_response(&mut root)
                {
                    root.to_string()
                } else {
                    line.to_owned()
                };
                Received {
                    kind,
                    method,
                    session_update: None,
                    request_id,
                    text,
                    ignored,
                }
            }
            _ => invalid(),
        }
    }

    // The messages that `lott` sends.

    fn record_sent(
        &mut self,
        kind: EntryKind,
        method: Option<&str>,
        id: Option<String>,
        line: &str,
    ) {
        let time = SystemTime::now();
        self.wire.push(WireItem::Message {
            time,
            local_time: local_clock(time),
            direction: Direction::Send,
            kind,
            method: method.map(str::to_owned),
            session_update: None,
            request_id: id,
            size: line.len(),
            text: crate::redact_sent_line(line),
            ignored: None,
        });
    }

    fn request(&mut self, method: &str, params: Value, pending: Pending) -> u64 {
        self.request_tracked(method, params, pending, None, false)
    }

    fn request_tracked(
        &mut self,
        method: &str,
        params: Value,
        kind: Pending,
        command: Option<ModelCommand>,
        retry: bool,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let line =
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string();
        self.record_sent(
            EntryKind::Request,
            Some(method),
            Some(id.to_string()),
            &line,
        );
        self.out.push(Output::Line(line));
        let method = method.to_owned();
        self.pending.insert(
            id,
            InFlight {
                method,
                kind,
                command,
                retry,
                servers: Vec::new(),
                params: None,
                rejection: None,
            },
        );
        id
    }

    /// Send a setup request with the servers that the agent accepts.
    fn request_setup(
        &mut self,
        method: &str,
        params: impl FnOnce(&Abilities, &[Value]) -> Value,
        kind: Pending,
        command: ModelCommand,
        retry: bool,
    ) {
        let (wire, names) = shared_write::mcp_servers(2, &self.abilities, &self.mcp_servers);
        let params = params(&self.abilities, &wire);
        let id = self.request_tracked(method, params.clone(), kind, Some(command), retry);
        if let Some(in_flight) = self.pending.get_mut(&id) {
            in_flight.servers = names;
            in_flight.params = Some(params);
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        let line = json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string();
        self.record_sent(EntryKind::Notification, Some(method), None, &line);
        self.out.push(Output::Line(line));
    }

    fn respond(&mut self, id: &Value, method: Option<&str>, result: Value) {
        let line = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        let kind = EntryKind::Response(ResponseOutcome::Ok);
        self.record_sent(kind, method, id_text(id), &line);
        self.out.push(Output::Line(line));
    }

    fn respond_error(
        &mut self,
        id: &Value,
        method: Option<&str>,
        error: ErrorCode,
        data: Option<Value>,
    ) {
        let code = code(error);
        let mut error = json!({ "code": code, "message": shared_write::error_name(code) });
        if let Some(data) = data {
            error["data"] = data;
        }
        let line = json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string();
        let kind = EntryKind::Response(ResponseOutcome::Error(code));
        self.record_sent(kind, method, id_text(id), &line);
        self.out.push(Output::Line(line));
    }

    fn event(&mut self, event: AgentEvent) {
        self.out.push(Output::Event(event));
    }

    fn session_event(&mut self, event: SessionEvent) {
        self.event(AgentEvent::Session(event));
    }

    /// An update of a session. An update in the history has no time.
    fn update(&mut self, session: &SessionId, update: SessionUpdate) {
        let history = match self.sessions.get_mut(session) {
            Some(known) if known.history => {
                known.replayed = true;
                true
            }
            _ => false,
        };
        self.session_event(SessionEvent::Update {
            session: session.clone(),
            time: (!history).then(SystemTime::now),
            update,
        });
    }

    // The responses to the requests of `lott`.

    fn response(
        &mut self,
        id: &Value,
        outcome: Result<&Value, TurnError>,
    ) -> (Option<String>, Option<IgnoreReason>) {
        let Some((id, in_flight)) = id.as_u64().and_then(|id| self.pending.remove_entry(&id))
        else {
            return (None, Some(IgnoreReason::UnknownResponse));
        };
        let InFlight {
            method,
            kind: pending,
            command,
            retry,
            servers,
            params,
            rejection,
        } = in_flight;
        let cancelled = self.cancelled.remove(&id);
        if pending
            .owner()
            .is_some_and(|session| !self.sessions.contains_key(session))
        {
            return (Some(method), Some(IgnoreReason::UnknownResponse));
        }
        if cancelled
            && matches!(&outcome, Err(error) if error.code == code(ErrorCode::RequestCancelled))
        {
            return (Some(method), None);
        }
        // The error -32002 to a request of a ready session: the agent lost it.
        if let Err(error) = &outcome
            && error.code == code(ErrorCode::ResourceNotFound)
            && !matches!(pending, Pending::Open(_))
            && let Some(session) = pending.owner()
            && self
                .sessions
                .get(session)
                .is_some_and(|known| known.parent.is_none())
        {
            let id = session.clone();
            self.cancel_waiting(|waiting| waiting.session.as_ref() == Some(&id));
            self.forget(&id);
            self.session_event(SessionEvent::Lost { id });
            return (Some(method), None);
        }
        // The agent rejects the servers: send the request again with none.
        if let Err(error) = &outcome
            && error.code == code(ErrorCode::InvalidParams)
            && !servers.is_empty()
            && matches!(pending, Pending::Setup { .. } | Pending::Open(_))
            && let Some(mut params) = params
        {
            params["mcpServers"] = json!([]);
            let text = format!(
                "The agent rejected the MCP servers: {}. {}",
                servers.join(", "),
                shared_write::error_text(error.code, &error.message)
            );
            let again = self.request_tracked(&method, params, pending, command, retry);
            if let Some(in_flight) = self.pending.get_mut(&again) {
                in_flight.rejection = Some(lott_core::safe_text(&text));
            }
            return (Some(method), None);
        }
        self.rejection = rejection;
        match pending {
            Pending::Initialize => self.handshake(outcome),
            Pending::Setup {
                local,
                cwd,
                additional,
            } => self.setup(outcome, local, cwd, additional, command, retry),
            Pending::Open(session) => self.opened(&session, outcome, command, retry),
            Pending::Prompt {
                session,
                prompt,
                content,
                busy,
            } => self.prompt_result(&session, prompt, content, busy, outcome, command, retry),
            Pending::SetOption {
                session,
                option,
                value,
            } => {
                let outcome = match outcome {
                    Ok(result) => Ok(result
                        .get("configOptions")
                        .map(|options| self.options(options).unwrap_or_default())),
                    Err(error) => {
                        self.login_need(&error, command, retry);
                        Err(shared_write::error_text(error.code, &error.message))
                    }
                };
                self.update(
                    &session,
                    SessionUpdate::OptionSet {
                        option,
                        value,
                        outcome,
                    },
                );
            }
            Pending::List => {
                if self.last_list_id == Some(id) {
                    self.last_list_id = None;
                    match outcome {
                        Ok(result) => self.list(result),
                        Err(error) => {
                            let text = shared_write::error_text(error.code, &error.message);
                            self.event(AgentEvent::SessionListFailed(text));
                            self.login_need(&error, command, retry);
                        }
                    }
                }
            }
            Pending::Login => match outcome {
                Ok(_) => {
                    self.login_hold = false;
                    self.event(AgentEvent::Authenticated);
                    self.send_held();
                }
                Err(error) => {
                    let text = shared_write::error_text(error.code, &error.message);
                    self.event(AgentEvent::AuthFailed(text));
                }
            },
            Pending::SetProvider(provider) => {
                if let Err(error) = outcome {
                    let text = shared_write::error_text(error.code, &error.message);
                    self.event(AgentEvent::ProviderSetFailed { id: provider, text });
                }
            }
            Pending::ListProviders => match outcome {
                Ok(result) => {
                    let mut flawed = false;
                    let rows = crate::providers::read_list(result, &mut flawed);
                    self.flawed |= flawed;
                    self.event(AgentEvent::ProviderList(rows));
                }
                Err(error) => {
                    let text = shared_write::error_text(error.code, &error.message);
                    self.event(AgentEvent::ProviderListFailed(text));
                }
            },
            Pending::DisableProvider => match outcome {
                Ok(_) => self.event(AgentEvent::ProviderDisabled),
                Err(error) => {
                    let text = shared_write::error_text(error.code, &error.message);
                    self.event(AgentEvent::Error(text));
                }
            },
            Pending::Logout => match outcome {
                Ok(_) => self.event(AgentEvent::LoggedOut),
                Err(error) => {
                    let text = shared_write::error_text(error.code, &error.message);
                    self.event(AgentEvent::LogoutFailed(text));
                }
            },
            Pending::Close(session) => {
                let gone = matches!(&outcome, Err(error) if error.code == code(ErrorCode::ResourceNotFound));
                match outcome {
                    Ok(_) => self.closed(&session),
                    Err(_) if gone => self.closed(&session),
                    Err(error) => {
                        if let Some(known) = self.sessions.get_mut(&session) {
                            known.closing = false;
                        }
                        self.failed_or_login(Some(&session), &error, command, retry);
                    }
                }
            }
            Pending::Archive(session) => match outcome {
                Ok(_) => {
                    self.closed(&session);
                    self.event(AgentEvent::SessionArchived(session));
                }
                Err(error) if error.code == code(ErrorCode::ResourceNotFound) => {
                    self.closed(&session);
                    self.event(AgentEvent::SessionArchived(session));
                }
                Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
            },
            Pending::Unarchive(session) => match outcome {
                Ok(_) => self.event(AgentEvent::SessionUnarchived {
                    id: session,
                    found: true,
                }),
                Err(error) if error.code == code(ErrorCode::ResourceNotFound) => {
                    self.event(AgentEvent::SessionUnarchived {
                        id: session,
                        found: false,
                    });
                }
                Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
            },
            Pending::Delete(session) => match outcome {
                Ok(_) => self.event(AgentEvent::SessionDeleted(session)),
                Err(error) if error.code == code(ErrorCode::ResourceNotFound) => {
                    self.event(AgentEvent::SessionDeleted(session));
                }
                Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
            },
            Pending::Title { session, title, .. } => match outcome {
                Ok(result) => {
                    let title = match result.get("title") {
                        Some(Value::String(title)) => Some(title.clone()),
                        Some(Value::Null) => None,
                        _ => Some(title),
                    };
                    self.event(AgentEvent::TitleSet { session, title });
                }
                Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
            },
            Pending::CancelToolCall(session) => {
                self.stop_result(&session, outcome, CANNOT_STOP_TOOL_CALL);
            }
            Pending::CancelTerminal(session) => {
                self.stop_result(&session, outcome, CANNOT_STOP_TERMINAL);
            }
        }
        (Some(method), None)
    }

    /// A success changes nothing: only an update of the agent changes the work.
    fn stop_result(
        &mut self,
        session: &SessionId,
        outcome: Result<&Value, TurnError>,
        refused: &str,
    ) {
        match outcome {
            Ok(_) => {}
            Err(error) if error.code == code(ErrorCode::InvalidParams) => {
                self.event(AgentEvent::SessionError {
                    session: session.clone(),
                    text: refused.to_owned(),
                });
            }
            Err(error) => self.failed(Some(session), &error),
        }
    }

    fn failed_or_login(
        &mut self,
        session: Option<&SessionId>,
        error: &TurnError,
        command: Option<ModelCommand>,
        retry: bool,
    ) {
        self.failed(session, error);
        self.login_need(error, command, retry);
    }

    fn login_need(&mut self, error: &TurnError, command: Option<ModelCommand>, retry: bool) {
        if error.code == code(ErrorCode::AuthRequired) {
            if !retry {
                self.login_hold = true;
            }
            self.event(AgentEvent::LoginNeeded {
                command: command.map(Box::new),
                retry,
            });
        }
    }

    fn failed(&mut self, session: Option<&SessionId>, error: &TurnError) {
        let text = shared_write::error_text(error.code, &error.message);
        self.event(match session {
            Some(session) => AgentEvent::SessionError {
                session: session.clone(),
                text,
            },
            None => AgentEvent::Error(text),
        });
    }

    fn handshake(&mut self, outcome: Result<&Value, TurnError>) {
        let result = match outcome {
            Ok(result) => result,
            Err(error) if error.code == code(ErrorCode::UnsupportedProtocolVersion) => {
                let cause = unsupported(self.error_data.as_ref());
                self.out.push(Output::HandshakeFailed(cause));
                return;
            }
            Err(error) => {
                let cause = format!("error {}: {}", error.code, error.message);
                self.out.push(Output::HandshakeFailed(cause));
                return;
            }
        };
        match result.get("protocolVersion").map(|v| (v, v.as_u64())) {
            Some((_, Some(2))) => {}
            Some((_, Some(1))) => {
                self.out.push(Output::Downgrade);
                return;
            }
            Some((version, Some(_))) => {
                let cause = format!("unsupported protocol version {version}");
                self.out.push(Output::HandshakeFailed(cause));
                return;
            }
            _ => {
                let cause = "invalid initialize response".to_owned();
                self.out.push(Output::HandshakeFailed(cause));
                return;
            }
        }
        let result = result
            .as_object()
            .expect("a result with a version is an object");
        self.connected = true;
        let mut flawed = false;
        self.auth_methods = result
            .get("authMethods")
            .and_then(|methods| list(methods, &mut flawed, read::auth_method))
            .unwrap_or_default();
        self.flawed |= flawed;
        self.abilities = abilities(result);
        let info = object(result, "info");
        let name = info
            .and_then(|info| string(info, "title").or_else(|| string(info, "name")))
            .unwrap_or_else(|| self.program.clone());
        self.event(AgentEvent::Handshake(HandshakeInfo {
            protocol: 2,
            name: info.and_then(|info| string(info, "name")),
            title: info.and_then(|info| string(info, "title")),
            version: info.and_then(|info| string(info, "version")),
        }));
        self.event(AgentEvent::Abilities {
            abilities: self.abilities.clone(),
            auth_methods: self.auth_methods.clone(),
        });
        self.event(AgentEvent::Connected { name });
    }

    /// The result of `session/new` or `session/fork`.
    fn setup(
        &mut self,
        outcome: Result<&Value, TurnError>,
        local: Option<LocalId>,
        cwd: PathBuf,
        additional: Vec<PathBuf>,
        command: Option<ModelCommand>,
        retry: bool,
    ) {
        let result = match outcome {
            Ok(result) => result,
            Err(error) => {
                let login = error.code == code(ErrorCode::AuthRequired);
                let text = shared_write::error_text(error.code, &error.message);
                self.session_event(SessionEvent::SetupFailed { local, text, login });
                self.login_need(&error, command, retry);
                return;
            }
        };
        let Some(id) = result.as_object().and_then(|r| string(r, "sessionId")) else {
            let text = shared_write::error_text(code(ErrorCode::InternalError), "no session ID");
            return self.session_event(SessionEvent::SetupFailed {
                local,
                text,
                login: false,
            });
        };
        let id = SessionId::from(id);
        self.sessions.insert(id.clone(), Known::default());
        let (options, commands) = self.setup_lists(result);
        match local {
            Some(local) => self.session_event(SessionEvent::Started {
                local,
                id: id.clone(),
                cwd,
                additional_directories: additional,
                config_options: options.unwrap_or_default(),
            }),
            None => {
                self.session_event(SessionEvent::Opened {
                    id: id.clone(),
                    cwd,
                    additional_directories: additional,
                });
                if let Some(options) = options {
                    self.update(&id, SessionUpdate::ConfigOptions(options));
                }
            }
        }
        if let Some(commands) = commands {
            self.update(&id, SessionUpdate::Commands(commands));
        }
        self.rejection_note(&id);
    }

    /// Write the note of a setup request that followed a rejection of the
    /// servers, in the session that the second request made.
    fn rejection_note(&mut self, session: &SessionId) {
        if let Some(text) = self.rejection.take() {
            self.update(
                session,
                SessionUpdate::Note(Note {
                    kind: NoteKind::Warning,
                    text,
                }),
            );
        }
    }

    /// The config options and the agent commands of a setup result. `modes`
    /// gives no option in v2.
    fn setup_lists(
        &mut self,
        result: &Value,
    ) -> (
        Option<Vec<ConfigOption>>,
        Option<Vec<lott_core::model::AdvertisedCommand>>,
    ) {
        let Some(result) = result.as_object() else {
            return (None, None);
        };
        let options = result.get("configOptions").and_then(|o| self.options(o));
        let mut flawed = false;
        let commands = result
            .get("availableCommands")
            .and_then(|c| read::commands(c, &mut flawed));
        self.flawed |= flawed;
        (options, commands)
    }

    fn options(&mut self, value: &Value) -> Option<Vec<ConfigOption>> {
        let mut flawed = false;
        let options = list(value, &mut flawed, read::config_option);
        self.flawed |= flawed;
        options
    }

    /// The result of `session/resume`. It ends the history when the agent
    /// sent no `replay_complete`.
    fn opened(
        &mut self,
        session: &SessionId,
        outcome: Result<&Value, TurnError>,
        command: Option<ModelCommand>,
        retry: bool,
    ) {
        match outcome {
            Ok(result) => {
                let (options, commands) = self.setup_lists(result);
                if let Some(options) = options {
                    self.session_event(SessionEvent::Update {
                        session: session.clone(),
                        time: None,
                        update: SessionUpdate::ConfigOptions(options),
                    });
                }
                if let Some(commands) = commands {
                    self.session_event(SessionEvent::Update {
                        session: session.clone(),
                        time: None,
                        update: SessionUpdate::Commands(commands),
                    });
                }
                self.end_history(session);
                self.session_event(SessionEvent::Loaded {
                    id: session.clone(),
                });
                self.session_event(SessionEvent::Ready {
                    id: session.clone(),
                });
                self.rejection_note(session);
            }
            Err(error) => {
                let known = self.sessions.get(session);
                let cut = known.is_some_and(|k| k.history && k.replayed);
                let login = error.code == code(ErrorCode::AuthRequired);
                let not_found = error.code == code(ErrorCode::ResourceNotFound);
                let text = shared_write::error_text(error.code, &error.message);
                self.forget(session);
                let id = session.clone();
                if cut {
                    self.session_event(SessionEvent::HistoryCut { id, text });
                } else {
                    self.session_event(SessionEvent::OpenFailed {
                        id,
                        text,
                        not_found,
                        login,
                    });
                }
                self.login_need(&error, command, retry);
            }
        }
    }

    /// End the history of the session and of its children.
    fn end_history(&mut self, session: &SessionId) {
        for member in self.family(session) {
            if let Some(known) = self.sessions.get_mut(&member) {
                known.history = false;
            }
        }
    }

    fn list(&mut self, result: &Value) {
        let result = result.as_object();
        let mut flawed = false;
        let sessions = result
            .and_then(|r| r.get("sessions"))
            .and_then(|s| list(s, &mut flawed, |session, _| stored_session(session)))
            .unwrap_or_default();
        self.flawed |= flawed;
        let next_cursor = result.and_then(|r| string(r, "nextCursor"));
        self.event(AgentEvent::SessionList {
            sessions,
            next_cursor,
        });
    }

    /// The result of `session/prompt`. It never ends a turn.
    #[allow(clippy::too_many_arguments)]
    fn prompt_result(
        &mut self,
        session: &SessionId,
        prompt: PromptId,
        content: PromptContent,
        busy: bool,
        outcome: Result<&Value, TurnError>,
        command: Option<ModelCommand>,
        retry: bool,
    ) {
        let error = match outcome {
            Ok(result) => {
                if let Some(message_id) = result.as_object().and_then(|r| string(r, "messageId")) {
                    self.update(
                        session,
                        SessionUpdate::PromptAccepted {
                            prompt,
                            message_id: message_id.into(),
                        },
                    );
                }
                return;
            }
            Err(error) => error,
        };
        if error.code == code(ErrorCode::AuthRequired) {
            self.login_need(&error, command, retry);
        }
        if busy {
            // A prompt sent into a busy session goes back to the queue.
            self.update(session, SessionUpdate::PromptReturned(content));
            return;
        }
        let text = shared_write::error_text(error.code, &error.message);
        let cause = if error.code == code(ErrorCode::RequestCancelled) {
            CANCELLED.to_owned()
        } else {
            text.clone()
        };
        self.update(session, SessionUpdate::PromptNotSent { prompt, cause });
        self.update(
            session,
            SessionUpdate::Note(Note {
                kind: NoteKind::Error,
                text,
            }),
        );
    }

    // The commands of the model.

    fn order(&mut self, command: ModelCommand, retry: bool) {
        match command {
            ModelCommand::Retry(inner) => self.order(*inner, true),
            ModelCommand::NewSession {
                local,
                cwd,
                additional_directories,
            } => {
                if self.abilities.no_sessions {
                    return;
                }
                let tracked = ModelCommand::NewSession {
                    local,
                    cwd: cwd.clone(),
                    additional_directories: additional_directories.clone(),
                };
                let pending = Pending::Setup {
                    local: Some(local),
                    cwd: cwd.clone(),
                    additional: additional_directories.clone(),
                };
                self.request_setup(
                    "session/new",
                    |abilities, servers| {
                        shared_write::setup(abilities, None, &cwd, &additional_directories, servers)
                    },
                    pending,
                    tracked,
                    retry,
                );
            }
            ModelCommand::OpenSession {
                id,
                cwd,
                additional_directories,
            }
            | ModelCommand::ReopenSession {
                id,
                cwd,
                additional_directories,
            } => self.open(id, cwd, additional_directories, retry),
            ModelCommand::ForkSession {
                local,
                id,
                cwd,
                additional_directories,
                cursor,
            } => {
                if !self.abilities.fork_session {
                    return;
                }
                let tracked = ModelCommand::ForkSession {
                    local,
                    id: id.clone(),
                    cwd: cwd.clone(),
                    additional_directories: additional_directories.clone(),
                    cursor: cursor.clone(),
                };
                let pending = Pending::Setup {
                    local: Some(local),
                    cwd: cwd.clone(),
                    additional: additional_directories.clone(),
                };
                self.request_setup(
                    "session/fork",
                    |abilities, servers| {
                        let mut params = shared_write::setup(
                            abilities,
                            Some(&id.0),
                            &cwd,
                            &additional_directories,
                            servers,
                        );
                        if let Some(cursor) = &cursor {
                            params["cursorId"] = json!(cursor.0);
                        }
                        params
                    },
                    pending,
                    tracked,
                    retry,
                );
            }
            ModelCommand::CloseSession(id) => self.close(&id, retry),
            ModelCommand::DeleteSession(id) => {
                if self.abilities.delete_session {
                    let tracked = ModelCommand::DeleteSession(id.clone());
                    let params = json!({ "sessionId": id.0 });
                    let pending = Pending::Delete(id);
                    self.request_tracked("session/delete", params, pending, Some(tracked), retry);
                }
            }
            ModelCommand::ArchiveSession(id) => {
                if self.abilities.archive {
                    let tracked = ModelCommand::ArchiveSession(id.clone());
                    let params = json!({ "sessionId": id.0 });
                    let pending = Pending::Archive(id);
                    self.request_tracked("session/archive", params, pending, Some(tracked), retry);
                }
            }
            ModelCommand::UnarchiveSession(id) => {
                if self.abilities.archive {
                    let tracked = ModelCommand::UnarchiveSession(id.clone());
                    let params = json!({ "sessionId": id.0 });
                    let pending = Pending::Unarchive(id);
                    self.request_tracked(
                        "session/unarchive",
                        params,
                        pending,
                        Some(tracked),
                        retry,
                    );
                }
            }
            ModelCommand::ListSessions {
                cwd,
                cursor,
                archived,
            } => {
                if !self.abilities.list_sessions {
                    return;
                }
                let tracked = ModelCommand::ListSessions {
                    cwd: cwd.clone(),
                    cursor: cursor.clone(),
                    archived,
                };
                let mut params = serde_json::Map::new();
                if let Some(cwd) = cwd {
                    params.insert("cwd".into(), json!(cwd.to_string_lossy()));
                }
                if let Some(cursor) = cursor {
                    params.insert("cursor".into(), json!(cursor));
                }
                if archived && self.abilities.archive {
                    params.insert("archived".into(), json!("only"));
                }
                let params = Value::Object(params);
                let id = self.request_tracked(
                    "session/list",
                    params,
                    Pending::List,
                    Some(tracked),
                    retry,
                );
                self.last_list_id = Some(id);
            }
            ModelCommand::SetProvider { id, provider } => {
                if self.abilities.providers {
                    let params = crate::providers::set_params(&id, &provider);
                    self.request("providers/set", params, Pending::SetProvider(id));
                }
            }
            ModelCommand::ListProviders => {
                if self.abilities.providers {
                    self.request("providers/list", json!({}), Pending::ListProviders);
                }
            }
            ModelCommand::DisableProvider(id) => {
                if self.abilities.providers {
                    let params = crate::providers::disable_params(&id);
                    self.request("providers/disable", params, Pending::DisableProvider);
                }
            }
            ModelCommand::SetTitle { session, title } => {
                if !self.abilities.rename_session {
                    return;
                }
                let tracked = ModelCommand::SetTitle {
                    session: session.clone(),
                    title: title.clone(),
                };
                let params = json!({ "sessionId": session.0, "title": title });
                let live = self.sessions.contains_key(&session);
                let pending = Pending::Title {
                    session,
                    title,
                    live,
                };
                self.request_tracked("session/set_title", params, pending, Some(tracked), retry);
            }
            ModelCommand::SetOption {
                session,
                option,
                value,
            } => self.set_option(session, option, value, retry),
            ModelCommand::Prompt {
                session,
                prompt,
                content,
            }
            | ModelCommand::SendNow {
                session,
                prompt,
                content,
            } => {
                if !retry && self.login_hold {
                    let command = ModelCommand::Prompt {
                        session,
                        prompt,
                        content,
                    };
                    self.held.push((command, false));
                    return;
                }
                self.send_prompt(session, prompt, content, retry);
            }
            ModelCommand::Interrupt(session) => self.interrupt(&session),
            ModelCommand::CancelToolCall { session, tool_call } => {
                let allowed = self.sessions.get(&session).is_some_and(|known| {
                    known
                        .calls
                        .get(&tool_call)
                        .is_some_and(|(_, cancel)| *cancel)
                });
                if allowed {
                    let params = json!({ "sessionId": session.0, "toolCallId": tool_call.0 });
                    self.request("tool_call/cancel", params, Pending::CancelToolCall(session));
                }
            }
            ModelCommand::CancelTerminal { session, terminal } => {
                let allowed = self.sessions.get(&session).is_some_and(|known| {
                    known
                        .terminals
                        .get(&terminal)
                        .is_some_and(|(ended, cancel)| *cancel && !*ended)
                });
                if allowed {
                    let params = json!({ "sessionId": session.0, "terminalId": terminal.0 });
                    self.request("terminal/cancel", params, Pending::CancelTerminal(session));
                }
            }
            ModelCommand::AnswerPermission { request, option } => {
                let Some(index) = self.waiting.iter().position(|w| w.id == request) else {
                    return;
                };
                let WaitingKind::Permission { options } = &self.waiting[index].kind else {
                    return;
                };
                let result = match option {
                    Some(option) if options.contains(&option) => {
                        json!({ "outcome": { "outcome": "selected", "optionId": option } })
                    }
                    Some(_) => return,
                    None => shared_write::cancelled_permission(),
                };
                self.answer(index, result);
            }
            ModelCommand::AnswerQuestion { request, answer } => {
                let Some(index) = self.waiting.iter().position(|w| {
                    w.id == request && matches!(w.kind, WaitingKind::Question { .. })
                }) else {
                    return;
                };
                if matches!(answer, QuestionAnswer::AcceptUrl)
                    && let WaitingKind::Question {
                        elicitation: Some(elicitation),
                    } = &self.waiting[index].kind
                {
                    let waiting = &self.waiting[index];
                    self.accepted.push((
                        elicitation.clone(),
                        waiting.id.clone(),
                        waiting.session.clone(),
                    ));
                }
                self.answer(index, shared_write::answer(&answer));
            }
            ModelCommand::Authenticate { method } => {
                let agent_method = self
                    .auth_methods
                    .iter()
                    .any(|m| m.id == method && m.kind == AuthKind::Agent);
                if agent_method {
                    self.login_hold = true;
                    let params = json!({ "methodId": method });
                    self.request("auth/login", params, Pending::Login);
                }
            }
            ModelCommand::CancelAuthenticate => {
                let ids: Vec<u64> = self
                    .pending
                    .iter()
                    .filter(|(_, in_flight)| matches!(in_flight.kind, Pending::Login))
                    .map(|(id, _)| *id)
                    .collect();
                for id in ids {
                    if self.cancelled.insert(id) {
                        self.notify("$/cancel_request", json!({ "requestId": id }));
                    }
                }
            }
            ModelCommand::Logout => {
                if self.abilities.logout {
                    self.request("auth/logout", json!({}), Pending::Logout);
                }
            }
            ModelCommand::SetMcpServers(servers) => self.mcp_servers = servers,
            ModelCommand::SetLoginHold { active, resume } => {
                self.login_hold = active;
                if !active && resume {
                    self.send_held();
                }
            }
        }
    }

    /// Send the prompts that waited for the end of a login.
    fn send_held(&mut self) {
        for (command, retry) in std::mem::take(&mut self.held) {
            self.order(command, retry);
        }
    }

    /// Send `session/prompt` at once, in each activity of the session.
    fn send_prompt(
        &mut self,
        session: SessionId,
        prompt: PromptId,
        content: PromptContent,
        retry: bool,
    ) {
        let Some(known) = self.sessions.get(&session) else {
            return;
        };
        let busy = known.state != ReportedState::Idle;
        let params = json!({
            "sessionId": session.0,
            "prompt": shared_write::prompt(&self.abilities, &content),
            "idempotencyKey": write::idempotency_key(),
        });
        let tracked = ModelCommand::Prompt {
            session: session.clone(),
            prompt,
            content: content.clone(),
        };
        let pending = Pending::Prompt {
            session: session.clone(),
            prompt,
            content: content.clone(),
            busy,
        };
        self.request_tracked("session/prompt", params, pending, Some(tracked), retry);
        if !retry {
            self.update(
                &session,
                SessionUpdate::PromptSent {
                    prompt,
                    content: timeline_prompt_content(content),
                },
            );
        }
    }

    /// Open a stored session with `session/resume` and a replay from the start.
    fn open(&mut self, id: SessionId, cwd: PathBuf, additional: Vec<PathBuf>, retry: bool) {
        if self.sessions.contains_key(&id) || !self.abilities.resume_session {
            return;
        }
        let tracked = ModelCommand::OpenSession {
            id: id.clone(),
            cwd: cwd.clone(),
            additional_directories: additional.clone(),
        };
        let pending = Pending::Open(id.clone());
        self.request_setup(
            "session/resume",
            |abilities, servers| write::resume(abilities, &id.0, &cwd, &additional, servers),
            pending,
            tracked,
            retry,
        );
        let known = Known {
            history: true,
            ..Known::default()
        };
        self.sessions.insert(id.clone(), known);
        self.session_event(SessionEvent::Loading {
            id,
            cwd,
            additional_directories: additional,
        });
    }

    /// Cancel the waiting requests of the session and its children, then
    /// send `session/close`. The session leaves at the result.
    fn close(&mut self, id: &SessionId, retry: bool) {
        let Some(known) = self.sessions.get(id) else {
            return;
        };
        if known.closing {
            return;
        }
        let family = self.family(id);
        self.cancel_waiting(|waiting| waiting.session.as_ref().is_some_and(|s| family.contains(s)));
        if !self.abilities.close_session {
            self.closed(id);
            return;
        }
        if let Some(known) = self.sessions.get_mut(id) {
            known.closing = true;
        }
        let tracked = ModelCommand::CloseSession(id.clone());
        let params = json!({ "sessionId": id.0 });
        self.request_tracked(
            "session/close",
            params,
            Pending::Close(id.clone()),
            Some(tracked),
            retry,
        );
    }

    /// The session closed: open work ends, waiting requests get a cancel, and
    /// the model forgets the session.
    fn closed(&mut self, id: &SessionId) {
        let Some(known) = self.sessions.get(id) else {
            return;
        };
        let mut calls: Vec<ToolCallId> = known
            .calls
            .iter()
            .filter(|(_, (status, _))| !status.is_final())
            .map(|(call, _)| call.clone())
            .collect();
        calls.sort_by(|a, b| a.0.cmp(&b.0));
        let mut terminals: Vec<TerminalId> = known
            .terminals
            .iter()
            .filter(|(_, (ended, _))| !ended)
            .map(|(terminal, _)| terminal.clone())
            .collect();
        terminals.sort_by(|a, b| a.0.cmp(&b.0));
        for call in calls {
            let update = ToolCallUpdate {
                id: call,
                status: Field::Value(ToolStatus::Cancelled),
                ..ToolCallUpdate::default()
            };
            self.update(id, SessionUpdate::ToolCall(Box::new(update)));
        }
        for terminal in terminals {
            let update = TerminalUpdate {
                id: terminal,
                exit: Field::Value(TerminalExit::default()),
                ..TerminalUpdate::default()
            };
            self.update(id, SessionUpdate::Terminal(update));
        }
        let family = self.family(id);
        self.cancel_waiting(|waiting| waiting.session.as_ref().is_some_and(|s| family.contains(s)));
        self.forget(id);
        self.session_event(SessionEvent::Closed { id: id.clone() });
    }

    fn family(&self, id: &SessionId) -> HashSet<SessionId> {
        let mut family = HashSet::from([id.clone()]);
        loop {
            let more: Vec<SessionId> = self
                .sessions
                .iter()
                .filter(|(child, known)| {
                    !family.contains(*child)
                        && known.parent.as_ref().is_some_and(|p| family.contains(p))
                })
                .map(|(child, _)| child.clone())
                .collect();
            if more.is_empty() {
                return family;
            }
            family.extend(more);
        }
    }

    fn forget(&mut self, id: &SessionId) {
        for member in self.family(id) {
            self.sessions.remove(&member);
        }
    }

    fn set_option(&mut self, session: SessionId, option: String, value: OptionValue, retry: bool) {
        let Some(known) = self.sessions.get(&session) else {
            return;
        };
        if known.parent.is_some() {
            return;
        }
        let tracked = ModelCommand::SetOption {
            session: session.clone(),
            option: option.clone(),
            value: value.clone(),
        };
        let params = match &value {
            OptionValue::Select(value) => json!({
                "sessionId": session.0, "configId": option, "type": "id", "value": value,
            }),
            OptionValue::Boolean(value) => json!({
                "sessionId": session.0, "configId": option, "type": "boolean", "value": value,
            }),
        };
        let pending = Pending::SetOption {
            session,
            option,
            value,
        };
        self.request_tracked(
            "session/set_config_option",
            params,
            pending,
            Some(tracked),
            retry,
        );
    }

    /// Send `session/cancel`. In the states `running` and `requires_action`,
    /// answer the waiting requests of the session at once.
    fn interrupt(&mut self, session: &SessionId) {
        let Some(known) = self.sessions.get(session) else {
            return;
        };
        if known.parent.is_some() && !known.can_cancel {
            return;
        }
        let answer = matches!(
            known.state,
            ReportedState::Running | ReportedState::RequiresAction
        );
        self.notify("session/cancel", json!({ "sessionId": session.0 }));
        if answer {
            self.cancel_waiting(|waiting| waiting.session.as_ref() == Some(session));
        }
    }

    fn cancel_waiting(&mut self, test: impl Fn(&Waiting) -> bool) {
        let mut index = 0;
        while index < self.waiting.len() {
            if test(&self.waiting[index]) {
                let result = match self.waiting[index].kind {
                    WaitingKind::Permission { .. } => shared_write::cancelled_permission(),
                    WaitingKind::Question { .. } => shared_write::cancelled_question(),
                };
                self.answer(index, result);
            } else {
                index += 1;
            }
        }
    }

    fn answer(&mut self, index: usize, result: Value) {
        let waiting = self.waiting.remove(index);
        self.respond(&waiting.raw, Some(&waiting.method), result);
        match waiting.session {
            Some(session) => self.update(&session, SessionUpdate::RequestEnded(waiting.id)),
            None => self.event(AgentEvent::RequestEnded(waiting.id)),
        }
    }

    // The requests of the agent.

    /// Apply a request of the agent. Return `Some(reason)` when `lott` ignores it.
    fn agent_request(
        &mut self,
        id: Value,
        method: &str,
        params: Option<&Value>,
    ) -> Option<IgnoreReason> {
        let params = params.and_then(Value::as_object);
        let done = match method {
            "session/request_permission" => self.permission(&id, params),
            "elicitation/create" => self.question(&id, params),
            _ => Err(ErrorCode::MethodNotFound),
        };
        match done {
            Ok(()) => None,
            Err(error) => {
                self.respond_error(&id, Some(method), error, None);
                (error == ErrorCode::InvalidParams).then_some(IgnoreReason::Malformed)
            }
        }
    }

    fn unknown_session(
        &mut self,
        id: &Value,
        method: &str,
        session: &str,
    ) -> Result<(), ErrorCode> {
        let data = json!({ "sessionId": session });
        self.respond_error(id, Some(method), ErrorCode::ResourceNotFound, Some(data));
        Ok(())
    }

    fn permission(&mut self, id: &Value, params: Option<&Object>) -> Result<(), ErrorCode> {
        let invalid = ErrorCode::InvalidParams;
        let params = params.ok_or(invalid)?;
        let session = SessionId::from(string(params, "sessionId").ok_or(invalid)?);
        let title = string(params, "title").ok_or(invalid)?;
        let options = params
            .get("options")
            .filter(|o| o.is_array())
            .ok_or(invalid)?;
        let subject = object(params, "subject");
        let subject_type = subject.and_then(|s| string(s, "type"));
        let mut flawed = false;
        let call = match (subject, subject_type.as_deref()) {
            (Some(subject), Some("tool_call")) => {
                let call = object(subject, "toolCall").ok_or(invalid)?;
                // Content that is hidden from the user never reaches the model.
                let call = shared::visible(call).unwrap_or(std::borrow::Cow::Borrowed(call));
                Some(read::tool_call(&call, &mut flawed).ok_or(invalid)?)
            }
            _ => None,
        };
        let command = match (subject, subject_type.as_deref()) {
            (Some(subject), Some("command")) => Some((
                string(subject, "command").ok_or(invalid)?,
                string(subject, "cwd").map(PathBuf::from),
                string(subject, "toolCallId"),
            )),
            _ => None,
        };
        if !self.sessions.contains_key(&session) {
            return self.unknown_session(id, "session/request_permission", &session.0);
        }
        let options =
            list(options, &mut flawed, |o, _| shared::permission_option(o)).unwrap_or_default();
        self.flawed |= flawed;
        let tool_call = match (&call, &command) {
            (Some(call), _) => Some(call.id.clone()),
            (None, Some((_, _, Some(call)))) => Some(ToolCallId::from(call.clone())),
            _ => None,
        };
        if let Some(call) = call {
            self.apply_tool_call(&session, call);
        }
        let request = RequestId(id.to_string());
        self.waiting.push(Waiting {
            raw: id.clone(),
            id: request.clone(),
            method: "session/request_permission".to_owned(),
            session: Some(session.clone()),
            kind: WaitingKind::Permission {
                options: options.iter().map(|o| o.id.clone()).collect(),
            },
        });
        let details = RequestDetails {
            title,
            description: string(params, "description"),
            command: command.map(|(command, cwd, _)| (command, cwd)),
        };
        let pending = PendingRequest {
            id: request,
            kind: RequestKind::Permission {
                tool_call,
                options,
                details: Some(Box::new(details)),
            },
        };
        self.update(&session, SessionUpdate::RequestWaiting(pending));
        Ok(())
    }

    fn question(&mut self, id: &Value, params: Option<&Object>) -> Result<(), ErrorCode> {
        let invalid = ErrorCode::InvalidParams;
        let params = params.ok_or(invalid)?;
        let mode = string(params, "mode").ok_or(invalid)?;
        let message = string(params, "message").ok_or(invalid)?;
        let session = string(params, "sessionId").map(SessionId::from);
        let of_connection = params.get("requestId").is_some_and(|r| !r.is_null());
        if session.is_none() && !of_connection {
            return Err(invalid);
        }
        let (mode, elicitation) = match mode.as_str() {
            "form" => {
                let schema = object(params, "requestedSchema").ok_or(invalid)?;
                let mut flawed = false;
                let schema = shared::form_schema(schema, &mut flawed);
                self.flawed |= flawed;
                (QuestionMode::Form(schema), None)
            }
            "url" => {
                let elicitation_id = string(params, "elicitationId").ok_or(invalid)?;
                let url = string(params, "url").ok_or(invalid)?;
                let mode = QuestionMode::Url {
                    elicitation_id: elicitation_id.clone(),
                    url,
                };
                (mode, Some(elicitation_id))
            }
            other => {
                let text = lott_core::safe_text(&format!(
                    "The agent asked a question in the unknown mode {other}"
                ));
                let note = Note {
                    kind: NoteKind::Warning,
                    text: text.clone(),
                };
                match &session {
                    Some(session) if self.sessions.contains_key(session) => {
                        self.update(session, SessionUpdate::Note(note));
                    }
                    _ => self.event(AgentEvent::Message(text)),
                }
                return Err(invalid);
            }
        };
        if let Some(session) = &session
            && !self.sessions.contains_key(session)
        {
            return self.unknown_session(id, "elicitation/create", &session.0);
        }
        let request = RequestId(id.to_string());
        self.waiting.push(Waiting {
            raw: id.clone(),
            id: request.clone(),
            method: "elicitation/create".to_owned(),
            session: session.clone(),
            kind: WaitingKind::Question { elicitation },
        });
        let pending = PendingRequest {
            id: request,
            kind: RequestKind::Question(Box::new(Question {
                message,
                mode,
                tool_call: string(params, "toolCallId").map(ToolCallId::from),
                complete: false,
            })),
        };
        match session {
            Some(session) => self.update(&session, SessionUpdate::RequestWaiting(pending)),
            None => self.event(AgentEvent::RequestWaiting(pending)),
        }
        Ok(())
    }

    // The notifications of the agent.

    fn notification(&mut self, method: &str, params: Option<&Value>) -> Option<IgnoreReason> {
        let params = params.and_then(Value::as_object);
        match method {
            "session/update" => match params {
                Some(params) => self.session_update(params),
                None => Some(IgnoreReason::Malformed),
            },
            "elicitation/complete" => {
                let Some(elicitation) = params.and_then(|p| string(p, "elicitationId")) else {
                    return Some(IgnoreReason::Malformed);
                };
                let waiting = self.waiting.iter().find(|w| {
                    matches!(&w.kind, WaitingKind::Question { elicitation: Some(e) } if *e == elicitation)
                });
                let (id, session) = match waiting {
                    Some(waiting) => (waiting.id.clone(), waiting.session.clone()),
                    None => {
                        let Some(at) = self.accepted.iter().position(|a| a.0 == elicitation) else {
                            return Some(IgnoreReason::UnknownRequest);
                        };
                        let (_, id, session) = self.accepted.remove(at);
                        (id, session)
                    }
                };
                match session {
                    Some(session) => self.update(&session, SessionUpdate::QuestionComplete(id)),
                    None => self.event(AgentEvent::QuestionComplete(id)),
                }
                None
            }
            "$/cancel_request" => {
                let Some(request) = params.and_then(|p| p.get("requestId")) else {
                    return Some(IgnoreReason::Malformed);
                };
                if !self.waiting.iter().any(|w| w.raw == *request) {
                    return Some(IgnoreReason::UnknownRequest);
                }
                let request = request.clone();
                self.cancel_waiting(|waiting| waiting.raw == request);
                None
            }
            _ => Some(IgnoreReason::UnknownNotification),
        }
    }

    /// Apply a `session/update`. Return `Some(reason)` when `lott` ignores it.
    fn session_update(&mut self, params: &Object) -> Option<IgnoreReason> {
        let (Some(session), Some(update)) = (string(params, "sessionId"), object(params, "update"))
        else {
            return Some(IgnoreReason::Malformed);
        };
        let session = SessionId::from(session);
        if !self.sessions.contains_key(&session) {
            return Some(IgnoreReason::UnknownSession);
        }
        // Content that is hidden from the user never reaches the model.
        let update = shared::visible(update)?;
        let update = &*update;
        let Some(kind) = string(update, "sessionUpdate") else {
            return Some(IgnoreReason::Malformed);
        };
        let mut flawed = false;
        let block = |flawed: &mut bool| {
            let block = update.get("content").and_then(shared::content_block);
            if block.is_none() {
                *flawed = true;
            }
            block
        };
        let message_kind = |kind: &str| match kind {
            "user_message" | "user_message_chunk" => MessageKind::User,
            "agent_message" | "agent_message_chunk" => MessageKind::Agent,
            _ => MessageKind::Thought,
        };
        let effect = match kind.as_str() {
            "user_message" | "agent_message" | "agent_thought" => {
                string(update, "messageId").map(|id| SessionUpdate::Message {
                    kind: message_kind(&kind),
                    id: id.into(),
                    content: read::message_content(update, &mut flawed),
                })
            }
            "user_message_chunk" | "agent_message_chunk" | "agent_thought_chunk" => {
                let id = string(update, "messageId");
                id.and_then(|id| {
                    block(&mut flawed).map(|block| SessionUpdate::MessageChunk {
                        kind: message_kind(&kind),
                        id: Some(id.into()),
                        block,
                    })
                })
            }
            "tool_call_update" => {
                let Some(call) = read::tool_call(update, &mut flawed) else {
                    return Some(IgnoreReason::Malformed);
                };
                self.flawed |= flawed;
                self.apply_tool_call(&session, call);
                return None;
            }
            "tool_call_content_chunk" => {
                let id = string(update, "toolCallId");
                let content = update
                    .get("content")
                    .and_then(|content| read::tool_content(content, &mut flawed));
                id.zip(content).map(|(id, content)| {
                    self.track_call(&session, &ToolCallId::from(id.clone()), None, None);
                    SessionUpdate::ToolCallContentChunk {
                        id: id.into(),
                        content,
                    }
                })
            }
            "terminal_update" => {
                let Some(terminal) = read::terminal(update) else {
                    return Some(IgnoreReason::Malformed);
                };
                if let Some(known) = self.sessions.get_mut(&session) {
                    let entry = known.terminals.entry(terminal.id.clone()).or_default();
                    match &terminal.exit {
                        Field::Keep => {}
                        Field::Clear => entry.0 = false,
                        Field::Value(_) => entry.0 = true,
                    }
                    match &terminal.can_cancel {
                        Field::Keep => {}
                        Field::Clear => entry.1 = false,
                        Field::Value(cancel) => entry.1 = *cancel,
                    }
                }
                Some(SessionUpdate::Terminal(terminal))
            }
            "terminal_output_chunk" => {
                let id = string(update, "terminalId");
                let data = update
                    .get("data")
                    .and_then(Value::as_str)
                    .and_then(read::decode_base64);
                id.zip(data).map(|(id, data)| {
                    let id = TerminalId::from(id);
                    if let Some(known) = self.sessions.get_mut(&session) {
                        known.terminals.entry(id.clone()).or_default();
                    }
                    SessionUpdate::TerminalOutput { id, data }
                })
            }
            "state_update" => {
                let Some(report) = read::state(update, &mut flawed) else {
                    return Some(IgnoreReason::Malformed);
                };
                self.flawed |= flawed;
                self.state_update(&session, update, report);
                return None;
            }
            "replay_complete" => {
                self.end_history(&session);
                return None;
            }
            "plan_update" => object(update, "plan").and_then(|plan| {
                let id = string(plan, "planId")?;
                let plan = match string(plan, "type")?.as_str() {
                    "items" => Plan::Items(list(plan.get("entries")?, &mut flawed, |e, _| {
                        shared::plan_entry(e)
                    })?),
                    "markdown" => Plan::Markdown {
                        content: string(plan, "content")?,
                        path: string(plan, "path").map(PathBuf::from),
                    },
                    other => Plan::Unknown {
                        type_name: other.to_owned(),
                    },
                };
                Some(SessionUpdate::Plan {
                    id: id.into(),
                    plan,
                })
            }),
            "plan_removed" => {
                string(update, "planId").map(|id| SessionUpdate::PlanRemoved { id: id.into() })
            }
            "available_commands_update" => update
                .get("availableCommands")
                .and_then(|commands| read::commands(commands, &mut flawed))
                .map(SessionUpdate::Commands),
            "config_option_update" => update
                .get("configOptions")
                .and_then(|options| self.options(options))
                .map(SessionUpdate::ConfigOptions),
            "session_info_update" => Some(SessionUpdate::Info {
                title: patch(update, "title", text),
                updated_at: patch(update, "updatedAt", shared::timestamp),
            }),
            "usage_update" => {
                let used = update.get("used").and_then(Value::as_u64);
                let size = update.get("size").and_then(Value::as_u64);
                used.zip(size).map(|(used, size)| SessionUpdate::Usage {
                    context: Field::Value(ContextUse { used, size }),
                    cost: patch(update, "cost", cost),
                })
            }
            "notice" => string(update, "title")
                .filter(|title| !title.is_empty())
                .map(|title| {
                    SessionUpdate::Notice(Notice {
                        severity: shared::severity(&string(update, "severity").unwrap_or_default()),
                        title,
                        description: string(update, "description"),
                    })
                }),
            "compaction_update" => string(update, "compactionId").map(|id| {
                SessionUpdate::Compaction(CompactionUpdate {
                    id: id.into(),
                    status: patch(update, "status", compaction_status),
                    summary: patch(update, "summary", |summary| {
                        list(summary, &mut flawed, |b, _| shared::content_block(b))
                    }),
                    error: patch(update, "error", error_text),
                })
            }),
            "compaction_summary_chunk" => {
                let id = string(update, "compactionId");
                id.zip(block(&mut flawed)).map(|(id, block)| {
                    SessionUpdate::CompactionSummaryChunk {
                        id: id.into(),
                        block,
                    }
                })
            }
            "subagent_update" => {
                return (!self.subagent(&session, update)).then_some(IgnoreReason::Malformed);
            }
            "session_message" => string(update, "messageId").map(|id| {
                let session_id = |v: &Value| text(v).map(SessionId::from);
                let message_id = |v: &Value| text(v).map(Into::into);
                SessionUpdate::SessionMessage(Box::new(SessionMessageUpdate {
                    id: id.into(),
                    sender: patch(update, "senderSessionId", session_id),
                    recipient: patch(update, "recipientSessionId", session_id),
                    sender_message: patch(update, "senderMessageId", message_id),
                    recipient_message: patch(update, "recipientMessageId", message_id),
                    content: patch(update, "content", |content| {
                        list(content, &mut flawed, |b, _| shared::content_block(b))
                    }),
                }))
            }),
            "session_message_chunk" => {
                let id = string(update, "messageId");
                id.zip(block(&mut flawed))
                    .map(|(id, block)| SessionUpdate::SessionMessageChunk {
                        id: id.into(),
                        block,
                    })
            }
            "prompt_suggestions_update" => {
                update
                    .get("suggestions")
                    .and_then(Value::as_array)
                    .map(|suggestions| {
                        SessionUpdate::Suggestions(
                            suggestions.iter().filter_map(suggestion).collect(),
                        )
                    })
            }
            "cursor_update" => shared::cursor_update(update),
            _ => return Some(IgnoreReason::UnknownUpdate),
        };
        self.flawed |= flawed;
        match effect {
            Some(effect) => {
                self.update(&session, effect);
                None
            }
            None => Some(IgnoreReason::Malformed),
        }
    }

    /// Track the status and the stop permission of a tool call, then apply it.
    fn apply_tool_call(&mut self, session: &SessionId, call: ToolCallUpdate) {
        let status = match &call.status {
            Field::Keep => None,
            Field::Clear => Some(ToolStatus::Pending),
            Field::Value(status) => Some(*status),
        };
        let cancel = match &call.can_cancel {
            Field::Keep => None,
            Field::Clear => Some(false),
            Field::Value(cancel) => Some(*cancel),
        };
        self.track_call(session, &call.id, status, cancel);
        if let Field::Value(content) = &call.content
            && let Some(known) = self.sessions.get_mut(session)
        {
            for item in content {
                if let lott_core::model::ToolContent::Terminal(terminal) = item {
                    known.terminals.entry(terminal.clone()).or_default();
                }
            }
        }
        self.update(session, SessionUpdate::ToolCall(Box::new(call)));
    }

    fn track_call(
        &mut self,
        session: &SessionId,
        id: &ToolCallId,
        status: Option<ToolStatus>,
        cancel: Option<bool>,
    ) {
        if let Some(known) = self.sessions.get_mut(session) {
            let entry = known
                .calls
                .entry(id.clone())
                .or_insert((ToolStatus::Pending, false));
            if let Some(status) = status {
                entry.0 = status;
            }
            if let Some(cancel) = cancel {
                entry.1 = cancel;
            }
        }
    }

    /// Apply a `state_update`. A repeated `idle` keeps only its background
    /// work. The token use of a turn comes before its end.
    fn state_update(
        &mut self,
        session: &SessionId,
        update: &Object,
        mut report: lott_core::model::StateReport,
    ) {
        let Some(known) = self.sessions.get_mut(session) else {
            return;
        };
        let before = std::mem::replace(&mut known.state, report.state.clone());
        let repeated_idle = before == ReportedState::Idle && report.state == ReportedState::Idle;
        if repeated_idle {
            report.stop_reason = None;
        } else if report.state == ReportedState::Idle
            && let Some(usage) = object(update, "usage").and_then(token_use)
        {
            self.update(session, SessionUpdate::TurnUsage(usage));
        }
        let cancelled = report.state == ReportedState::Idle
            && report.stop_reason == Some(StopReason::Cancelled)
            && !repeated_idle;
        self.update(session, SessionUpdate::State(report));
        let child = self
            .sessions
            .get(session)
            .is_some_and(|known| known.parent.is_some());
        if cancelled && child {
            self.cancel_waiting(|waiting| waiting.session.as_ref() == Some(session));
        }
    }

    /// Announce or change a child session of `parent`.
    fn subagent(&mut self, parent: &SessionId, update: &Object) -> bool {
        let Some(child) = string(update, "sessionId").map(SessionId::from) else {
            return false;
        };
        if child == *parent {
            return false;
        }
        let history = self.sessions.get(parent).is_some_and(|known| known.history);
        let mut can_cancel = patch(update, "capabilities", read::can_cancel);
        let mut state = patch(update, "state", child_state);
        if history {
            // A child in the history has no activity and cannot be cancelled.
            can_cancel = Field::Keep;
            state = Field::Keep;
        }
        let known = self.sessions.entry(child.clone()).or_insert_with(|| Known {
            parent: Some(parent.clone()),
            history,
            ..Known::default()
        });
        match &can_cancel {
            Field::Keep => {}
            Field::Clear => known.can_cancel = false,
            Field::Value(cancel) => known.can_cancel = *cancel,
        }
        if let Field::Value(ChildState { state, .. }) = &state {
            known.state = state.clone();
        }
        let cancelled = matches!(
            &state,
            Field::Value(ChildState {
                state: ReportedState::Idle,
                stop_reason: Some(StopReason::Cancelled),
            })
        );
        let paths = |value: &Value| {
            value.as_array().map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(PathBuf::from)
                    .collect()
            })
        };
        let announcement = SubagentUpdate {
            session: child.clone(),
            title: patch(update, "title", text),
            description: patch(update, "description", text),
            can_cancel,
            state,
            cwd: patch(update, "cwd", |v| text(v).map(PathBuf::from)),
            additional_directories: patch(update, "additionalDirectories", paths),
        };
        self.update(parent, SessionUpdate::Subagent(Box::new(announcement)));
        if cancelled {
            self.cancel_waiting(|waiting| waiting.session.as_ref() == Some(&child));
        }
        true
    }
}

/// The cause of the error `-32022`: the requested version and the versions
/// that the agent supports, from `data.supported`.
fn unsupported(data: Option<&Value>) -> String {
    let base = "unsupported protocol version 2";
    let supported = data
        .and_then(|data| data.get("supported"))
        .and_then(Value::as_array)
        .and_then(|versions| {
            versions
                .iter()
                .map(Value::as_u64)
                .collect::<Option<Vec<_>>>()
        })
        .filter(|versions| !versions.is_empty());
    match supported {
        Some(versions) => {
            let list: Vec<String> = versions.iter().map(u64::to_string).collect();
            format!("{base} (agent supports: {})", list.join(", "))
        }
        None => base.to_owned(),
    }
}

/// The abilities of the agent from the `initialize` result. A capability is
/// present only when its value is a JSON object.
fn abilities(result: &Object) -> Abilities {
    let empty = Object::new();
    let capabilities = object(result, "capabilities").unwrap_or(&empty);
    let session = object(capabilities, "session");
    let sessions = session.is_some();
    let session = session.unwrap_or(&empty);
    let prompt = object(session, "prompt").unwrap_or(&empty);
    let logout = result
        .get("authMethods")
        .and_then(Value::as_array)
        .is_some_and(|methods| !methods.is_empty());
    Abilities {
        list_sessions: sessions,
        load_session: sessions,
        resume_session: sessions,
        close_session: sessions,
        delete_session: has_object(session, "delete"),
        fork_session: has_object(session, "fork"),
        rename_session: has_object(session, "title"),
        additional_directories: has_object(session, "additionalDirectories"),
        logout,
        image_prompt: has_object(prompt, "image"),
        audio_prompt: has_object(prompt, "audio"),
        embedded_context: has_object(prompt, "embeddedContext"),
        steering: true,
        mcp_stdio: object(session, "mcp").is_some_and(|mcp| has_object(mcp, "stdio")),
        mcp_http: object(session, "mcp").is_some_and(|mcp| has_object(mcp, "http")),
        mcp_sse: false,
        archive: has_object(session, "archive"),
        providers: has_object(capabilities, "providers"),
        no_sessions: !sessions,
    }
}

/// Replace each `env` value of each auth method of an `initialize` response
/// with `"***"`. Return `true` when it replaced a value.
fn redact_initialize_response(root: &mut Value) -> bool {
    let Some(methods) = root
        .get_mut("result")
        .and_then(|r| r.get_mut("authMethods"))
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    let mut changed = false;
    for method in methods {
        let entries = method
            .get_mut("env")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten();
        for entry in entries {
            if let Some(value) = entry.get_mut("value") {
                *value = Value::String("***".to_owned());
                changed = true;
            }
        }
    }
    changed
}
