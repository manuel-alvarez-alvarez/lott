//! The rules of ACP v1. Each type of the ACP SDK stays in this module.

use std::sync::{Arc, Mutex};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{Implementation, InitializeRequest, InitializeResponse};
use agent_client_protocol::{Client, Lines, UntypedMessage, is_connection_terminated};
use agent_client_protocol::{is_incoming_transport_closed, v1::ConnectionTo};
use futures::StreamExt;
use serde_json::Value;

use crate::process::{Handshake, Incoming, Line, Outgoing, Protocol};

/// ACP v1 on JSON-RPC 2.0, with one message on each line.
pub(crate) struct V1;

impl Protocol for V1 {
    fn classify(&self, line: &str) -> Line {
        classify_line(line)
    }

    fn run(
        &self,
        outgoing: Outgoing,
        incoming: Incoming,
        program: String,
        report: Box<dyn FnOnce(Handshake) + Send>,
    ) {
        // Keep the first response line: the response to `initialize`.
        let raw = Arc::new(Mutex::new(None));
        let incoming = incoming.inspect({
            let raw = Arc::clone(&raw);
            move |line| {
                let mut raw = raw.lock().expect("the response is whole");
                if raw.is_none()
                    && let Ok(line) = line
                    && classify_line(line) == Line::Response
                {
                    *raw = serde_json::from_str::<Value>(line).ok();
                }
            }
        });
        let transport = Lines::new(outgoing, incoming);
        // The SDK answers each request of the agent with the error -32601.
        // It ignores each notification.
        let connection = Client.v1().name("lott").connect_with(
            transport,
            async move |agent: ConnectionTo<_>| {
                let request = UntypedMessage::new("initialize", initialize_request())?;
                let response = agent.send_request(request).block_task().await;
                let raw = raw.lock().expect("the response is whole").take();
                let handshake = handshake(response, raw, &program);
                let connected = matches!(handshake, Handshake::Connected { .. });
                report(handshake);
                if connected {
                    // Keep the connection until the incoming lines end.
                    futures::future::pending::<()>().await;
                }
                Ok(())
            },
        );
        // The end of the connection is the end of the agent. The supervisor reports it.
        let _ = futures::executor::block_on(connection);
    }
}

/// The kind of a line: a JSON-RPC 2.0 message, a response, or neither.
fn classify_line(line: &str) -> Line {
    let Ok(Value::Object(message)) = serde_json::from_str::<Value>(line) else {
        return Line::Invalid;
    };
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Line::Invalid;
    }
    if message.contains_key("method") {
        Line::Message
    } else if message.contains_key("id")
        && (message.contains_key("result") || message.contains_key("error"))
    {
        Line::Response
    } else {
        Line::Invalid
    }
}

/// The `initialize` request: protocol v1, the name and version of `lott`, and
/// no client capability.
fn initialize_request() -> InitializeRequest {
    InitializeRequest::new(ProtocolVersion::V1)
        .client_info(Implementation::new("lott", env!("CARGO_PKG_VERSION")))
}

/// The result of the handshake.
///
/// The SDK checks the response. Its own errors look like errors of the
/// agent, so the cause comes from `raw`, the response line of the agent.
fn handshake(
    response: agent_client_protocol::Result<Value>,
    raw: Option<Value>,
    program: &str,
) -> Handshake {
    match response {
        Ok(result) => connected(result, program),
        Err(error) if is_connection_terminated(&error) || is_incoming_transport_closed(&error) => {
            Handshake::Ended
        }
        Err(_) => Handshake::Failed {
            cause: cause(raw.as_ref()),
        },
    }
}

fn connected(result: Value, program: &str) -> Handshake {
    let Ok(response) = serde_json::from_value::<InitializeResponse>(result) else {
        return Handshake::Failed {
            cause: INVALID_RESPONSE.into(),
        };
    };
    let name = match response.agent_info {
        Some(info) => info.title.unwrap_or(info.name),
        None => program.to_owned(),
    };
    Handshake::Connected { name }
}

const INVALID_RESPONSE: &str = "invalid initialize response";

/// The cause of a failed handshake for the response line of the agent.
fn cause(raw: Option<&Value>) -> String {
    let Some(raw) = raw else {
        return INVALID_RESPONSE.into();
    };
    if let Some(error) = raw.get("error") {
        let message = error.get("message").and_then(Value::as_str).unwrap_or("");
        return format!(
            "error {}: {message}",
            error.get("code").unwrap_or(&Value::Null)
        );
    }
    match raw
        .get("result")
        .and_then(|result| result.get("protocolVersion"))
    {
        Some(version) if version.as_u64() != Some(1) => {
            format!("unsupported protocol version {version}")
        }
        _ => INVALID_RESPONSE.into(),
    }
}
