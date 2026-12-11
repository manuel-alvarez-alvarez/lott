//! Fake agent for tests. Other crates use it as a development dependency only.
//!
//! The fake agent speaks ACP v1 or ACP v2 on stdio. A [`Script`] tells it
//! each step. The helpers with `v2` in their name build ACP v2 messages.
//! The steps can also break the protocol, so that tests can check failures.
//! The agent reads the script from the file that [`SCRIPT_VARIABLE`] names.
//!
//! The agent never outlives its test. It exits when the process that started
//! it ends, and a [`Step::WaitForFile`] ends after [`WAIT_LIMIT`]. On Linux,
//! the kernel also kills it with `SIGKILL` when the thread that started it ends.

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub mod bridge;

pub use bridge::Bridge;

/// The environment variable that names the script file.
pub const SCRIPT_VARIABLE: &str = "LOTT_FAKE_AGENT_SCRIPT";

/// The environment variable that makes the agent speak ACP v2 through a
/// [`Bridge`]. The script stays in the v1 form: each line that the agent
/// writes changes to v2, and each line that it reads changes to the v1 view.
pub const V2_VARIABLE: &str = "LOTT_FAKE_AGENT_V2";

/// The longest time that [`Step::WaitForFile`] waits. After it, the agent
/// exits with [`TIMEOUT_STATUS`].
pub const WAIT_LIMIT: Duration = Duration::from_secs(60);
/// The environment variable that sets the wait limit in milliseconds, in
/// place of [`WAIT_LIMIT`].
pub const WAIT_LIMIT_VARIABLE: &str = "LOTT_FAKE_AGENT_WAIT_LIMIT_MS";
/// The exit status after the end of [`WAIT_LIMIT`].
pub const TIMEOUT_STATUS: u8 = 124;
/// The exit status after the end of the process that started the agent.
pub const ORPHAN_STATUS: u8 = 125;
/// The time between two checks of a wait.
const TICK: Duration = Duration::from_millis(10);

/// One step of a script.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// Append a [`Record`] of this process as one JSON line to `path`.
    Record {
        path: PathBuf,
    },
    /// Read one line from standard input. Append it to `save`. A message
    /// with an ID sets the request that `Respond` answers.
    /// At the end of the input, exit with status 0.
    Read {
        save: Option<PathBuf>,
    },
    /// Read each line until the end of the input. Append each line to `save`.
    ReadAll {
        save: Option<PathBuf>,
    },
    /// Write `line` to standard output.
    Write {
        line: String,
    },
    /// Answer the last request that the agent read with `result`.
    Respond {
        result: Value,
    },
    /// Answer the last request that the agent read with an error.
    RespondError {
        code: i64,
        message: String,
    },
    /// Answer the oldest unread-response request with `method` using `result`.
    RespondFor {
        method: String,
        result: Value,
    },
    /// Answer the oldest unread-response request with `method` using an error.
    RespondForError {
        method: String,
        code: i64,
        message: String,
    },
    /// Write `line` to standard error.
    Stderr {
        line: String,
    },
    /// Write `count` bytes to standard error.
    StderrBytes {
        count: usize,
    },
    /// Wait `milliseconds`. Exit when the process that started the agent ends.
    Sleep {
        milliseconds: u64,
    },
    /// Wait until `path` exists on disk. Exit when the process that started
    /// the agent ends, or after [`WAIT_LIMIT`] or [`WAIT_LIMIT_VARIABLE`].
    WaitForFile {
        path: PathBuf,
    },
    /// Create or append an empty line to `path`.
    Touch {
        path: PathBuf,
    },
    Exit {
        status: u8,
    },
    /// Close standard output and continue.
    CloseStdout,
    /// If `arg` is present among the command-line arguments of this process,
    /// run `then` and exit.
    IfArg {
        arg: String,
        then: Vec<Step>,
    },
    /// If `path` exists on disk, run `then` and exit.
    IfFileExists {
        path: PathBuf,
        then: Vec<Step>,
    },
    /// Read one line from standard input (trimmed of line endings) and append
    /// it to `save`.
    ReadStdinLine {
        save: PathBuf,
    },
}

/// What [`Step::Record`] writes about the agent process.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub pid: u32,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
}

/// The steps of the fake agent. After the last step, the agent reads its
/// input until the end, and then exits with status 0.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Script(pub Vec<Step>);

impl Script {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn then(mut self, step: Step) -> Self {
        self.0.push(step);
        self
    }

