//! A bridge that lets a test of ACP v1 run on an ACP v2 connection.
//!
//! A test writes the lines of the agent in the v1 form. The bridge gives the
//! v2 form of each line, as the capability `acp-v2` defines it. The bridge
//! also gives the v1 view of each line of `lott`, so that the test reads the
//! names and fields that it knows.
//!
//! The bridge plays the part of a v2 agent where v2 needs more lines than v1:
//!
//! - It reports the state `running` at once for each `session/prompt`. It
//!   accepts the prompt before the next line of the agent. The v1 response of
//!   the test then becomes the `idle` state with the stop reason, the usage or
//!   the error of the turn.
//! - A v1 error `-32000` on a prompt that it did not accept yet stays an error
//!   response: the agent did not take the prompt and needs a login. The
//!   `idle` state then follows.
//! - It gives each message chunk without a `messageId` the ID of the message
//!   that the chunk continues.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

/// The state of one bridge, for one connection.
#[derive(Debug, Default)]
pub struct Bridge {
    /// The method of each request of `lott`, by the text of its ID.
    requests: HashMap<String, String>,
    /// The session of each open prompt, by the text of its ID.
    prompts: HashMap<String, String>,
    /// The sessions with the reported state `running`.
    running: Vec<String>,
    /// For each session: the kind and the ID of the last message chunk, when
    /// the last update of the session was a message chunk.
    chunk: HashMap<String, (String, String)>,
    next_message: u64,
    /// The IDs of the prompts that the bridge did not accept yet.
    accepts: Vec<Value>,
}

