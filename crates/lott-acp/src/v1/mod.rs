//! The rules of ACP v1. Each v1 fact of `lott` stays in this module.
//!
//! The adapter reads each message as JSON and takes the known parts, so an
//! unknown value never ends the connection. The typed v1 enums of the SDK
//! fail on an unknown value, so the adapter takes only the error codes from
//! the SDK.
//!
//! [`Machine`] holds the rules: lines and commands in, lines and model events
//! out. [`V1`] runs a machine on the streams of the agent process.

pub(crate) mod machine;
pub(crate) mod read;
pub(crate) mod write;

use std::pin::pin;
use std::sync::Arc;

use futures::{SinkExt, StreamExt, stream};
use lott_core::diagnostics::{LogEntry, WireItem, WireTap};
use lott_core::{AgentEvent, ModelCommand};
use serde_json::Value;

use crate::process::{Commands, Handshake, Incoming, Line, Outgoing, Protocol, Report};

pub use machine::{Machine, Output};

/// ACP v1 on JSON-RPC 2.0, with one message on each line.
pub(crate) struct V1;

enum Input {
    Line(String),
    Command(ModelCommand),
    End,
}

impl Protocol for V1 {
    fn classify(&self, line: &str) -> Line {
        classify_line(line)
    }

    fn run(
        &self,
        mut outgoing: Outgoing,
        incoming: Incoming,
        commands: Commands,
        program: String,
        tap: Option<Arc<dyn WireTap>>,
        report: Box<dyn Fn(Report) + Send>,
    ) {
        let lines = incoming
            .map(|line| line.map_or(Input::End, Input::Line))
            .chain(stream::once(async { Input::End }));
        let inputs = stream::select(lines, commands.map(Input::Command));
        futures::executor::block_on(async move {
            let mut inputs = pin!(inputs);
            let mut machine = Machine::new(&program);
            let mut settled = false;
            let mut outputs = machine.start();
            emit_wire(machine.take_wire(), tap.as_ref(), report.as_ref());
            loop {
                for output in outputs {
                    match output {
                        Output::Line(line) => {
                            // A stopped writer means that the agent ends. The supervisor reports it.
                            let _ = outgoing.send(line).await;
                        }
                        Output::Event(AgentEvent::Connected { name }) => {
                            settled = true;
                            report(Report::Handshake(Handshake::Connected { name }));
                        }
                        Output::Event(event) => report(Report::Event(event)),
                        // The wire items emitted by `take_wire` carry the ignored mark and reason.
                        Output::Ignored(_) => {}
                        Output::HandshakeFailed(cause) => {
                            report(Report::Handshake(Handshake::Failed { cause }));
                            return;
                        }
                    }
                }
                outputs = match inputs.next().await {
                    Some(Input::Line(line)) => machine.receive(&line),
                    Some(Input::Command(command)) => machine.command(command),
                    Some(Input::End) | None => break,
                };
                emit_wire(machine.take_wire(), tap.as_ref(), report.as_ref());
            }
            if !settled {
                report(Report::Handshake(Handshake::Ended));
            }
        });
    }
}

pub(crate) fn emit_wire(
    items: Vec<WireItem>,
    tap: Option<&Arc<dyn WireTap>>,
    report: &(dyn Fn(Report) + Send),
) {
    for item in items {
        if let Some(tap) = tap
            && let Some(fault) = tap.record(&item)
        {
            report(Report::Event(AgentEvent::LogFileFault(fault)));
        }
        if let Some(entry) = LogEntry::from_wire_item(&item) {
            report(Report::Event(AgentEvent::LogEntry(Box::new(entry))));
        }
    }
}

/// The kind of a line: a JSON-RPC 2.0 message, a response, or neither.
pub(crate) fn classify_line(line: &str) -> Line {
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