    /// Read the `initialize` request and answer it with `result`.
    #[must_use]
    pub fn handshake(self, result: Value) -> Self {
        self.then(Step::Read { save: None })
            .then(Step::Respond { result })
    }

    /// Read one `session/new` request, save it to `save` when given, and
    /// answer it with the session `session_id`.
    #[must_use]
    pub fn new_session(self, session_id: &str, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save }).then(Step::Respond {
            result: json!({ "sessionId": session_id }),
        })
    }

    /// Read one `session/new` request, save it to `save` when given, and
    /// answer it with `result`.
    #[must_use]
    pub fn new_session_with(self, result: Value, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
            .then(Step::Respond { result })
    }

    /// Read one request, save it to `save` when given, and answer it with `result`.
    #[must_use]
    pub fn read_and_respond(self, save: Option<PathBuf>, result: Value) -> Self {
        self.then(Step::Read { save })
            .then(Step::Respond { result })
    }

    /// Read one request, save it to `save` when given, and answer it with an error.
    #[must_use]
    pub fn read_and_respond_error(self, save: Option<PathBuf>, code: i64, message: &str) -> Self {
        self.then(Step::Read { save }).then(Step::RespondError {
            code,
            message: message.to_owned(),
        })
    }

    /// Read one `session/new` request and answer it with an error.
    #[must_use]
    pub fn new_session_error(self, code: i64, message: &str) -> Self {
        self.then(Step::Read { save: None })
            .then(Step::RespondError {
                code,
                message: message.to_owned(),
            })
    }

    /// Read one `session/prompt` request and save it to `save` when given.
    #[must_use]
    pub fn read_prompt(self, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
    }

    /// Answer the last request that the agent read, a `session/prompt`, with
    /// the stop reason `stop_reason`.
    #[must_use]
    pub fn end_turn(self, stop_reason: &str) -> Self {
        self.then(Step::Respond {
            result: json!({ "stopReason": stop_reason }),
        })
    }

    /// Answer the last request that the agent read, a `session/prompt`, with
    /// the stop reason `end_turn` and the token use of the turn.
    #[must_use]
    pub fn end_turn_with_usage(self, input: u64, output: u64) -> Self {
        self.then(Step::Respond {
            result: json!({
                "stopReason": "end_turn",
                "usage": {
                    "inputTokens": input,
                    "outputTokens": output,
                    "totalTokens": input + output,
                },
            }),
        })
    }

    /// Answer the last request that the agent read, a `session/prompt`, with
    /// an error.
    #[must_use]
    pub fn fail_turn(self, code: i64, message: &str) -> Self {
        self.then(Step::RespondError {
            code,
            message: message.to_owned(),
        })
    }

    /// Read one `_session/steering` request and save it to `save` when given.
    #[must_use]
    pub fn read_steering(self, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
    }

    /// Answer the oldest pending `_session/steering` request with `outcome`.
    #[must_use]
    pub fn steer_outcome(self, outcome: &str) -> Self {
        self.then(Step::RespondFor {
            method: "_session/steering".to_owned(),
            result: json!({ "outcome": outcome }),
        })
    }

    /// Answer the oldest pending `_session/steering` request with an error.
    #[must_use]
    pub fn fail_steering(self, code: i64, message: &str) -> Self {
        self.then(Step::RespondForError {
            method: "_session/steering".to_owned(),
            code,
            message: message.to_owned(),
        })
    }

    /// Answer the oldest pending `session/prompt` request with `stop_reason`.
    #[must_use]
    pub fn end_prompt(self, stop_reason: &str) -> Self {
        self.then(Step::RespondFor {
            method: "session/prompt".to_owned(),
            result: json!({ "stopReason": stop_reason }),
        })
    }

    /// Read one `session/list` request, save it when given, and answer it with
    /// `sessions` and optional `next_cursor`.
    #[must_use]
    pub fn list_sessions(
        self,
        sessions: Value,
        next_cursor: Option<&str>,
        save: Option<PathBuf>,
    ) -> Self {
        let mut result = json!({ "sessions": sessions });
        if let Some(cursor) = next_cursor {
            result["nextCursor"] = json!(cursor);
        }
        self.read_and_respond(save, result)
    }

    /// Read one `session/list` request, save it when given, and answer it with an error.
    #[must_use]
    pub fn list_sessions_error(self, code: i64, message: &str, save: Option<PathBuf>) -> Self {
        self.read_and_respond_error(save, code, message)
    }

    /// Read one `authenticate` request and answer it with `{}`.
    #[must_use]
    pub fn authenticate_ok(self, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
            .then(Step::Respond { result: json!({}) })
    }

    /// Read one `authenticate` request and answer it with an error.
    #[must_use]
    pub fn authenticate_error(self, code: i64, message: &str, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save }).then(Step::RespondError {
            code,
            message: message.to_owned(),
        })
    }

    /// Read one `logout` request and answer it with `{}`.
    #[must_use]
    pub fn logout_ok(self, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
            .then(Step::Respond { result: json!({}) })
    }

    /// Read one `logout` request and answer it with an error.
    #[must_use]
    pub fn logout_error(self, code: i64, message: &str, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save }).then(Step::RespondError {
            code,
            message: message.to_owned(),
        })
    }

    /// Read one `session/resume` request and answer it with `{}`.
    #[must_use]
    pub fn resume_session(self, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
            .then(Step::Respond { result: json!({}) })
    }

    /// Send a `tool_call` update of `session`.
    #[must_use]
    pub fn tool_call(self, session: &str, id: &str, title: &str, status: &str) -> Self {
        self.then(Step::Write {
            line: tool_call_message(session, id, title, status),
        })
    }

    /// Send a `tool_call_update` of `session` with the fields `fields`.
    #[must_use]
    pub fn tool_call_update(self, session: &str, id: &str, fields: Value) -> Self {
        self.then(Step::Write {
            line: tool_call_update_message(session, id, fields),
        })
    }

    /// Send a `subagent_update` of `session` for the child `child` with the
    /// fields `fields`, as the capability `subagents` tells.
    #[must_use]
    pub fn subagent_update(self, session: &str, child: &str, fields: Value) -> Self {
        self.then(Step::Write {
            line: subagent_update_message(session, child, fields),
        })
    }

    /// Send a `session_message` of `session` with the message ID `id` and
    /// the fields `fields`.
    #[must_use]
    pub fn session_message(self, session: &str, id: &str, fields: Value) -> Self {
        self.then(Step::Write {
            line: session_message_message(session, id, fields),
        })
    }

    /// Send an `agent_message_chunk` of `session`.
    #[must_use]
    pub fn agent_message(self, session: &str, text: &str) -> Self {
        self.then(Step::Write {
            line: agent_message_chunk(session, text),
        })
    }

    /// Read one line from standard input and append it to `path`.
    #[must_use]
    pub fn read_to(self, path: &Path) -> Self {
        self.then(Step::Read {
            save: Some(path.to_path_buf()),
        })
    }

    /// Send the output of the display terminal `terminal` of the tool call
    /// `id`, as the v1 extension `terminal_output` tells.
    #[must_use]
    pub fn terminal_output(self, session: &str, id: &str, terminal: &str, data: &str) -> Self {
        self.tool_call_update(
            session,
            id,
            json!({ "_meta": { "terminal_output": { "terminal_id": terminal, "data": data } } }),
        )
    }

    /// Send a `session/request_permission` request with the ID `id`.
    #[must_use]
    pub fn request_permission(
        self,
        id: impl Into<Value>,
        session: &str,
        tool_call: Value,
        options: Value,
    ) -> Self {
        self.then(Step::Write {
            line: permission_request(id, session, tool_call, options),
        })
    }

    /// Send an `elicitation/create` request with the ID `id`. `params` has the
    /// mode and the message, and the session when the question has one.
    #[must_use]
    pub fn request_question(self, id: impl Into<Value>, params: Value) -> Self {
        self.then(Step::Write {
            line: request(id, "elicitation/create", params),
        })
    }

    /// Send a form question for `session` with `schema` as its `requestedSchema`.
    #[must_use]
    pub fn request_form(
        self,
        id: impl Into<Value>,
        session: &str,
        message: &str,
        schema: Value,
    ) -> Self {
        self.request_question(
            id,
            json!({
                "sessionId": session,
                "mode": "form",
                "message": message,
                "requestedSchema": schema,
            }),
        )
    }

    /// Send a URL question for `session`. `session` `None` makes a question of
    /// the connection, which needs the JSON-RPC ID `id` as its `requestId`.
    #[must_use]
    pub fn request_url(
        self,
        id: u64,
        session: Option<&str>,
        message: &str,
        elicitation_id: &str,
        url: &str,
    ) -> Self {
        let mut params = json!({
            "mode": "url",
            "message": message,
            "elicitationId": elicitation_id,
            "url": url,
        });
        match session {
            Some(session) => params["sessionId"] = json!(session),
            None => params["requestId"] = json!(id),
        }
        self.request_question(id, params)
    }

    /// Send `elicitation/complete` for the URL question `elicitation_id`.
    #[must_use]
    pub fn complete_question(self, elicitation_id: &str) -> Self {
        self.then(Step::Write {
            line: notification(
                "elicitation/complete",
                json!({ "elicitationId": elicitation_id }),
            ),
        })
    }

    /// Send `$/cancel_request` for the request of the agent with the ID `id`.
    #[must_use]
    pub fn cancel_request(self, id: impl Into<Value>) -> Self {
        self.then(Step::Write {
            line: cancel_request(id),
        })
    }

    /// Read one line of `lott` and append it to `save`. It is the response to
    /// a request of the agent, or any other message.
    #[must_use]
    pub fn read_line(self, save: Option<PathBuf>) -> Self {
        self.then(Step::Read { save })
    }

    /// Wait until the test creates the file `path`.
    #[must_use]
    pub fn wait_for(self, path: &str) -> Self {
        self.then(Step::WaitForFile { path: path.into() })
    }

    /// Read one `session/load` or `session/resume` request, save it when
    /// given, and answer it with an empty result.
    #[must_use]
    pub fn open_session(self, save: Option<PathBuf>) -> Self {
        self.read_and_respond(save, json!({}))
    }

    /// Read one `session/fork` request, save it when given, and answer it
    /// with the session `session_id`.
    #[must_use]
    pub fn fork_session(self, session_id: &str, save: Option<PathBuf>) -> Self {
        self.read_and_respond(save, json!({ "sessionId": session_id }))
    }

    /// Read one `session/set_title` request, save it when given, and answer
    /// it with `title`.
    #[must_use]
    pub fn set_title(self, title: &str, save: Option<PathBuf>) -> Self {
        self.read_and_respond(save, json!({ "title": title }))
    }

    /// Write the script to `path`.
    ///
    /// # Panics
    ///
    /// Panics when the file cannot be written.
    pub fn write_to(&self, path: &Path) {
        let text = serde_json::to_string(self).expect("a script is JSON");
        std::fs::write(path, text).expect("the script file is written");
    }
}