impl Bridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// A line that `lott` sent in the v2 form. Return the v1 view of the line
    /// and the lines that the agent sends at once.
    pub fn from_client(&mut self, line: &str) -> (String, Vec<String>) {
        let Ok(mut message) = serde_json::from_str::<Value>(line) else {
            return (line.to_owned(), Vec::new());
        };
        let mut replies = Vec::new();
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let (Some(method), Some(id)) = (method.as_deref(), message.get("id"))
            && !id.is_null()
        {
            self.requests.insert(id.to_string(), method.to_owned());
        }
        let id = message.get("id").cloned();
        let params = message.get_mut("params");
        match (method.as_deref(), params, id) {
            (Some("session/prompt"), Some(params), Some(id)) => {
                if let Some(params) = params.as_object_mut() {
                    params.remove("idempotencyKey");
                }
                let session = session_of(params);
                self.chunk.remove(&session);
                self.prompts.insert(id.to_string(), session.clone());
                self.accepts.push(id.clone());
                if !self.running.contains(&session) {
                    self.running.push(session.clone());
                    replies.push(state(&session, json!({ "state": "running" })));
                }
            }
            (Some("session/set_config_option"), Some(params), _) => {
                if let Some(params) = params.as_object_mut()
                    && params.get("type").and_then(Value::as_str) == Some("id")
                {
                    params.remove("type");
                }
            }
            (Some("auth/login"), _, _) => message["method"] = json!("authenticate"),
            (Some("auth/logout"), _, _) => message["method"] = json!("logout"),
            _ => {}
        }
        (message.to_string(), replies)
    }

    /// A line of the agent in the v1 form. Return its lines in the v2 form.
    /// Accept each open prompt first, except the prompt that the line answers.
    pub fn from_agent(&mut self, line: &str) -> Vec<String> {
        let answers = serde_json::from_str::<Value>(line)
            .ok()
            .filter(|message| message.get("method").is_none())
            .and_then(|message| message.get("id").cloned());
        let mut lines = Vec::new();
        for id in std::mem::take(&mut self.accepts) {
            if answers.as_ref() == Some(&id) {
                self.accepts.push(id);
            } else {
                lines.push(response(&id, json!({})));
            }
        }
        lines.extend(self.agent_line(line));
        lines
    }

    /// One line of the agent in the v2 form.
    fn agent_line(&mut self, line: &str) -> Vec<String> {
        let Ok(mut message) = serde_json::from_str::<Value>(line) else {
            return vec![line.to_owned()];
        };
        if !message.is_object() {
            return vec![line.to_owned()];
        }
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        match method.as_deref() {
            Some("session/update") => {
                if let Some(params) = message.get_mut("params").and_then(Value::as_object_mut) {
                    let session = params
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if let Some(update) = params.get_mut("update") {
                        self.update(&session, update);
                        let (before, after) = terminal_meta(&session, update);
                        let mut lines = before;
                        lines.push(message.to_string());
                        lines.extend(after);
                        return lines;
                    }
                }
                vec![message.to_string()]
            }
            Some("session/request_permission") => {
                if let Some(params) = message.get_mut("params") {
                    permission(params);
                }
                vec![message.to_string()]
            }
            Some(_) => vec![message.to_string()],
            None => self.response(message),
        }
    }

    /// The v2 form of a response of the agent to a request of `lott`.
    fn response(&mut self, mut message: Value) -> Vec<String> {
        let Some(id) = message.get("id").cloned() else {
            return vec![message.to_string()];
        };
        let key = id.to_string();
        let method = self.requests.remove(&key).unwrap_or_default();
        if method == "session/prompt"
            && let Some(session) = self.prompts.remove(&key)
        {
            return self.prompt_end(&session, &id, message);
        }
        if let Some(result) = message.get_mut("result") {
            match method.as_str() {
                "initialize" => *result = initialize(result),
                "session/new"
                | "session/load"
                | "session/resume"
                | "session/fork"
                | "session/set_config_option" => setup(result),
                _ => {}
            }
        }
        vec![message.to_string()]
    }

    /// The v2 lines of the v1 response to the prompt `id`. A `-32000` or a
    /// `-32002` error on a prompt that the bridge did not accept stays an
    /// error response.
    fn prompt_end(&mut self, session: &str, id: &Value, message: Value) -> Vec<String> {
        let open = self.accepts.iter().position(|open| open == id);
        let Some(open) = open else {
            return self.turn_end(session, &message);
        };
        self.accepts.remove(open);
        let code = message.pointer("/error/code").and_then(Value::as_i64);
        if !matches!(code, Some(-32000 | -32002)) {
            let mut lines = vec![response(id, json!({}))];
            lines.extend(self.turn_end(session, &message));
            return lines;
        }
        let mut lines = vec![message.to_string()];
        let other = self.prompts.values().any(|open| open == session);
        if !other && self.running.iter().any(|running| running == session) {
            self.running.retain(|running| running != session);
            lines.push(state(session, json!({ "state": "idle" })));
        }
        lines
    }

    /// The `idle` state that ends the turn of a prompt, from the v1 response.
    fn turn_end(&mut self, session: &str, message: &Value) -> Vec<String> {
        self.running.retain(|s| s != session);
        let mut fields = json!({ "state": "idle" });
        if let Some(result) = message.get("result") {
            if let Some(stop) = result.get("stopReason") {
                fields["stopReason"] = stop.clone();
            }
            if let Some(usage) = result.get("usage") {
                fields["usage"] = usage.clone();
            }
        } else if let Some(error) = message.get("error") {
            fields["stopReason"] = json!("error");
            fields["error"] = error.clone();
        }
        vec![state(session, fields)]
    }

    /// Change one `update` of `session` to the v2 form.
    fn update(&mut self, session: &str, update: &mut Value) {
        let kind = update
            .get("sessionUpdate")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let Some(fields) = update.as_object_mut() else {
            return;
        };
        match kind.as_str() {
            "agent_message_chunk" | "user_message_chunk" | "agent_thought_chunk" => {
                let id = match fields.get("messageId").and_then(Value::as_str) {
                    Some(id) => id.to_owned(),
                    None => match self.chunk.get(session) {
                        Some((last, id)) if *last == kind => id.clone(),
                        _ => {
                            self.next_message += 1;
                            format!("bridge-{}", self.next_message)
                        }
                    },
                };
                fields.insert("messageId".into(), json!(id));
                self.chunk.insert(session.to_owned(), (kind, id));
                return;
            }
            "tool_call" | "tool_call_update" => {
                fields.insert("sessionUpdate".into(), json!("tool_call_update"));
                if let Some(content) = fields.get_mut("content").and_then(Value::as_array_mut) {
                    content.iter_mut().for_each(tool_content);
                }
            }
            "config_option_update" => {
                if let Some(options) = fields.get_mut("configOptions") {
                    config_options(options);
                }
            }
            "available_commands_update" => {
                if let Some(commands) = fields.get_mut("availableCommands") {
                    agent_commands(commands);
                }
            }
            _ => {}
        }
        self.chunk.remove(session);
    }
}

fn session_of(params: &Value) -> String {
    params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn response(id: &Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn state(session: &str, fields: Value) -> String {
    let mut update = json!({ "sessionUpdate": "state_update" });
    if let Value::Object(fields) = fields {
        for (key, value) in fields {
            update[key] = value;
        }
    }
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": { "sessionId": session, "update": update },
    })
    .to_string()
}

