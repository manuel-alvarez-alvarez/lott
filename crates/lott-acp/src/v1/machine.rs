//! The ACP v1 connection as a machine with no input or output of its own:
//! lines and commands in, lines and model events out.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::SystemTime;

use agent_client_protocol::ErrorCode;
use lott_core::diagnostics::{Direction, EntryKind, IgnoreReason, ResponseOutcome, WireItem};
use lott_core::model::{
    ChildState, CompactionStatus, CompactionUpdate, ConfigOption, ConfigValue, ContentBlock,
    ContextUse, Cost, Field, LocalId, MessageKind, Note, NoteKind, Notice, PendingRequest, Plan,
    PromptContent, PromptId, Question, QuestionMode, ReportedState, RequestId, RequestKind,
    SelectValue, SessionEvent, SessionId, SessionMessageUpdate, SessionUpdate, StateReport,
    StopReason, SubagentUpdate, TerminalExit, TerminalId, TerminalUpdate, TokenUse, ToolCallId,
    ToolCallUpdate, ToolContent, TurnError, timeline_prompt_content,
};
use lott_core::{
    Abilities, AgentEvent, AuthKind, AuthMethod, HandshakeInfo, McpServer, ModelCommand,
    OptionValue, QuestionAnswer, StoredSession,
};
use serde_json::{Value, json};

use super::read::{self, Object, has_object, is_true, keep, list, object, patch, string, text};
use super::write::{self, code};
use crate::local_clock;

/// The footer message after the agent did not take a send-now prompt.
const NOT_TAKEN: &str = "The agent did not take the message";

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
}

/// The state of one ACP v1 connection.
///
/// Each request of `lott` gets the next integer ID. A new machine, as for a
/// new agent process, starts at 1.
#[derive(Debug)]
pub struct Machine {
    program: String,
    next_id: u64,
    connected: bool,
    /// The requests of `lott` that wait for a response, by ID.
    pending: HashMap<u64, InFlight>,
    /// The pending requests that `lott` cancelled with `$/cancel_request`.
    cancelled: HashSet<u64>,
    abilities: Abilities,
    auth_methods: Vec<AuthMethod>,
    /// The known sessions: live, opening, and announced child sessions.
    sessions: HashMap<SessionId, Known>,
    /// The requests of the agent that wait for the user, in their order.
    waiting: Vec<Waiting>,
    /// The URL questions that the user accepted and that the agent did not
    /// complete: the elicitation ID, the request and the session.
    accepted: Vec<(String, RequestId, Option<SessionId>)>,
    out: Vec<Output>,
    /// The wire items recorded since the last [`Machine::take_wire`] call.
    wire: Vec<WireItem>,
    /// The message in work lost a part.
    flawed: bool,
    /// The JSON-RPC ID of the latest `session/list` request, so stale replies are ignored.
    last_list_id: Option<u64>,
    /// `true` while a login is in progress, keeping held prompts unsent.
    login_hold: bool,
    /// `true` while the state reports a login in progress. A new prompt of
    /// the user then does not end the hold.
    state_hold: bool,
    /// Session whose failed prompt or steering request triggered login, so
    /// the post-login retry runs before draining other held prompts of it.
    login_retry_session: Option<SessionId>,
    /// The MCP servers of the configuration, in the order of the file.
    mcp_servers: Vec<McpServer>,
    /// The note for the setup request in work: the agent rejected the servers.
    rejection: Option<String>,
}

/// One pending request of `lott` waiting for a JSON-RPC response.
#[derive(Debug)]
struct InFlight {
    method: String,
    kind: Pending,
    /// The original command to replay if the agent answers with `-32000`.
    command: Option<ModelCommand>,
    /// `true` when this request is already a post-login retry.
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
    /// `session/new` or `session/fork`.
    Setup {
        /// The local ID of the starting session of a `session/new`.
        local: Option<LocalId>,
        cwd: PathBuf,
        additional: Vec<PathBuf>,
    },
    /// `session/load` or `session/resume`.
    Open(SessionId),
    Prompt(SessionId),
    Steering {
        session: SessionId,
        prompt: PromptId,
        content: PromptContent,
    },
    SetOption {
        session: SessionId,
        option: String,
        value: OptionValue,
    },
    SetMode {
        session: SessionId,
        mode: String,
    },
    List,
    /// `providers/set`, with the provider ID.
    SetProvider(String),
    ListProviders,
    DisableProvider,
    Authenticate,
    Logout,
    /// `session/close`. The session leaves at the result.
    Close(SessionId),
    /// `session/delete`.
    Delete(SessionId),
    /// `session/archive`. A live session leaves at the result.
    Archive(SessionId),
    /// `session/unarchive`.
    Unarchive(SessionId),
    /// `session/set_title`, with the title that `lott` sent. `live`: the
    /// session was live when `lott` sent it.
    Title {
        session: SessionId,
        title: String,
        live: bool,
    },
}

impl Pending {
    /// The live session that owns the request.
    fn owner(&self) -> Option<&SessionId> {
        match self {
            Pending::Open(session)
            | Pending::Prompt(session)
            | Pending::Steering { session, .. }
            | Pending::SetOption { session, .. }
            | Pending::SetMode { session, .. }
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
            | Pending::Authenticate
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
#[derive(Debug, Default)]
struct Known {
    parent: Option<SessionId>,
    /// Updates are history until the `session/load` response.
    history: bool,
    /// One or more updates of the history arrived.
    replayed: bool,
    /// A `session/close` request of the session is pending.
    closing: bool,
    /// The ID of the pending `session/prompt` request.
    prompt: Option<u64>,
    steering: bool,
    /// The prompts that wait for the end of the turn, the next first.
    held: VecDeque<(PromptId, PromptContent, bool)>,
    modes: Option<Modes>,
    /// The session has config options from the agent.
    agent_options: bool,
    terminals: HashSet<TerminalId>,
    /// The output and the exits for terminals that the session does not have yet.
    early: HashMap<TerminalId, Vec<TerminalData>>,
    /// The agent lets `lott` cancel this child session.
    can_cancel: bool,
}

#[derive(Debug)]
struct Modes {
    current: String,
    values: Vec<SelectValue>,
}

#[derive(Debug)]
enum TerminalData {
    Output(Vec<u8>),
    Exit(TerminalExit),
}

/// A request of the agent that waits for the user.
#[derive(Debug)]
struct Waiting {
    /// The `id` of the request, as the agent wrote it.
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

impl Machine {
    /// A machine before the handshake. `program` is the file name of the agent
    /// program. It is the name of an agent that gives no name.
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
            state_hold: false,
            login_retry_session: None,
            mcp_servers: Vec::new(),
            rejection: None,
        }
    }

    /// Take the wire items recorded since the previous call, in chronological order.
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
            self.order(command);
        }
        self.take()
    }