/// A valid ACP v1 `initialize` result, with the given agent information.
pub fn initialize_result(name: Option<&str>, title: Option<&str>) -> Value {
    let mut result = json!({
        "protocolVersion": 1,
        "agentCapabilities": {},
        "authMethods": [],
    });
    if let Some(name) = name {
        let mut info = json!({ "name": name, "version": "0.0.0" });
        if let Some(title) = title {
            info["title"] = json!(title);
        }
        result["agentInfo"] = info;
    }
    result
}

/// A valid ACP v1 `initialize` result with these agent capabilities.
pub fn initialize_result_with(capabilities: Value) -> Value {
    let mut result = initialize_result(Some("fake"), None);
    result["agentCapabilities"] = capabilities;
    result
}

/// A valid ACP v1 `initialize` result with the steering extension enabled.
pub fn initialize_result_with_steering(name: Option<&str>, title: Option<&str>) -> Value {
    let mut result = initialize_result(name, title);
    result["_meta"] = json!({ "steering": { "supported": true } });
    result
}

/// A valid ACP v1 `initialize` result with agent info, capabilities and auth methods.
pub fn initialize_result_with_auth(
    name: Option<&str>,
    title: Option<&str>,
    capabilities: Value,
    auth_methods: Value,
) -> Value {
    let mut result = initialize_result(name, title);
    result["agentCapabilities"] = capabilities;
    result["authMethods"] = auth_methods;
    result
}

