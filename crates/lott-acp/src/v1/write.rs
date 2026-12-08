//! The values that `lott` writes in ACP v1 messages.

use std::path::{Path, PathBuf};

use agent_client_protocol::ErrorCode;
use lott_core::model::{ContentBlock, ResourceBody};
use lott_core::{Abilities, FormValue, McpServer, McpTransport, QuestionAnswer};
use serde_json::{Map, Value, json};

/// The `params` of the `initialize` request.
pub(crate) fn initialize() -> Value {
    json!({
        "protocolVersion": 1,
        "clientInfo": { "name": "lott", "version": env!("CARGO_PKG_VERSION") },
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
            "auth": { "terminal": true },
            "elicitation": { "form": {}, "url": {} },
            "plan": {},
            "subagents": {},
            "session": {
                "configOptions": { "boolean": {} },
                "notices": {},
                "compaction": {},
                "promptSuggestions": {},
                "cursors": {}
            },
            "_meta": { "terminal_output": true, "terminal-auth": true }
        }
    })
}

/// The servers that the agent accepts, in their wire form for ACP `version`,
/// and the names of the servers.
pub(crate) fn mcp_servers(
    version: u8,
    abilities: &Abilities,
    servers: &[McpServer],
) -> (Vec<Value>, Vec<String>) {
    let entries = |pairs: &[(String, String)]| -> Vec<Value> {
        pairs
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect()
    };
    let mut wire = Vec::new();
    let mut names = Vec::new();
    for server in servers {
        if server.gate(version, abilities).is_err() {
            continue;
        }
        let name = &server.name;
        wire.push(match &server.transport {
            McpTransport::Stdio { command, args, env } => {
                let mut value = Map::new();
                if version == 2 {
                    value.insert("type".into(), json!("stdio"));
                }
                value.insert("name".into(), json!(name));
                value.insert("command".into(), json!(command));
                value.insert("args".into(), json!(args));
                value.insert("env".into(), Value::Array(entries(env)));
                Value::Object(value)
            }
            McpTransport::Http { url, headers } => {
                json!({ "type": "http", "name": name, "url": url, "headers": entries(headers) })
            }
            McpTransport::Sse { url, headers } => {
                json!({ "type": "sse", "name": name, "url": url, "headers": entries(headers) })
            }
        });
        names.push(name.clone());
    }
    (wire, names)
}

/// The `params` of a session setup request: `cwd`, `mcpServers`, and
/// `additionalDirectories` when the agent can take them and the run has some.
pub(crate) fn setup(
    abilities: &Abilities,
    session: Option<&str>,
    cwd: &Path,
    additional: &[PathBuf],
    servers: &[Value],
) -> Value {
    let mut params = Map::new();
    if let Some(session) = session {
        params.insert("sessionId".into(), json!(session));
    }
    params.insert("cwd".into(), json!(cwd.to_string_lossy()));
    params.insert("mcpServers".into(), json!(servers));
    if abilities.additional_directories && !additional.is_empty() {
        let directories: Vec<_> = additional.iter().map(|d| d.to_string_lossy()).collect();
        params.insert("additionalDirectories".into(), json!(directories));
    }
    Value::Object(params)
}

/// The content blocks of a prompt that the agent can take.
pub(crate) fn prompt(abilities: &Abilities, content: &[ContentBlock]) -> Value {
    let blocks: Vec<Value> = content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(json!({ "type": "text", "text": text })),
            ContentBlock::ResourceLink {
                name,
                uri,
                size,
                mime_type,
                ..
            } => {
                let mut value = json!({ "type": "resource_link", "name": name, "uri": uri });
                if let Some(size) = size {
                    value["size"] = json!(size);
                }
                if let Some(mime_type) = mime_type {
                    value["mimeType"] = json!(mime_type);
                }
                Some(value)
            }
            ContentBlock::Resource {
                uri,
                mime_type,
                body: ResourceBody::Text(text),
            } if abilities.embedded_context => {
                let mut resource = json!({ "uri": uri, "text": text });
                if let Some(mime_type) = mime_type {
                    resource["mimeType"] = json!(mime_type);
                }
                Some(json!({ "type": "resource", "resource": resource }))
            }
            ContentBlock::Image {
                mime_type,
                data: Some(bytes),
                ..
            } if abilities.image_prompt => Some(json!({
                "type": "image",
                "mimeType": mime_type,
                "data": encode_base64(bytes),
            })),
            // `lott` never sends audio blocks or blobs without data.
            _ => None,
        })
        .collect();
    Value::Array(blocks)
}

/// Encode `bytes` as standard RFC 4648 base64 with `=` padding.
fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// The result of a question for an answer.
pub(crate) fn answer(answer: &QuestionAnswer) -> Value {
    match answer {
        QuestionAnswer::Form(values) => {
            let content: Map<String, Value> = values
                .iter()
                .map(|(name, value)| (name.clone(), form_value(value)))
                .collect();
            json!({ "action": "accept", "content": content })
        }
        QuestionAnswer::AcceptUrl => json!({ "action": "accept" }),
        QuestionAnswer::Decline => json!({ "action": "decline" }),
        QuestionAnswer::Cancel => cancelled_question(),
    }
}

fn form_value(value: &FormValue) -> Value {
    match value {
        FormValue::Text(text) => json!(text),
        FormValue::Boolean(flag) => json!(flag),
        // A whole number goes as an integer.
        #[allow(clippy::cast_possible_truncation)]
        FormValue::Number(number) if number.fract() == 0.0 && number.abs() < 9.0e15 => {
            json!(*number as i64)
        }
        FormValue::Number(number) => json!(number),
        FormValue::List(values) => json!(values),
    }
}

/// The result of a permission request that the user did not answer.
pub(crate) fn cancelled_permission() -> Value {
    json!({ "outcome": { "outcome": "cancelled" } })
}

/// The result of a question that the user did not answer.
pub(crate) fn cancelled_question() -> Value {
    json!({ "action": "cancel" })
}

/// The display text of a JSON-RPC error: `Error <code>: <message>`.
pub(crate) fn error_text(code: i64, message: &str) -> String {
    let message = message.replace("\r\n", " ").replace(['\n', '\r'], " ");
    let message = if message.trim().is_empty() {
        error_name(code).to_owned()
    } else {
        message
    };
    format!("Error {code}: {message}")
}

pub(crate) fn error_name(code: i64) -> &'static str {
    let names = [
        (ErrorCode::PARSE_ERROR, "parse error"),
        (ErrorCode::INVALID_REQUEST, "invalid request"),
        (ErrorCode::METHOD_NOT_FOUND, "method not found"),
        (ErrorCode::INVALID_PARAMS, "invalid params"),
        (ErrorCode::INTERNAL_ERROR, "internal error"),
        (ErrorCode::REQUEST_CANCELLED, "request cancelled"),
        (ErrorCode::AUTH_REQUIRED, "authentication required"),
        (ErrorCode::RESOURCE_NOT_FOUND, "not found"),
    ];
    names
        .iter()
        .find(|(known, _)| i64::from(known.value()) == code)
        .map_or("unknown error", |(_, name)| name)
}

/// The value of an error code of the SDK.
pub(crate) fn code(code: ErrorCode) -> i64 {
    i64::from(code.value())
}