    fn take(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.out)
    }

    /// Apply one message and return its parsed wire metadata and ignore reason.
    fn message(&mut self, line: &str) -> Received {
        let invalid = || Received {
            kind: EntryKind::InvalidLine,
            method: None,
            session_update: None,
            request_id: None,
            text: line.to_owned(),
            ignored: Some(IgnoreReason::InvalidLine),
        };
        let Ok(mut root) = serde_json::from_str::<Value>(line) else {
            return invalid();
        };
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
            (Some(Value::String(method)), Some(id @ (Value::Number(_) | Value::String(_)))) => {
                let method_name = method.clone();
                let req_id = id_text(id);
                self.agent_request(id.clone(), method, params);
                Received {
                    kind: EntryKind::Request,
                    method: Some(method_name),
                    session_update: None,
                    request_id: req_id,
                    text: line.to_owned(),
                    ignored: None,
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
                    kind: EntryKind::Notification,
                    method: Some(method_name),
                    session_update: session_update.flatten(),
                    request_id: None,
                    text: line.to_owned(),
                    ignored,
                }
            }
            (None, Some(id)) if message.contains_key("result") || message.contains_key("error") => {
                let req_id = id_text(id);
                let outcome = match message.get("error") {
                    Some(error) => Err(read::error(error)),
                    None => Ok(message.get("result").unwrap_or(&Value::Null)),
                };
                let kind = EntryKind::Response(match &outcome {
                    Ok(_) => ResponseOutcome::Ok,
                    Err(error) => ResponseOutcome::Error(error.code),
                });
                let is_ok = outcome.is_ok();
                let (method, ignored) = self.response(id, outcome);
                let text = if method.as_deref() == Some("initialize")
                    && is_ok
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
                    request_id: req_id,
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
        method: Option<String>,
        request_id: Option<String>,
        line: &str,
    ) {
        let time = SystemTime::now();
        self.wire.push(WireItem::Message {
            time,
            local_time: local_clock(time),
            direction: Direction::Send,
            kind,
            method,
            session_update: None,
            request_id,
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
            Some(method.to_owned()),
            Some(id.to_string()),
            &line,
        );
        self.out.push(Output::Line(line));
        self.pending.insert(
            id,
            InFlight {
                method: method.to_owned(),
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
        let (wire, names) = write::mcp_servers(1, &self.abilities, &self.mcp_servers);
        let params = params(&self.abilities, &wire);
        let id = self.request_tracked(method, params.clone(), kind, Some(command), retry);
        if let Some(in_flight) = self.pending.get_mut(&id) {
            in_flight.servers = names;
            in_flight.params = Some(params);
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        let line = json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string();
        self.record_sent(
            EntryKind::Notification,
            Some(method.to_owned()),
            None,
            &line,
        );
        self.out.push(Output::Line(line));
    }

    fn respond(&mut self, id: &Value, method: Option<&str>, result: Value) {
        let line = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        self.record_sent(
            EntryKind::Response(ResponseOutcome::Ok),
            method.map(str::to_owned),
            id_text(id),
            &line,
        );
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
        let mut error = json!({ "code": code, "message": write::error_name(code) });
        if let Some(data) = data {
            error["data"] = data;
        }
        let line = json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string();
        self.record_sent(
            EntryKind::Response(ResponseOutcome::Error(code)),
            method.map(str::to_owned),
            id_text(id),
            &line,
        );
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

    fn report_state(
        &mut self,
        session: &SessionId,
        state: ReportedState,
        stop: Option<StopReason>,
    ) {
        let report = StateReport {
            state,
            stop_reason: stop,
            background: None,
        };
        self.update(session, SessionUpdate::State(report));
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
        // A response for a session that is no longer live changes no state.
        if pending
            .owner()
            .is_some_and(|session| !self.sessions.contains_key(session))
        {
            return (Some(method), Some(IgnoreReason::UnknownResponse));
        }
        // The error -32800 to a request that `lott` cancelled is no error.
        if cancelled
            && matches!(&outcome, Err(error) if error.code == code(ErrorCode::REQUEST_CANCELLED))
        {
            return (Some(method), None);
        }
        // The error -32002 to a request of a ready session: the agent lost it.
        if let Err(error) = &outcome
            && error.code == code(ErrorCode::RESOURCE_NOT_FOUND)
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
            && error.code == code(ErrorCode::INVALID_PARAMS)
            && !servers.is_empty()
            && matches!(pending, Pending::Setup { .. } | Pending::Open(_))
            && let Some(mut params) = params
        {
            params["mcpServers"] = json!([]);
            let text = format!(
                "The agent rejected the MCP servers: {}. {}",
                servers.join(", "),
                write::error_text(error.code, &error.message)
            );
            let again = self.request_tracked(&method, params, pending, command, retry);
            if let Some(in_flight) = self.pending.get_mut(&again) {
                in_flight.rejection = Some(lott_core::safe_text(&text));
            }
            return (Some(method), None);
        }
        self.rejection = rejection;
        let applied = match pending {
            Pending::Initialize => {
                self.handshake(outcome);
                true
            }
            Pending::Setup {
                local,
                cwd,
                additional,
            } => {
                self.setup(outcome, local, cwd, additional, command, retry);
                true
            }
            Pending::Open(session) => self.opened(&session, outcome, command, retry),
            Pending::Prompt(session) => self.turn_end(&session, outcome, command, retry),
            Pending::Steering {
                session,
                prompt,
                content,
            } => self.steering(&session, prompt, content, outcome, command, retry),
            Pending::SetOption {
                session,
                option,
                value,
            } => {
                let outcome = match outcome {
                    Ok(result) => {
                        let resolved = result.get("configOptions").map(|options| {
                            let options = self.options(options).unwrap_or_default();
                            self.resolve_options(&session, options)
                        });
                        Ok(resolved)
                    }
                    Err(error) => {
                        self.login_need(&error, command, retry);
                        Err(write::error_text(error.code, &error.message))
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
                true
            }
            Pending::SetMode { session, mode } => {
                let outcome = match outcome {
                    Ok(_) => {
                        if let Some(modes) = self
                            .sessions
                            .get_mut(&session)
                            .and_then(|known| known.modes.as_mut())
                        {
                            modes.current = mode.clone();
                        }
                        Ok(self.synthetic_mode_option(&session).map(|opt| vec![opt]))
                    }
                    Err(error) => {
                        self.login_need(&error, command, retry);
                        Err(write::error_text(error.code, &error.message))
                    }
                };
                self.update(
                    &session,
                    SessionUpdate::OptionSet {
                        option: "mode".into(),
                        value: OptionValue::Select(mode),
                        outcome,
                    },
                );
                true
            }
            Pending::List => {
                if self.last_list_id == Some(id) {
                    self.last_list_id = None;
                    match outcome {
                        Ok(result) => self.list(result),
                        Err(error) => {
                            let text = write::error_text(error.code, &error.message);
                            self.event(AgentEvent::SessionListFailed(text));
                            self.login_need(&error, command, retry);
                        }
                    }
                }
                true
            }
            Pending::SetProvider(provider) => {
                if let Err(error) = outcome {
                    let text = write::error_text(error.code, &error.message);
                    self.event(AgentEvent::ProviderSetFailed { id: provider, text });
                }
                true
            }
            Pending::ListProviders => {
                match outcome {
                    Ok(result) => {
                        let mut flawed = false;
                        let rows = crate::providers::read_list(result, &mut flawed);
                        self.flawed |= flawed;
                        self.event(AgentEvent::ProviderList(rows));
                    }
                    Err(error) => {
                        let text = write::error_text(error.code, &error.message);
                        self.event(AgentEvent::ProviderListFailed(text));
                    }
                }
                true
            }
            Pending::DisableProvider => {
                match outcome {
                    Ok(_) => self.event(AgentEvent::ProviderDisabled),
                    Err(error) => {
                        let text = write::error_text(error.code, &error.message);
                        self.event(AgentEvent::Error(text));
                    }
                }
                true
            }
            Pending::Authenticate => {
                match outcome {
                    Ok(_) => {
                        self.login_hold = false;
                        let skip = self.login_retry_session.take();
                        self.event(AgentEvent::Authenticated);
                        self.send_held_after_login(skip.as_ref());
                    }
                    Err(error) => {
                        let text = write::error_text(error.code, &error.message);
                        self.event(AgentEvent::AuthFailed(text));
                    }
                }
                true
            }
            Pending::Close(session) => {
                let gone = matches!(&outcome, Err(error) if error.code == code(ErrorCode::RESOURCE_NOT_FOUND));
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
                true
            }
            Pending::Logout => {
                match outcome {
                    Ok(_) => self.event(AgentEvent::LoggedOut),
                    Err(error) => {
                        let text = write::error_text(error.code, &error.message);
                        self.event(AgentEvent::LogoutFailed(text));
                    }
                }
                true
            }
            Pending::Delete(session) => {
                match outcome {
                    Ok(_) => self.event(AgentEvent::SessionDeleted(session)),
                    Err(error) if error.code == code(ErrorCode::RESOURCE_NOT_FOUND) => {
                        self.event(AgentEvent::SessionDeleted(session));
                    }
                    Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
                }
                true
            }
            Pending::Archive(session) => {
                match outcome {
                    Ok(_) => {
                        self.closed(&session);
                        self.event(AgentEvent::SessionArchived(session));
                    }
                    Err(error) if error.code == code(ErrorCode::RESOURCE_NOT_FOUND) => {
                        self.closed(&session);
                        self.event(AgentEvent::SessionArchived(session));
                    }
                    Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
                }
                true
            }
            Pending::Unarchive(session) => {
                match outcome {
                    Ok(_) => self.event(AgentEvent::SessionUnarchived {
                        id: session,
                        found: true,
                    }),
                    Err(error) if error.code == code(ErrorCode::RESOURCE_NOT_FOUND) => {
                        self.event(AgentEvent::SessionUnarchived {
                            id: session,
                            found: false,
                        });
                    }
                    Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
                }
                true
            }
            Pending::Title { session, title, .. } => {
                match outcome {
                    Ok(result) => {
                        let title = match result.get("title") {
                            Some(Value::String(title)) => Some(title.clone()),
                            Some(Value::Null) => None,
                            _ => Some(title),
                        };
                        self.event(AgentEvent::TitleSet { session, title });
                    }
                    Err(error) => self.failed_or_login(Some(&session), &error, command, retry),
                }
                true
            }
        };
        let reason = (!applied).then_some(IgnoreReason::UnknownResponse);
        (Some(method), reason)
    }

    /// Show the error of a request, and report a login need on `-32000`.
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

    /// Ask for a login when `error` says that the agent needs one.
    fn login_need(&mut self, error: &TurnError, command: Option<ModelCommand>, retry: bool) {
        if error.code == code(ErrorCode::AUTH_REQUIRED) {
            self.report_login_needed(command, retry, None);
        }
    }

    /// Record a `-32000` login need, holding queued prompts while a login is
    /// opening/in progress, and emit [`AgentEvent::LoginNeeded`].
    fn report_login_needed(
        &mut self,
        command: Option<ModelCommand>,
        retry: bool,
        prompt_session: Option<&SessionId>,
    ) {
        if !retry {
            if !self.login_hold {
                self.login_retry_session = prompt_session.cloned();
            }
            self.login_hold = true;
        }
        self.event(AgentEvent::LoginNeeded {
            command: command.map(Box::new),
            retry,
        });
    }

    /// Show the error of a request.
    fn failed(&mut self, session: Option<&SessionId>, error: &TurnError) {
        let text = write::error_text(error.code, &error.message);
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
            Err(error) => {
                let cause = format!("error {}: {}", error.code, error.message);
                self.out.push(Output::HandshakeFailed(cause));
                return;
            }
        };
        let version = result.get("protocolVersion");
        match version.map(|version| (version, version.as_u64())) {
            Some((_, Some(1))) => {}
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
        self.abilities = abilities(result);
        let mut flawed = false;
        self.auth_methods = result
            .get("authMethods")
            .and_then(|methods| list(methods, &mut flawed, |m, _| read::auth_method(m)))
            .unwrap_or_default();
        self.flawed |= flawed;
        let info = object(result, "agentInfo");
        let name = info
            .and_then(|info| string(info, "title").or_else(|| string(info, "name")))
            .unwrap_or_else(|| self.program.clone());
        self.event(AgentEvent::Handshake(HandshakeInfo {
            protocol: 1,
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
                let login = error.code == code(ErrorCode::AUTH_REQUIRED);
                let text = write::error_text(error.code, &error.message);
                self.session_event(SessionEvent::SetupFailed { local, text, login });
                if login {
                    self.report_login_needed(command, retry, None);
                }
                return;
            }
        };
        let Some(id) = result.as_object().and_then(|r| string(r, "sessionId")) else {
            let text = write::error_text(code(ErrorCode::INTERNAL_ERROR), "no session ID");
            return self.session_event(SessionEvent::SetupFailed {
                local,
                text,
                login: false,
            });
        };
        let id = SessionId::from(id);
        self.sessions.insert(id.clone(), Known::default());
        let config_options = self.extract_setup_options(&id, result);
        match local {
            Some(local) => {
                self.session_event(SessionEvent::Started {
                    local,
                    id: id.clone(),
                    cwd,
                    additional_directories: additional,
                    config_options,
                });
            }
            None => {
                self.session_event(SessionEvent::Opened {
                    id: id.clone(),
                    cwd,
                    additional_directories: additional,
                });
                if !config_options.is_empty() {
                    self.session_event(SessionEvent::Update {
                        session: id.clone(),
                        time: None,
                        update: SessionUpdate::ConfigOptions(config_options),
                    });
                }
            }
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

    /// The result of `session/load` or `session/resume`. It ends the history.
    fn opened(
        &mut self,
        session: &SessionId,
        outcome: Result<&Value, TurnError>,
        command: Option<ModelCommand>,
        retry: bool,
    ) -> bool {
        if !self.sessions.contains_key(session) {
            return false;
        }
        match outcome {
            Ok(result) => {
                let config_options = self.extract_setup_options(session, result);
                if !config_options.is_empty() {
                    // Initial options of a loaded or resumed session write no note.
                    self.session_event(SessionEvent::Update {
                        session: session.clone(),
                        time: None,
                        update: SessionUpdate::ConfigOptions(config_options),
                    });
                }
                // The response ends the history of this session and its children only.
                for member in self.family(session) {
                    self.update(&member, SessionUpdate::StaleToolCalls);
                    if let Some(known) = self.sessions.get_mut(&member) {
                        known.history = false;
                    }
                }
                self.session_event(SessionEvent::Loaded {
                    id: session.clone(),
                });
                self.session_event(SessionEvent::Ready {
                    id: session.clone(),
                });
                self.rejection_note(session);
            }
            Err(error) => {
                let replayed = self.sessions.get(session).is_some_and(|k| k.replayed);
                let login = error.code == code(ErrorCode::AUTH_REQUIRED);
                let not_found = error.code == code(ErrorCode::RESOURCE_NOT_FOUND);
                let text = write::error_text(error.code, &error.message);
                self.forget(session);
                let id = session.clone();
                if replayed {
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
        true
    }

    /// Read the config options and the modes of a setup result and return the
    /// initial list of options for the session.
    fn extract_setup_options(&mut self, session: &SessionId, result: &Value) -> Vec<ConfigOption> {
        let Some(result) = result.as_object() else {
            return Vec::new();
        };
        if let Some(modes) = object(result, "modes")
            && let Some(current) = string(modes, "currentModeId")
        {
            let mut flawed = false;
            let values = modes
                .get("availableModes")
                .and_then(|m| list(m, &mut flawed, |mode, _| mode_value(mode)))
                .unwrap_or_default();
            self.flawed |= flawed;
            if let Some(known) = self.sessions.get_mut(session) {
                known.modes = Some(Modes { current, values });
            }
        }
        let options = result
            .get("configOptions")
            .and_then(|options| self.options(options))
            .unwrap_or_default();
        self.resolve_options(session, options)
    }

    fn options(&mut self, value: &Value) -> Option<Vec<ConfigOption>> {
        let mut flawed = false;
        let options = list(value, &mut flawed, read::config_option);
        self.flawed |= flawed;
        options
    }

    /// Update `agent_options` and return the list that takes effect: the agent
    /// options when non-empty, or the synthetic mode option when `modes` exist.
    fn resolve_options(
        &mut self,
        session: &SessionId,
        options: Vec<ConfigOption>,
    ) -> Vec<ConfigOption> {
        let Some(known) = self.sessions.get_mut(session) else {
            return options;
        };
        known.agent_options = !options.is_empty();
        if options.is_empty() {
            self.synthetic_mode_option(session).into_iter().collect()
        } else {
            options
        }
    }

    /// The agent options replace the list. With no agent option, the mode
    /// option from `modes` is the list, when the session has modes.
    fn replace_options(&mut self, session: &SessionId, options: Vec<ConfigOption>) {
        if !self.sessions.contains_key(session) {
            return;
        }
        let resolved = self.resolve_options(session, options);
        self.update(session, SessionUpdate::ConfigOptions(resolved));
    }

    /// The synthetic mode option from `modes`, when the session has no agent option.
    fn synthetic_mode_option(&self, session: &SessionId) -> Option<ConfigOption> {
        let known = self.sessions.get(session)?;
        let (Some(modes), false) = (&known.modes, known.agent_options) else {
            return None;
        };
        Some(ConfigOption {
            id: "mode".into(),
            name: "Mode".into(),
            description: None,
            category: Some("mode".into()),
            value: ConfigValue::Select {
                current: modes.current.clone(),
                values: modes.values.clone(),
            },
        })
    }

    /// Send the mode option from `modes`, when the session has no agent option.
    fn mode_option(&mut self, session: &SessionId) {
        if let Some(option) = self.synthetic_mode_option(session) {
            self.update(session, SessionUpdate::ConfigOptions(vec![option]));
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

    /// The response to `session/prompt` ends the turn.
    fn turn_end(
        &mut self,
        session: &SessionId,
        outcome: Result<&Value, TurnError>,
        command: Option<ModelCommand>,
        retry: bool,
    ) -> bool {
        let Some(known) = self.sessions.get_mut(session) else {
            return false;
        };
        known.prompt = None;
        // The agent need not report the end of each tool call of the turn.
        self.update(session, SessionUpdate::StaleToolCalls);
        let mut login_required = false;
        match outcome {
            Ok(result) => {
                let result = result.as_object();
                let stop = result
                    .and_then(|r| string(r, "stopReason"))
                    .map(|stop| read::stop_reason(&stop));
                // The token use comes first, so that the summary of the turn has it.
                if let Some(usage) = result.and_then(|r| object(r, "usage")).and_then(token_use) {
                    self.update(session, SessionUpdate::TurnUsage(usage));
                }
                // The agent drops a refused prompt from its context.
                if stop == Some(StopReason::Refusal) {
                    self.update(session, SessionUpdate::TurnDropped);
                }
                self.report_state(session, ReportedState::Idle, stop);
            }
            Err(error) => {
                let login = error.code == code(ErrorCode::AUTH_REQUIRED);
                login_required = login;
                let stop = StopReason::Error(Some(error));
                self.report_state(session, ReportedState::Idle, Some(stop));
                if login {
                    self.report_login_needed(command, retry, Some(session));
                }
            }
        }
        self.cancel_waiting(|waiting| waiting.session.as_ref() == Some(session));
        if !login_required {
            self.send_held(session);
        }
        true
    }

    fn steering(
        &mut self,
        session: &SessionId,
        prompt: PromptId,
        content: PromptContent,
        outcome: Result<&Value, TurnError>,
        command: Option<ModelCommand>,
        retry: bool,
    ) -> bool {
        let Some(known) = self.sessions.get_mut(session) else {
            return false;
        };
        known.steering = false;
        if let Err(error) = &outcome
            && error.code == code(ErrorCode::AUTH_REQUIRED)
        {
            self.report_login_needed(command, retry, Some(session));
            return true;
        }
        let outcome = match outcome {
            Ok(result) => result
                .as_object()
                .and_then(|r| string(r, "outcome"))
                .unwrap_or_default(),
            Err(error) if error.code == code(ErrorCode::METHOD_NOT_FOUND) => {
                // The agent has no steering. Interrupt the turn and send the prompt after it.
                self.abilities.steering = false;
                self.event(AgentEvent::Abilities {
                    abilities: self.abilities.clone(),
                    auth_methods: self.auth_methods.clone(),
                });
                self.hold_first(session, prompt, content, retry);
                if self.busy(session) {
                    self.interrupt(session);
                }
                self.send_held(session);
                return true;
            }
            Err(_) => String::new(),
        };
        match outcome.as_str() {
            "injected" | "startedNewTurn" => {
                self.update(
                    session,
                    SessionUpdate::PromptSent {
                        prompt,
                        content: timeline_prompt_content(content),
                    },
                );
            }
            "promptRequired" => self.hold_first(session, prompt, content, retry),
            _ => {
                self.update(session, SessionUpdate::PromptReturned(content));
                self.event(AgentEvent::Message(NOT_TAKEN.into()));
            }
        }
        self.send_held(session);
        true
    }

    fn hold_first(
        &mut self,
        session: &SessionId,
        prompt: PromptId,
        content: PromptContent,
        retry: bool,
    ) {
        if let Some(known) = self.sessions.get_mut(session) {
            known.held.push_front((prompt, content, retry));
        }
    }

    /// A `session/prompt` request of the session is pending.
    fn busy(&self, session: &SessionId) -> bool {
        self.sessions
            .get(session)
            .is_some_and(|known| known.prompt.is_some())
    }

    /// Send the next held prompt when no request of the session is pending
    /// and no login is in progress.
    fn send_held(&mut self, session: &SessionId) {
        if self.login_hold {
            return;
        }
        let Some(known) = self.sessions.get_mut(session) else {
            return;
        };
        if known.prompt.is_some() || known.steering {
            return;
        }
        if let Some((prompt, content, retry)) = known.held.pop_front() {
            self.send_prompt(session, prompt, content, retry);
        }
    }

    /// Resume draining held prompts after login ends, skipping any session
    /// whose failed prompt is about to be retried first.
    fn send_held_after_login(&mut self, skip: Option<&SessionId>) {
        let mut sessions: Vec<SessionId> = self.sessions.keys().cloned().collect();
        sessions.sort_by(|a, b| a.0.cmp(&b.0));
        for session in sessions {
            if skip == Some(&session) {
                continue;
            }
            self.send_held(&session);
        }
    }

    fn send_prompt(
        &mut self,
        session: &SessionId,
        prompt: PromptId,
        content: PromptContent,
        retry: bool,
    ) {
        let params = json!({
            "sessionId": session.0,
            "prompt": write::prompt(&self.abilities, &content),
        });
        let tracked = ModelCommand::Prompt {
            session: session.clone(),
            prompt,
            content: content.clone(),
        };
        let id = self.request_tracked(
            "session/prompt",
            params,
            Pending::Prompt(session.clone()),
            Some(tracked),
            retry,
        );
        if let Some(known) = self.sessions.get_mut(session) {
            known.prompt = Some(id);
        }
        self.report_state(session, ReportedState::Running, None);
        self.update(
            session,
            SessionUpdate::PromptSent {
                prompt,
                content: timeline_prompt_content(content),
            },
        );
    }

    // The commands of the model.

    fn order(&mut self, command: ModelCommand) {
        self.order_with_retry(command, false);
    }

    fn order_with_retry(&mut self, command: ModelCommand, retry: bool) {
        match command {
            ModelCommand::Retry(inner) => self.order_with_retry(*inner, true),
            ModelCommand::NewSession {
                local,
                cwd,
                additional_directories,
            } => {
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
                        write::setup(abilities, None, &cwd, &additional_directories, servers)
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
            } => self.open(id, cwd, additional_directories, false, retry),
            ModelCommand::ReopenSession {
                id,
                cwd,
                additional_directories,
            } => self.open(id, cwd, additional_directories, true, retry),
            ModelCommand::ForkSession {
                local,
                id,
                cwd,
                additional_directories,
                cursor,
            } => {
                if self.abilities.fork_session {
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
                            let mut params = write::setup(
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
            }
            ModelCommand::CloseSession(id) => self.close(&id, retry),
            ModelCommand::DeleteSession(id) => {
                if self.abilities.delete_session {
                    let tracked = ModelCommand::DeleteSession(id.clone());
                    let params = json!({ "sessionId": id.0 });
                    self.request_tracked(
                        "session/delete",
                        params,
                        Pending::Delete(id),
                        Some(tracked),
                        retry,
                    );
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
                if self.abilities.list_sessions {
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
                    let id = self.request_tracked(
                        "session/list",
                        Value::Object(params),
                        Pending::List,
                        Some(tracked),
                        retry,
                    );
                    self.last_list_id = Some(id);
                }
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
                if self.abilities.rename_session {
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
                    self.request_tracked(
                        "session/set_title",
                        params,
                        pending,
                        Some(tracked),
                        retry,
                    );
                }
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
            } => {
                if !retry && !self.state_hold {
                    self.login_hold = false;
                    self.login_retry_session = None;
                }
                let Some(known) = self.sessions.get_mut(&session) else {
                    return;
                };
                if retry {
                    known.held.push_front((prompt, content, true));
                } else {
                    known.held.push_back((prompt, content, false));
                }
                self.send_held(&session);
            }
            ModelCommand::SendNow {
                session,
                prompt,
                content,
            } => self.send_now(session, prompt, content, retry),
            ModelCommand::Interrupt(session) => self.interrupt(&session),
            // ACP v1 has no stop of one tool call or one terminal.
            ModelCommand::CancelToolCall { .. } | ModelCommand::CancelTerminal { .. } => {}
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
                    // `lott` sends only an option that the user selected.
                    Some(_) => return,
                    None => write::cancelled_permission(),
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
                self.answer(index, write::answer(&answer));
            }
            ModelCommand::Authenticate { method } => {
                let agent_method = self
                    .auth_methods
                    .iter()
                    .any(|m| m.id == method && m.kind == AuthKind::Agent);
                if agent_method {
                    self.login_hold = true;
                    let params = json!({ "methodId": method });
                    self.request("authenticate", params, Pending::Authenticate);
                }
            }
            ModelCommand::CancelAuthenticate => {
                let ids: Vec<u64> = self
                    .pending
                    .iter()
                    .filter(|(_, in_flight)| matches!(in_flight.kind, Pending::Authenticate))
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
                    self.request("logout", json!({}), Pending::Logout);
                }
            }
            ModelCommand::SetMcpServers(servers) => self.mcp_servers = servers,
            ModelCommand::SetLoginHold { active, resume } => {
                self.login_hold = active;
                self.state_hold = active;
                if !active {
                    self.login_retry_session = None;
                    if resume {
                        self.send_held_after_login(None);
                    }
                }
            }
        }
    }

    /// Open a stored session: with `session/load` when the agent has it and
    /// `prefer_resume` is false, or `session/resume` first when reopening after
    /// a restart/terminal login.
    fn open(
        &mut self,
        id: SessionId,
        cwd: PathBuf,
        additional: Vec<PathBuf>,
        prefer_resume: bool,
        retry: bool,
    ) {
        if self.sessions.contains_key(&id) {
            return;
        }
        let (method, history) = if prefer_resume {
            if self.abilities.resume_session {
                ("session/resume", false)
            } else if self.abilities.load_session {
                ("session/load", true)
            } else {
                return;
            }
        } else if self.abilities.load_session {
            ("session/load", true)
        } else if self.abilities.resume_session {
            ("session/resume", false)
        } else {
            return;
        };
        let tracked = if prefer_resume {
            ModelCommand::ReopenSession {
                id: id.clone(),
                cwd: cwd.clone(),
                additional_directories: additional.clone(),
            }
        } else {
            ModelCommand::OpenSession {
                id: id.clone(),
                cwd: cwd.clone(),
                additional_directories: additional.clone(),
            }
        };
        self.request_setup(
            method,
            |abilities, servers| write::setup(abilities, Some(&id.0), &cwd, &additional, servers),
            Pending::Open(id.clone()),
            tracked,
            retry,
        );
        let known = Known {
            history,
            ..Known::default()
        };
        self.sessions.insert(id.clone(), known);
        self.session_event(SessionEvent::Loading {
            id,
            cwd,
            additional_directories: additional,
        });
    }

    /// Cancel the waiting requests of the session and its child sessions.
    /// With the capability, send `session/close`: the session leaves at the
    /// result. If not, cancel a busy turn and forget the session at once.
    fn close(&mut self, id: &SessionId, retry: bool) {
        let Some(known) = self.sessions.get(id) else {
            return;
        };
        if known.closing {
            return;
        }
        let family = self.family(id);
        self.cancel_waiting(|waiting| waiting.session.as_ref().is_some_and(|s| family.contains(s)));
        if self.abilities.close_session {
            if let Some(known) = self.sessions.get_mut(id) {
                known.closing = true;
            }
            let tracked = ModelCommand::CloseSession(id.clone());
            self.request_tracked(
                "session/close",
                json!({ "sessionId": id.0 }),
                Pending::Close(id.clone()),
                Some(tracked),
                retry,
            );
            return;
        }
        if self.busy(id) {
            self.notify("session/cancel", json!({ "sessionId": id.0 }));
        }
        self.closed(id);
    }

    /// Forget the session and tell the model that it left.
    fn closed(&mut self, id: &SessionId) {
        if !self.sessions.contains_key(id) {
            return;
        }
        let family = self.family(id);
        self.cancel_waiting(|waiting| waiting.session.as_ref().is_some_and(|s| family.contains(s)));
        self.forget(id);
        self.session_event(SessionEvent::Closed { id: id.clone() });
    }

    /// The session and each session below it.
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
        // A child session has its own settings; never send a set request for it.
        if known.parent.is_some() {
            return;
        }
        let tracked = ModelCommand::SetOption {
            session: session.clone(),
            option: option.clone(),
            value: value.clone(),
        };
        if !known.agent_options {
            if let (Some(_), "mode", OptionValue::Select(mode)) =
                (&known.modes, option.as_str(), value)
            {
                let params = json!({ "sessionId": session.0, "modeId": mode });
                self.request_tracked(
                    "session/set_mode",
                    params,
                    Pending::SetMode { session, mode },
                    Some(tracked),
                    retry,
                );
            }
            return;
        }
        let params = match &value {
            OptionValue::Select(value) => {
                json!({ "sessionId": session.0, "configId": option, "value": value })
            }
            OptionValue::Boolean(value) => json!({
                "sessionId": session.0,
                "configId": option,
                "type": "boolean",
                "value": value,
            }),
        };
        self.request_tracked(
            "session/set_config_option",
            params,
            Pending::SetOption {
                session,
                option,
                value,
            },
            Some(tracked),
            retry,
        );
    }

    /// Send a prompt into a busy session: with the steering extension when the
    /// agent has it, and after an interrupt if not.
    fn send_now(
        &mut self,
        session: SessionId,
        prompt: PromptId,
        content: PromptContent,
        retry: bool,
    ) {
        if !retry && !self.state_hold {
            self.login_hold = false;
            self.login_retry_session = None;
        }
        let Some(known) = self.sessions.get_mut(&session) else {
            return;
        };
        if known.prompt.is_none() || known.steering {
            if retry {
                known.held.push_front((prompt, content, true));
            } else {
                known.held.push_back((prompt, content, false));
            }
            return self.send_held(&session);
        }
        if self.abilities.steering {
            known.steering = true;
            let tracked = ModelCommand::SendNow {
                session: session.clone(),
                prompt,
                content: content.clone(),
            };
            let params = json!({
                "sessionId": session.0,
                "prompt": write::prompt(&self.abilities, &content),
                "_meta": { "steering": { "idleBehavior": "promptRequired" } },
            });
            let pending = Pending::Steering {
                session: session.clone(),
                prompt,
                content,
            };
            self.request_tracked("_session/steering", params, pending, Some(tracked), retry);
        } else {
            known.held.push_front((prompt, content, retry));
            self.interrupt(&session);
        }
    }

    /// Send `session/cancel`, then cancel each waiting request of the session.
    fn interrupt(&mut self, session: &SessionId) {
        let Some(known) = self.sessions.get(session) else {
            return;
        };
        if known.parent.is_some() && !known.can_cancel {
            return;
        }
        self.notify("session/cancel", json!({ "sessionId": session.0 }));
        self.cancel_waiting(|waiting| waiting.session.as_ref() == Some(session));
    }

    /// Answer each waiting request that `test` selects with a cancel.
    fn cancel_waiting(&mut self, test: impl Fn(&Waiting) -> bool) {
        let mut index = 0;
        while index < self.waiting.len() {
            if test(&self.waiting[index]) {
                let result = match self.waiting[index].kind {
                    WaitingKind::Permission { .. } => write::cancelled_permission(),
                    WaitingKind::Question { .. } => write::cancelled_question(),
                };
                self.answer(index, result);
            } else {
                index += 1;
            }
        }
    }

    /// Answer the waiting request at `index` and remove it.
    fn answer(&mut self, index: usize, result: Value) {
        let waiting = self.waiting.remove(index);
        self.respond(&waiting.raw, Some(&waiting.method), result);
        match waiting.session {
            Some(session) => self.update(&session, SessionUpdate::RequestEnded(waiting.id)),
            None => self.event(AgentEvent::RequestEnded(waiting.id)),
        }
    }

    // The requests of the agent.

    fn agent_request(&mut self, id: Value, method: &str, params: Option<&Value>) {
        let params = params.and_then(Value::as_object);
        let done = match method {
            "session/request_permission" => self.permission(&id, params),
            "elicitation/create" => self.question(&id, params),
            _ => Err(ErrorCode::METHOD_NOT_FOUND),
        };
        if let Err(error) = done {
            self.respond_error(&id, Some(method), error, None);
        }
    }

    /// The error for a session that `lott` does not know.
    fn unknown_session(
        &mut self,
        id: &Value,
        method: &str,
        session: &str,
    ) -> Result<(), ErrorCode> {
        let data = json!({ "sessionId": session });
        self.respond_error(id, Some(method), ErrorCode::RESOURCE_NOT_FOUND, Some(data));
        Ok(())
    }

    fn permission(&mut self, id: &Value, params: Option<&Object>) -> Result<(), ErrorCode> {
        let invalid = ErrorCode::INVALID_PARAMS;
        let params = params.ok_or(invalid)?;
        let session = string(params, "sessionId").ok_or(invalid)?;
        let tool_call = object(params, "toolCall").ok_or(invalid)?;
        // Content that is hidden from the user never reaches the model.
        let tool_call = &*read::visible(tool_call).unwrap_or(std::borrow::Cow::Borrowed(tool_call));
        let tool_call_id = string(tool_call, "toolCallId").ok_or(invalid)?;
        let options = params
            .get("options")
            .filter(|o| o.is_array())
            .ok_or(invalid)?;
        let session = SessionId::from(session);
        if !self.sessions.contains_key(&session) {
            return self.unknown_session(id, "session/request_permission", &session.0);
        }
        let mut flawed = false;
        let options =
            list(options, &mut flawed, |o, _| read::permission_option(o)).unwrap_or_default();
        self.flawed |= flawed;
        self.tool_call(&session, tool_call);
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
        let pending = PendingRequest {
            id: request,
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some(ToolCallId::from(tool_call_id)),
                options,
            },
        };
        self.update(&session, SessionUpdate::RequestWaiting(pending));
        Ok(())
    }

    fn question(&mut self, id: &Value, params: Option<&Object>) -> Result<(), ErrorCode> {
        let invalid = ErrorCode::INVALID_PARAMS;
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
                let schema = read::form_schema(schema, &mut flawed);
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
                match &session {
                    Some(session) if self.sessions.contains_key(session) => self.update(
                        session,
                        SessionUpdate::Note(Note {
                            kind: NoteKind::Warning,
                            text,
                        }),
                    ),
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

    /// Apply a notification. Return `Some(reason)` when `lott` ignores it.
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
        let update = read::visible(update)?;
        let update = &*update;
        let Some(kind) = string(update, "sessionUpdate") else {
            return Some(IgnoreReason::Malformed);
        };
        let mut flawed = false;
        let block = |flawed: &mut bool| {
            let block = update.get("content").and_then(read::content_block);
            if block.is_none() {
                *flawed = true;
            }
            block
        };
        let effect = match kind.as_str() {
            "user_message_chunk" | "agent_message_chunk" | "agent_thought_chunk" => {
                let kind = match kind.as_str() {
                    "user_message_chunk" => MessageKind::User,
                    "agent_message_chunk" => MessageKind::Agent,
                    _ => MessageKind::Thought,
                };
                block(&mut flawed).map(|block| SessionUpdate::MessageChunk {
                    kind,
                    id: string(update, "messageId").map(Into::into),
                    block,
                })
            }
            "tool_call" | "tool_call_update" => {
                return (!self.tool_call(&session, update)).then_some(IgnoreReason::Malformed);
            }
            "plan" => update
                .get("entries")
                .and_then(|entries| list(entries, &mut flawed, |e, _| read::plan_entry(e)))
                .map(|entries| SessionUpdate::Plan {
                    id: "default".into(),
                    plan: Plan::Items(entries),
                }),
            "plan_update" => object(update, "plan").and_then(|plan| {
                let id = string(plan, "planId")?;
                let plan = match string(plan, "type")?.as_str() {
                    "items" => Plan::Items(list(plan.get("entries")?, &mut flawed, |e, _| {
                        read::plan_entry(e)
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
                .and_then(|commands| list(commands, &mut flawed, |c, _| read::command(c)))
                .map(SessionUpdate::Commands),
            "current_mode_update" => {
                let Some(mode) = string(update, "currentModeId") else {
                    return Some(IgnoreReason::Malformed);
                };
                if let Some(modes) = self
                    .sessions
                    .get_mut(&session)
                    .and_then(|known| known.modes.as_mut())
                {
                    modes.current = mode;
                }
                self.mode_option(&session);
                return None;
            }
            "config_option_update" => {
                let Some(options) = update.get("configOptions").and_then(|o| self.options(o))
                else {
                    return Some(IgnoreReason::Malformed);
                };
                self.replace_options(&session, options);
                return None;
            }
            "session_info_update" => Some(SessionUpdate::Info {
                title: patch(update, "title", text),
                updated_at: patch(update, "updatedAt", read::timestamp),
            }),
            "usage_update" => {
                let used = update.get("used").and_then(Value::as_u64);
                let size = update.get("size").and_then(Value::as_u64);
                used.zip(size).map(|(used, size)| SessionUpdate::Usage {
                    context: Field::Value(ContextUse { used, size }),
                    cost: keep(update, "cost", cost),
                })
            }
            "notice" => string(update, "title")
                .filter(|title| !title.is_empty())
                .map(|title| {
                    SessionUpdate::Notice(Notice {
                        severity: read::severity(&string(update, "severity").unwrap_or_default()),
                        title,
                        description: string(update, "description"),
                    })
                }),
            "compaction_update" => string(update, "compactionId").map(|id| {
                SessionUpdate::Compaction(CompactionUpdate {
                    id: id.into(),
                    status: keep(update, "status", compaction_status),
                    summary: patch(update, "summary", |summary| {
                        list(summary, &mut flawed, |b, _| read::content_block(b))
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
                        list(content, &mut flawed, |b, _| read::content_block(b))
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
            "cursor_update" => read::cursor_update(update),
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

    /// Apply `tool_call` or `tool_call_update`, with the terminal data of its
    /// `_meta`: the terminal information, the content, the output, the exit.
    /// Both read the same fields. A field that is absent or `null` keeps its value.
    fn tool_call(&mut self, session: &SessionId, update: &Object) -> bool {
        let Some(id) = string(update, "toolCallId") else {
            return false;
        };
        let mut flawed = false;
        let content = update
            .get("content")
            .and_then(|c| list(c, &mut flawed, |item, _| read::tool_content(item)));
        let locations = update
            .get("locations")
            .and_then(|l| list(l, &mut flawed, |item, _| read::location(item)));
        self.flawed |= flawed;
        // A raw value of `null` keeps the stored value.
        let json_text = |value: &Value| (!value.is_null()).then(|| value.to_string());
        let call = ToolCallUpdate {
            id: id.into(),
            title: keep(update, "title", text),
            name: keep(update, "name", text),
            kind: keep(update, "kind", read::tool_kind),
            status: keep(update, "status", read::tool_status),
            content: content.clone().map_or(Field::Keep, Field::Value),
            locations: locations.map_or(Field::Keep, Field::Value),
            raw_input: keep(update, "rawInput", json_text),
            raw_output: keep(update, "rawOutput", json_text),
            can_cancel: Field::Keep,
        };
        let meta = object(update, "_meta");
        let meta_part = |key: &str| meta.and_then(|m| object(m, key));
        if let Some(info) = meta_part("terminal_info")
            && let Some(terminal) = string(info, "terminal_id")
        {
            let cwd = string(info, "cwd").map(PathBuf::from);
            self.make_terminal(session, terminal.into(), cwd);
        }
        self.update(session, SessionUpdate::ToolCall(Box::new(call)));
        for item in content.iter().flatten() {
            if let ToolContent::Terminal(terminal) = item {
                self.make_terminal(session, terminal.clone(), None);
            }
        }
        for key in ["terminal_output", "terminal_output_delta"] {
            if let Some(output) = meta_part(key)
                && let (Some(terminal), Some(data)) =
                    (string(output, "terminal_id"), string(output, "data"))
            {
                let data = TerminalData::Output(data.into_bytes());
                self.terminal_data(session, terminal.into(), data);
            }
        }
        if let Some(exit) = meta_part("terminal_exit")
            && let Some(terminal) = string(exit, "terminal_id")
        {
            let exit = TerminalExit {
                code: exit
                    .get("exit_code")
                    .and_then(Value::as_i64)
                    .and_then(|code| i32::try_from(code).ok()),
                signal: string(exit, "signal"),
            };
            self.terminal_data(session, terminal.into(), TerminalData::Exit(exit));
        }
        true
    }

    /// Make a display terminal that the session does not have, and apply the
    /// data that arrived before it.
    fn make_terminal(&mut self, session: &SessionId, id: TerminalId, cwd: Option<PathBuf>) {
        let Some(known) = self.sessions.get_mut(session) else {
            return;
        };
        if !known.terminals.insert(id.clone()) {
            return;
        }
        let early = known.early.remove(&id).unwrap_or_default();
        let terminal = TerminalUpdate {
            id: id.clone(),
            cwd: cwd.map_or(Field::Keep, Field::Value),
            ..TerminalUpdate::default()
        };
        self.update(session, SessionUpdate::Terminal(terminal));
        for data in early {
            self.terminal_data(session, id.clone(), data);
        }
    }

    /// Apply output or an exit, or hold it until the terminal appears.
    fn terminal_data(&mut self, session: &SessionId, id: TerminalId, data: TerminalData) {
        let Some(known) = self.sessions.get_mut(session) else {
            return;
        };
        if !known.terminals.contains(&id) {
            known.early.entry(id).or_default().push(data);
            return;
        }
        let update = match data {
            TerminalData::Output(data) => SessionUpdate::TerminalOutput { id, data },
            TerminalData::Exit(exit) => SessionUpdate::Terminal(TerminalUpdate {
                id,
                exit: Field::Value(exit),
                ..TerminalUpdate::default()
            }),
        };
        self.update(session, update);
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
        let capabilities = |value: &Value| value.as_object().map(|c| has_object(c, "cancel"));
        let mut can_cancel = patch(update, "capabilities", capabilities);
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

/// The abilities of the agent from the `initialize` result. A value of the
/// wrong type is absent.
fn abilities(result: &Object) -> Abilities {
    let empty = Object::new();
    let agent = object(result, "agentCapabilities").unwrap_or(&empty);
    let session = object(agent, "sessionCapabilities").unwrap_or(&empty);
    let prompt = object(agent, "promptCapabilities").unwrap_or(&empty);
    let auth = object(agent, "auth").unwrap_or(&empty);
    let steering = object(result, "_meta")
        .and_then(|meta| object(meta, "steering"))
        .is_some_and(|steering| is_true(steering, "supported"));
    Abilities {
        list_sessions: has_object(session, "list"),
        load_session: is_true(agent, "loadSession"),
        resume_session: has_object(session, "resume"),
        close_session: has_object(session, "close"),
        delete_session: has_object(session, "delete"),
        fork_session: has_object(session, "fork"),
        rename_session: has_object(session, "title"),
        additional_directories: has_object(session, "additionalDirectories"),
        logout: has_object(auth, "logout"),
        image_prompt: is_true(prompt, "image"),
        audio_prompt: is_true(prompt, "audio"),
        embedded_context: is_true(prompt, "embeddedContext"),
        steering,
        // Every v1 agent accepts `stdio` servers.
        mcp_stdio: true,
        mcp_http: object(agent, "mcpCapabilities").is_some_and(|mcp| is_true(mcp, "http")),
        mcp_sse: object(agent, "mcpCapabilities").is_some_and(|mcp| is_true(mcp, "sse")),
        archive: has_object(session, "archive"),
        providers: has_object(agent, "providers"),
        no_sessions: false,
    }
}

/// One value of the mode option from an entry of `availableModes`.
fn mode_value(value: &Value) -> Option<SelectValue> {
    let mode = value.as_object()?;
    Some(SelectValue {
        id: string(mode, "id")?,
        name: string(mode, "name")?,
        description: string(mode, "description"),
        group: None,
    })
}

pub(crate) fn stored_session(value: &Value) -> Option<StoredSession> {
    let session = value.as_object()?;
    Some(StoredSession {
        id: string(session, "sessionId")?.into(),
        cwd: PathBuf::from(string(session, "cwd")?),
        title: string(session, "title"),
        updated_at: session.get("updatedAt").and_then(read::timestamp),
    })
}

/// The token use of a turn. It needs the input count or the output count.
pub(crate) fn token_use(usage: &Object) -> Option<TokenUse> {
    let count = |key| usage.get(key).and_then(Value::as_u64);
    let (input, output) = (count("inputTokens"), count("outputTokens"));
    if input.is_none() && output.is_none() {
        return None;
    }
    Some(TokenUse {
        input,
        output,
        total: count("totalTokens").unwrap_or(input.unwrap_or(0) + output.unwrap_or(0)),
        thought: count("thoughtTokens"),
        cached_read: count("cachedReadTokens"),
        cached_write: count("cachedWriteTokens"),
    })
}

pub(crate) fn cost(value: &Value) -> Option<Cost> {
    let cost = value.as_object()?;
    Some(Cost {
        amount: cost.get("amount")?.as_f64()?,
        currency: string(cost, "currency")?,
    })
}

pub(crate) fn compaction_status(value: &Value) -> Option<CompactionStatus> {
    Some(match value.as_str()? {
        "in_progress" => CompactionStatus::InProgress,
        "completed" => CompactionStatus::Completed,
        "failed" => CompactionStatus::Failed,
        "cancelled" => CompactionStatus::Cancelled,
        other => CompactionStatus::Unknown(other.to_owned()),
    })
}

/// The text of an error: a string, or an object with a message.
pub(crate) fn error_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Object(error) => string(error, "message"),
        _ => None,
    }
}

/// The state of a child session. An idle state has a stop reason.
pub(crate) fn child_state(value: &Value) -> Option<ChildState> {
    let state = value.as_object()?;
    let reported = read::reported_state(&string(state, "state")?);
    let stop_reason = if reported == ReportedState::Idle {
        match (string(state, "stopReason"), state.get("error")) {
            (_, Some(error)) if error.is_object() => {
                Some(StopReason::Error(Some(read::error(error))))
            }
            (Some(stop), _) => Some(read::stop_reason(&stop)),
            (None, _) => None,
        }
    } else {
        None
    };
    Some(ChildState {
        state: reported,
        stop_reason,
    })
}

/// A prompt suggestion: its blocks, when each one is text or a resource link.
pub(crate) fn suggestion(value: &Value) -> Option<PromptContent> {
    let blocks = value.as_object()?.get("prompt")?.as_array()?;
    let content: Vec<ContentBlock> = blocks
        .iter()
        .map(read::content_block)
        .collect::<Option<_>>()?;
    let sendable = content
        .iter()
        .all(|b| matches!(b, ContentBlock::Text(_) | ContentBlock::ResourceLink { .. }));
    (sendable && !content.is_empty()).then_some(content)
}

/// Wire metadata extracted from one received line.
struct Received {
    kind: EntryKind,
    method: Option<String>,
    session_update: Option<String>,
    request_id: Option<String>,
    text: String,
    ignored: Option<IgnoreReason>,
}

/// Format a JSON-RPC `id` value as display text (`7`, `req-1`).
pub(crate) fn id_text(id: &Value) -> Option<String> {
    match id {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// Replace each `env` value of every auth method in an `initialize` response with `"***"`.
/// Returns `true` if any value was replaced.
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
        if let Some(obj) = method.as_object_mut() {
            if let Some(env) = obj.get_mut("env").and_then(Value::as_object_mut) {
                for val in env.values_mut() {
                    *val = Value::String("***".to_owned());
                    changed = true;
                }
            }
            if let Some(env) = obj
                .get_mut("_meta")
                .and_then(Value::as_object_mut)
                .and_then(|m| m.get_mut("terminal-auth"))
                .and_then(Value::as_object_mut)
                .and_then(|t| t.get_mut("env"))
                .and_then(Value::as_object_mut)
            {
                for val in env.values_mut() {
                    *val = Value::String("***".to_owned());
                    changed = true;
                }
            }
        }
    }
    changed
}