/// The v2 form of a v1 `initialize` result.
fn initialize(result: &Value) -> Value {
    let Some(v1) = result.as_object() else {
        return result.clone();
    };
    if v1.get("protocolVersion") != Some(&json!(1)) {
        return result.clone();
    }
    let empty = Map::new();
    let agent = object(v1, "agentCapabilities").unwrap_or(&empty);
    let mut session = Map::new();
    if let Some(keys) = object(agent, "sessionCapabilities") {
        for key in [
            "delete",
            "fork",
            "title",
            "additionalDirectories",
            "archive",
        ] {
            if keys.get(key).is_some_and(Value::is_object) {
                session.insert(key.into(), json!({}));
            }
        }
    }
    let mut prompt = Map::new();
    if let Some(keys) = object(agent, "promptCapabilities") {
        for key in ["image", "audio", "embeddedContext"] {
            if keys.get(key) == Some(&Value::Bool(true)) {
                prompt.insert(key.into(), json!({}));
            }
        }
    }
    if !prompt.is_empty() {
        session.insert("prompt".into(), Value::Object(prompt));
    }
    let mut v2 = json!({
        "protocolVersion": 2,
        "capabilities": { "session": session },
    });
    if object(agent, "providers").is_some() {
        v2["capabilities"]["providers"] = json!({});
    }
    if let Some(info) = v1.get("agentInfo") {
        v2["info"] = info.clone();
    }
    if let Some(methods) = v1.get("authMethods") {
        v2["authMethods"] = match methods.as_array() {
            Some(methods) => methods.iter().map(auth_method).collect(),
            None => methods.clone(),
        };
    }
    v2
}

/// The v2 form of a v1 auth method: `methodId` and an environment list.
fn auth_method(method: &Value) -> Value {
    let Some(v1) = method.as_object() else {
        return method.clone();
    };
    let mut v2 = v1.clone();
    if let Some(id) = v2.remove("id") {
        v2.insert("methodId".into(), id);
    }
    if let Some(Value::Object(env)) = v2.get("env") {
        let list: Vec<Value> = env
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        v2.insert("env".into(), Value::Array(list));
    }
    Value::Object(v2)
}

/// Change the config options and the agent commands of a setup result.
fn setup(result: &mut Value) {
    if let Some(options) = result.get_mut("configOptions") {
        config_options(options);
    }
    if let Some(commands) = result.get_mut("availableCommands") {
        agent_commands(commands);
    }
}

/// The v2 form of v1 config options: `configId` and `groupId`.
fn config_options(options: &mut Value) {
    let Some(options) = options.as_array_mut() else {
        return;
    };
    for option in options.iter_mut().filter_map(Value::as_object_mut) {
        if let Some(id) = option.remove("id") {
            option.insert("configId".into(), id);
        }
        if let Some(values) = option.get_mut("options").and_then(Value::as_array_mut) {
            for group in values.iter_mut().filter_map(Value::as_object_mut) {
                if let Some(id) = group.remove("group") {
                    group.insert("groupId".into(), id);
                }
            }
        }
    }
}

/// The v2 form of v1 agent commands: the type `command`, and a text input.
fn agent_commands(commands: &mut Value) {
    let Some(commands) = commands.as_array_mut() else {
        return;
    };
    for command in commands.iter_mut().filter_map(Value::as_object_mut) {
        command.entry("type").or_insert_with(|| json!("command"));
        if let Some(input) = command.get_mut("input").and_then(Value::as_object_mut) {
            input.entry("type").or_insert_with(|| json!("text"));
        }
    }
}

/// The v2 form of a v1 content item of a tool call. A v1 `diff` with `path`,
/// `oldText` and `newText` becomes one change with a `git_patch` of the two
/// texts.
fn tool_content(item: &mut Value) {
    let Some(fields) = item.as_object_mut() else {
        return;
    };
    if fields.get("type").and_then(Value::as_str) != Some("diff") || fields.contains_key("changes")
    {
        return;
    }
    let Some(path) = fields
        .get("path")
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        return;
    };
    let old = fields.get("oldText").and_then(Value::as_str);
    let new = fields
        .get("newText")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let operation = if old.is_some() { "modify" } else { "add" };
    *item = json!({
        "type": "diff",
        "changes": [{ "operation": operation, "path": path }],
        "patch": { "format": "git_patch", "text": git_patch(&path, old, new) },
    });
}