/// A valid ACP v2 `initialize` result with these capabilities and the agent
/// information of the fake agent.
pub fn initialize_result_v2(capabilities: Value) -> Value {
    json!({
        "protocolVersion": 2,
        "info": { "name": "fake", "version": "0.0.0" },
        "capabilities": capabilities,
    })
}

/// An ACP v2 `state_update` of `session` with these fields, as one line.
pub fn state_update_v2(session: &str, fields: Value) -> String {
    session_update(session, with_kind("state_update", fields))
}

/// An ACP v2 `terminal_update` of `session` with these fields, as one line.
pub fn terminal_update_v2(session: &str, terminal: &str, fields: Value) -> String {
    let mut update = with_kind("terminal_update", fields);
    update["terminalId"] = json!(terminal);
    session_update(session, update)
}

/// An ACP v2 whole message of the kind `kind` (`user_message`,
/// `agent_message` or `agent_thought`) with one text block, as one line.
pub fn message_v2(session: &str, kind: &str, message_id: &str, text: &str) -> String {
    let fields = json!({ "messageId": message_id, "content": [{ "type": "text", "text": text }] });
    session_update(session, with_kind(kind, fields))
}

/// An update object of the kind `kind` with the fields of `fields`.
fn with_kind(kind: &str, fields: Value) -> Value {
    let mut update = json!({ "sessionUpdate": kind });
    if let Value::Object(fields) = fields {
        for (key, value) in fields {
            update[key] = value;
        }
    }
    update
}