/// A `git_patch` text with one hunk that holds all lines of `old` and `new`.
/// With no `old`, the file is new.
fn git_patch(path: &str, old: Option<&str>, new: &str) -> String {
    let before: Vec<&str> = old.unwrap_or_default().lines().collect();
    let after: Vec<&str> = new.lines().collect();
    let source = if old.is_some() { path } else { "/dev/null" };
    let mut text = format!(
        "--- {source}\n+++ {path}\n@@ -{} +{} @@\n",
        range(before.len()),
        range(after.len())
    );
    for line in line_diff(&before, &after) {
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// The range of a hunk that starts at the first line and has `count` lines.
fn range(count: usize) -> String {
    match count {
        0 => "0,0".to_owned(),
        1 => "1".to_owned(),
        _ => format!("1,{count}"),
    }
}

/// The lines of a diff of `old` and `new`, from their longest common
/// subsequence. A removed line comes before the added lines at its place.
fn line_diff(old: &[&str], new: &[&str]) -> Vec<String> {
    // `common[i][j]`: the length of the common subsequence of `old[i..]` and `new[j..]`.
    let mut common = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            lines.push(format!(" {}", old[i]));
            i += 1;
            j += 1;
        } else if i < old.len() && (j == new.len() || common[i + 1][j] >= common[i][j + 1]) {
            lines.push(format!("-{}", old[i]));
            i += 1;
        } else {
            lines.push(format!("+{}", new[j]));
            j += 1;
        }
    }
    lines
}

/// The v2 form of the `params` of a v1 permission request: a title and the
/// tool call as the subject.
fn permission(params: &mut Value) {
    let Some(fields) = params.as_object_mut() else {
        return;
    };
    if fields.contains_key("subject") || fields.contains_key("title") {
        return;
    }
    let Some(mut tool_call) = fields.remove("toolCall") else {
        return;
    };
    let title = tool_call
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Permission")
        .to_owned();
    if let Some(content) = tool_call.get_mut("content").and_then(Value::as_array_mut) {
        content.iter_mut().for_each(tool_content);
    }
    fields.insert("title".into(), json!(title));
    fields.insert(
        "subject".into(),
        json!({ "type": "tool_call", "toolCall": tool_call }),
    );
}

fn object<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    map.get(key).and_then(Value::as_object)
}

/// The v2 lines of the display terminal keys in the `_meta` of a v1 tool call
/// update. Remove the keys from the update. Return the lines that go before
/// the update and the lines that go after it.
///
/// In v2, `terminal_update` makes a display terminal and sets its exit, and
/// `terminal_output_chunk` adds output in base64.
fn terminal_meta(session: &str, update: &mut Value) -> (Vec<String>, Vec<String>) {
    let mut before = Vec::new();
    let mut after = Vec::new();
    if update.get("sessionUpdate").and_then(Value::as_str) != Some("tool_call_update") {
        return (before, after);
    }
    let Some(meta) = update.get_mut("_meta").and_then(Value::as_object_mut) else {
        return (before, after);
    };
    let line = |fields: Value| {
        json!({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": { "sessionId": session, "update": fields },
        })
        .to_string()
    };
    if let Some(info) = meta.remove("terminal_info")
        && let Some(id) = info.get("terminal_id")
    {
        let mut fields = json!({ "sessionUpdate": "terminal_update", "terminalId": id });
        if let Some(cwd) = info.get("cwd") {
            fields["cwd"] = cwd.clone();
        }
        before.push(line(fields));
    }
    for key in ["terminal_output", "terminal_output_delta"] {
        if let Some(output) = meta.remove(key)
            && let (Some(id), Some(data)) = (
                output.get("terminal_id"),
                output.get("data").and_then(Value::as_str),
            )
        {
            after.push(line(json!({
                "sessionUpdate": "terminal_output_chunk",
                "terminalId": id,
                "data": base64(data.as_bytes()),
            })));
        }
    }
    if let Some(exit) = meta.remove("terminal_exit")
        && let Some(id) = exit.get("terminal_id")
    {
        after.push(line(json!({
            "sessionUpdate": "terminal_update",
            "terminalId": id,
            "exitStatus": {
                "exitCode": exit.get("exit_code").cloned().unwrap_or(Value::Null),
                "signal": exit.get("signal").cloned().unwrap_or(Value::Null),
            },
        })));
    }
    if meta.is_empty()
        && let Some(fields) = update.as_object_mut()
    {
        fields.remove("_meta");
    }
    (before, after)
}

/// The standard base64 text of `bytes`, with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let value = chunk.iter().enumerate().fold(0u32, |value, (i, &byte)| {
            value | u32::from(byte) << (16 - 8 * i)
        });
        for i in 0..4 {
            if i <= chunk.len() {
                let index = (value >> (18 - 6 * i)) & 0x3f;
                text.push(char::from(ALPHABET[index as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}