/// A JSON-RPC notification of the agent, as one line.
pub fn notification(method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string()
}

/// A JSON-RPC request of the agent, as one line.
pub fn request(id: impl Into<Value>, method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id.into(), "method": method, "params": params }).to_string()
}

/// A `$/cancel_request` notification for the request with the ID `id`, as one line.
pub fn cancel_request(id: impl Into<Value>) -> String {
    notification("$/cancel_request", json!({ "requestId": id.into() }))
}

/// A `session/update` notification for `session`, as one line.
pub fn session_update(session: &str, update: Value) -> String {
    notification(
        "session/update",
        json!({ "sessionId": session, "update": update }),
    )
}

/// One entry of a plan, as JSON.
pub fn plan_entry(content: &str, priority: &str, status: &str) -> Value {
    json!({ "content": content, "priority": priority, "status": status })
}

/// A legacy `plan` update for `session`, as one line. It has no plan ID.
pub fn legacy_plan(session: &str, entries: Vec<Value>) -> String {
    session_update(
        session,
        json!({ "sessionUpdate": "plan", "entries": entries }),
    )
}

/// A `plan_update` of the type `items` for `session`, as one line.
pub fn items_plan(session: &str, plan_id: &str, entries: Vec<Value>) -> String {
    plan_update(
        session,
        json!({ "planId": plan_id, "type": "items", "entries": entries }),
    )
}

/// A `plan_update` of the type `markdown` for `session`, as one line.
pub fn markdown_plan(session: &str, plan_id: &str, content: &str, path: Option<&str>) -> String {
    let mut plan = json!({ "planId": plan_id, "type": "markdown", "content": content });
    if let Some(path) = path {
        plan["path"] = json!(path);
    }
    plan_update(session, plan)
}

/// A `plan_update` of a plan type that `lott` does not know, as one line.
pub fn other_plan(session: &str, plan_id: &str, plan_type: &str) -> String {
    plan_update(session, json!({ "planId": plan_id, "type": plan_type }))
}

/// A `plan_removed` update for `session`, as one line.
pub fn plan_removed(session: &str, plan_id: &str) -> String {
    session_update(
        session,
        json!({ "sessionUpdate": "plan_removed", "planId": plan_id }),
    )
}

fn plan_update(session: &str, plan: Value) -> String {
    session_update(
        session,
        json!({ "sessionUpdate": "plan_update", "plan": plan }),
    )
}

/// A `tool_call` update for `session`, as one line.
pub fn tool_call_message(session: &str, id: &str, title: &str, status: &str) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "tool_call",
            "toolCallId": id,
            "title": title,
            "status": status,
        }),
    )
}

/// A `tool_call_update` for `session`, as one line. `fields` are the fields
/// of the update besides its type and its ID.
pub fn tool_call_update_message(session: &str, id: &str, fields: Value) -> String {
    let mut update = json!({ "sessionUpdate": "tool_call_update", "toolCallId": id });
    if let (Some(update), Some(fields)) = (update.as_object_mut(), fields.as_object()) {
        for (key, value) in fields {
            update.insert(key.clone(), value.clone());
        }
    }
    session_update(session, update)
}

/// A `subagent_update` for `session`, as one line. `fields` are the fields
/// of the update besides its type and the ID `child` of the child session.
pub fn subagent_update_message(session: &str, child: &str, fields: Value) -> String {
    session_update(
        session,
        with_fields(
            json!({
                "sessionUpdate": "subagent_update",
                "sessionId": child,
            }),
            fields,
        ),
    )
}

/// A `session_message` for `session`, as one line. `fields` are the fields
/// of the update besides its type and the message ID.
pub fn session_message_message(session: &str, id: &str, fields: Value) -> String {
    session_update(
        session,
        with_fields(
            json!({
                "sessionUpdate": "session_message",
                "messageId": id,
            }),
            fields,
        ),
    )
}

/// `update` with each field of `fields` added.
fn with_fields(mut update: Value, fields: Value) -> Value {
    if let (Some(update), Some(fields)) = (update.as_object_mut(), fields.as_object()) {
        for (key, value) in fields {
            update.insert(key.clone(), value.clone());
        }
    }
    update
}

/// A `config_option_update` notification for `session`, as one line.
pub fn config_option_update(session: &str, options: Value) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "config_option_update",
            "configOptions": options,
        }),
    )
}

/// A `current_mode_update` notification for `session`, as one line.
pub fn current_mode_update(session: &str, mode_id: &str) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "current_mode_update",
            "currentModeId": mode_id,
        }),
    )
}

/// A `notice` notification for `session`, as one line.
pub fn notice_update(
    session: &str,
    severity: &str,
    title: &str,
    description: Option<&str>,
) -> String {
    let mut update = json!({
        "sessionUpdate": "notice",
        "severity": severity,
        "title": title,
    });
    if let Some(description) = description {
        update["description"] = json!(description);
    }
    session_update(session, update)
}

/// A `compaction_update` notification for `session`, as one line.
pub fn compaction_update(
    session: &str,
    compaction_id: &str,
    status: &str,
    summary: Option<Value>,
    error: Option<&str>,
) -> String {
    let mut update = json!({
        "sessionUpdate": "compaction_update",
        "compactionId": compaction_id,
        "status": status,
    });
    if let Some(summary) = summary {
        update["summary"] = summary;
    }
    if let Some(error) = error {
        update["error"] = json!(error);
    }
    session_update(session, update)
}

/// A `compaction_summary_chunk` notification for `session`, as one line.
pub fn compaction_summary_chunk(session: &str, compaction_id: &str, text: &str) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "compaction_summary_chunk",
            "compactionId": compaction_id,
            "content": { "type": "text", "text": text },
        }),
    )
}

/// A `session/request_permission` request, as one line.
pub fn permission_request(
    id: impl Into<Value>,
    session: &str,
    tool_call: Value,
    options: Value,
) -> String {
    request(
        id,
        "session/request_permission",
        json!({ "sessionId": session, "toolCall": tool_call, "options": options }),
    )
}

/// An `agent_message_chunk` notification for `session`, as one line.
pub fn agent_message_chunk(session: &str, text: &str) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": text },
        }),
    )
}

/// A `user_message_chunk` notification for `session`, as one line.
pub fn user_message_chunk(session: &str, text: &str) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "user_message_chunk",
            "content": { "type": "text", "text": text },
        }),
    )
}

/// A `tool_call` notification for `session` with the ID `id` and `status`,
/// as one line.
pub fn tool_call(session: &str, id: &str, title: &str, status: &str) -> String {
    session_update(
        session,
        json!({
            "sessionUpdate": "tool_call",
            "toolCallId": id,
            "title": title,
            "status": status,
        }),
    )
}

/// The agent capabilities of the session methods: `loadSession` and an
/// empty object for each key of `sessionCapabilities`, such as `close`.
pub fn session_capabilities(load: bool, keys: &[&str]) -> Value {
    let keys: serde_json::Map<String, Value> = keys
        .iter()
        .map(|key| ((*key).to_owned(), json!({})))
        .collect();
    json!({ "loadSession": load, "sessionCapabilities": keys })
}

/// A `session_info_update` notification for `session`, as one line.
/// `Some(Some(v))` sets the field, `Some(None)` sets it to `null`, `None` omits it.
pub fn session_info_update(
    session: &str,
    title: Option<Option<&str>>,
    updated_at: Option<Option<&str>>,
) -> String {
    let mut update = json!({ "sessionUpdate": "session_info_update" });
    if let Some(title) = title {
        update["title"] = match title {
            Some(text) => json!(text),
            None => Value::Null,
        };
    }
    if let Some(updated_at) = updated_at {
        update["updatedAt"] = match updated_at {
            Some(text) => json!(text),
            None => Value::Null,
        };
    }
    session_update(session, update)
}

/// Run the script that [`SCRIPT_VARIABLE`] names.
pub fn run_from_env() -> ExitCode {
    die_with_parent();
    let Some(path) = std::env::var_os(SCRIPT_VARIABLE) else {
        let _ = writeln!(io::stderr(), "fake-agent: set {SCRIPT_VARIABLE}");
        return ExitCode::from(2);
    };
    let text = std::fs::read_to_string(path).expect("the script file is readable");
    let script: Script = serde_json::from_str(&text).expect("the script is valid");
    let bridge = std::env::var_os(V2_VARIABLE).map(|_| Bridge::new());
    run_with(&script, bridge)
}

/// Run `script` on the standard streams of this process.
pub fn run(script: &Script) -> ExitCode {
    die_with_parent();
    run_with(script, None)
}

/// On Linux, ask the kernel for `SIGKILL` when the thread that started this
/// process ends. `lott` starts each agent from a thread that lives as long
/// as `lott`. Other systems have no such signal: a wait checks the parent.
fn die_with_parent() {
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{Signal, set_parent_process_death_signal};
        let _ = set_parent_process_death_signal(Some(Signal::KILL));
    }
}

/// The wait limit of [`Step::WaitForFile`].
fn wait_limit() -> Duration {
    std::env::var(WAIT_LIMIT_VARIABLE)
        .ok()
        .and_then(|text| text.parse().ok())
        .map_or(WAIT_LIMIT, Duration::from_millis)
}

/// Run `script`. With `bridge`, the agent speaks ACP v2.
fn run_with(script: &Script, bridge: Option<Bridge>) -> ExitCode {
    let mut input = io::stdin().lock();
    let mut last_id = Value::Null;
    let mut pending: VecDeque<(Value, String)> = VecDeque::new();
    let mut io = Io {
        input: &mut input,
        bridge,
        parent: rustix::process::getppid(),
    };
    if let Some(code) = run_steps(&script.0, &mut io, &mut last_id, &mut pending) {
        return code;
    }
    io.read_all(None);
    ExitCode::SUCCESS
}

/// The streams of the agent, with the bridge when the agent speaks v2.
struct Io<'a, R> {
    input: &'a mut R,
    bridge: Option<Bridge>,
    /// The process that started the agent. A read of the input ends when it
    /// ends, because the input closes. A wait checks it.
    parent: Option<rustix::process::Pid>,
}

/// How a wait ended.
enum Wait {
    Done,
    TimedOut,
    /// The process that started the agent ended.
    Orphaned,
}

impl<R: BufRead> Io<'_, R> {
    /// Read one line of `lott`, in the v1 view.
    fn read_line(&mut self) -> Option<String> {
        let line = read_line(self.input)?;
        let Some(bridge) = &mut self.bridge else {
            return Some(line);
        };
        let (view, replies) = bridge.from_client(&line);
        for reply in replies {
            write_out(&reply);
        }
        Some(view)
    }

    fn read_all(&mut self, save: Option<&Path>) {
        while let Some(line) = self.read_line() {
            if let Some(path) = save {
                append(path, &line);
            }
        }
    }

    /// Wait until `done` holds or `limit` ends. Stop when the parent ends.
    fn wait(&self, limit: Duration, done: impl Fn() -> bool) -> Wait {
        let end = Instant::now() + limit;
        loop {
            if done() {
                return Wait::Done;
            }
            // A new parent, such as `init`, adopted the agent.
            if rustix::process::getppid() != self.parent {
                return Wait::Orphaned;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Wait::TimedOut;
            }
            thread::sleep(left.min(TICK));
        }
    }

    /// Write one line of the agent, in the v1 form.
    fn write(&mut self, line: &str) {
        match &mut self.bridge {
            Some(bridge) => bridge.from_agent(line).iter().for_each(|l| write_out(l)),
            None => write_out(line),
        }
    }
}

fn run_steps<R: BufRead>(
    steps: &[Step],
    io: &mut Io<'_, R>,
    last_id: &mut Value,
    pending: &mut VecDeque<(Value, String)>,
) -> Option<ExitCode> {
    for step in steps {
        match step {
            Step::Record { path } => append(path, &serde_json::to_string(&record()).unwrap()),
            Step::Read { save } => match io.read_line() {
                Some(line) => {
                    if let Some(path) = save {
                        append(path, &line);
                    }
                    // A notification has no ID. The answer is for the last request.
                    if let Ok(message) = serde_json::from_str::<Value>(&line)
                        && let Some(id) = message.get("id")
                    {
                        *last_id = id.clone();
                        if let Some(method) = message.get("method").and_then(Value::as_str) {
                            pending.push_back((id.clone(), method.to_owned()));
                        }
                    }
                }
                None => return Some(ExitCode::SUCCESS),
            },
            Step::ReadAll { save } => io.read_all(save.as_deref()),
            Step::Write { line } => io.write(line),
            Step::Respond { result } => {
                if let Some(pos) = pending.iter().rposition(|(id, _)| *id == *last_id) {
                    pending.remove(pos);
                }
                io.write(&json!({ "jsonrpc": "2.0", "id": last_id, "result": result }).to_string())
            }
            Step::RespondError { code, message } => {
                if let Some(pos) = pending.iter().rposition(|(id, _)| *id == *last_id) {
                    pending.remove(pos);
                }
                io.write(
                    &json!({
                        "jsonrpc": "2.0",
                        "id": last_id,
                        "error": { "code": code, "message": message },
                    })
                    .to_string(),
                )
            }
            Step::RespondFor { method, result } => {
                let id = pending
                    .iter()
                    .position(|(_, m)| m == method)
                    .and_then(|pos| pending.remove(pos))
                    .map_or_else(|| last_id.clone(), |(id, _)| id);
                io.write(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
            }
            Step::RespondForError {
                method,
                code,
                message,
            } => {
                let id = pending
                    .iter()
                    .position(|(_, m)| m == method)
                    .and_then(|pos| pending.remove(pos))
                    .map_or_else(|| last_id.clone(), |(id, _)| id);
                io.write(
                    &json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": code, "message": message },
                    })
                    .to_string(),
                );
            }
            Step::Stderr { line } => {
                let _ = writeln!(io::stderr(), "{line}");
            }
            Step::StderrBytes { count } => {
                let mut error = io::stderr().lock();
                let line = [b'x'; 1023];
                let mut left = *count;
                while left > 0 {
                    let part = left.min(1024);
                    let _ = error.write_all(&line[..part - 1]);
                    let _ = error.write_all(b"\n");
                    left -= part;
                }
            }
            Step::Sleep { milliseconds } => {
                if let Wait::Orphaned = io.wait(Duration::from_millis(*milliseconds), || false) {
                    return Some(orphaned());
                }
            }
            Step::WaitForFile { path } => match io.wait(wait_limit(), || path.exists()) {
                Wait::Done => {}
                Wait::TimedOut => {
                    let _ = writeln!(
                        io::stderr(),
                        "fake-agent: timeout: {} did not appear in {} ms",
                        path.display(),
                        wait_limit().as_millis()
                    );
                    return Some(ExitCode::from(TIMEOUT_STATUS));
                }
                Wait::Orphaned => return Some(orphaned()),
            },
            Step::Touch { path } => append(path, ""),
            Step::Exit { status } => return Some(ExitCode::from(*status)),
            Step::CloseStdout => close_stdout(),
            Step::IfArg { arg, then } => {
                if std::env::args().skip(1).any(|a| a == *arg) {
                    if let Some(code) = run_steps(then, io, last_id, pending) {
                        return Some(code);
                    }
                    io.read_all(None);
                    return Some(ExitCode::SUCCESS);
                }
            }
            Step::IfFileExists { path, then } => {
                if path.exists() {
                    if let Some(code) = run_steps(then, io, last_id, pending) {
                        return Some(code);
                    }
                    io.read_all(None);
                    return Some(ExitCode::SUCCESS);
                }
            }
            Step::ReadStdinLine { save } => {
                if let Some(line) = read_line(io.input) {
                    append(save, &line);
                }
            }
        }
    }
    None
}

/// Report the end of the parent, and give the exit status.
fn orphaned() -> ExitCode {
    let _ = writeln!(
        io::stderr(),
        "fake-agent: the process that started it ended"
    );
    ExitCode::from(ORPHAN_STATUS)
}

fn record() -> Record {
    Record {
        pid: std::process::id(),
        args: std::env::args().skip(1).collect(),
        cwd: std::env::current_dir().expect("the working directory is readable"),
        env: std::env::vars().collect(),
    }
}

fn read_line(input: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_owned()),
    }
}

fn append(path: &Path, line: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("the file opens");
    writeln!(file, "{line}").expect("the file takes the line");
}

fn write_out(line: &str) {
    let mut output = io::stdout().lock();
    // A closed output is a state that a test can make on purpose.
    let _ = writeln!(output, "{line}");
    let _ = output.flush();
}

/// Point standard output at the null device. The pipe to the client closes.
fn close_stdout() {
    let null = std::fs::File::create("/dev/null").expect("the null device opens");
    let _ = io::stdout().flush();
    rustix::stdio::dup2_stdout(&null).expect("standard output changes");
}
