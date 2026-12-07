//! The rules of ACP v2. Each v2 fact of `lott` stays in this module.
//!
//! The adapter reads each message as JSON and takes the known parts, as the
//! v1 adapter does. It reuses the v1 readers and writers of the values that
//! the two versions share. It takes only the error codes and the idempotency
//! key from the SDK.
//!
//! [`Machine`] holds the rules. [`connect`] runs a machine on an agent
//! process, and starts the agent again for v1 when the agent selects v1.

mod machine;
mod read;
mod write;

use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures::{SinkExt, StreamExt, stream};
use lott_core::diagnostics::WireTap;
use lott_core::model::{Note, NoteKind, SessionEvent, SessionUpdate};
use lott_core::{AgentCommand, AgentEvent, AgentLink, ModelCommand};

use crate::process::{self, Commands, Handshake, Incoming, Line, Outgoing, Protocol, Report};
use crate::v1;

pub use machine::{CANCELLED, CANNOT_STOP_TERMINAL, CANNOT_STOP_TOOL_CALL, Machine, Output};

/// The note in the first session after the agent selected ACP v1.
pub const SPEAKS_V1: &str = "The agent speaks ACP v1";

/// ACP v2 on JSON-RPC 2.0, with one message on each line.
pub(crate) struct V2;

enum Input {
    Line(String),
    Command(ModelCommand),
    End,
}

impl Protocol for V2 {
    fn classify(&self, line: &str) -> Line {
        v1::classify_line(line)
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
            v1::emit_wire(machine.take_wire(), tap.as_ref(), report.as_ref());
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
                        Output::Ignored(_) => {}
                        Output::HandshakeFailed(cause) => {
                            report(Report::Handshake(Handshake::Failed { cause }));
                            return;
                        }
                        Output::Downgrade => {
                            report(Report::Handshake(Handshake::Downgrade));
                            return;
                        }
                    }
                }
                outputs = match inputs.next().await {
                    Some(Input::Line(line)) => machine.receive(&line),
                    Some(Input::Command(command)) => machine.command(command),
                    Some(Input::End) | None => break,
                };
                v1::emit_wire(machine.take_wire(), tap.as_ref(), report.as_ref());
            }
            if !settled {
                report(Report::Handshake(Handshake::Ended));
            }
        });
    }
}

type Events = Arc<Mutex<Box<dyn Fn(AgentEvent) + Send>>>;
type Slot = Arc<Mutex<Second>>;

/// The v1 side of a downgrade.
#[derive(Default)]
struct Second {
    /// The link to the v1 agent, after `process::start` returned it.
    link: Option<Box<dyn AgentLink + Send>>,
    /// The v2 agent stopped. No command goes to its link.
    downgrading: bool,
    /// The commands that came before the link, in their order.
    queue: Vec<ModelCommand>,
}

/// Start the agent for ACP v2. When the agent selects v1, stop it, start the
/// same command one more time and do the v1 handshake.
pub(crate) fn connect(
    command: AgentCommand,
    events: Box<dyn Fn(AgentEvent) + Send>,
    tap: Option<Arc<dyn WireTap>>,
) -> Box<dyn AgentLink> {
    let events: Events = Arc::new(Mutex::new(events));
    let second: Slot = Slot::default();
    let sink = Arc::clone(&events);
    let first_events = Box::new(move |event| (sink.lock().expect("the sink is whole"))(event));
    let fallback = {
        let second = Arc::clone(&second);
        let tap = tap.clone();
        let command = command.clone();
        Box::new(move || {
            downgrade_started(&second);
            let link = process::start(&command, noted(events), &v1::V1, tap, None);
            publish(&second, link);
        })
    };
    let first = process::start(&command, first_events, &V2, tap, Some(fallback));
    Box::new(Fallback {
        first: Mutex::new(Some(first)),
        second,
    })
}

/// The events of the v1 agent, with the note [`SPEAKS_V1`] in the first
/// session that `lott` shows.
fn noted(events: Events) -> Box<dyn Fn(AgentEvent) + Send> {
    let done = AtomicBool::new(false);
    Box::new(move |event| {
        let first = match &event {
            AgentEvent::Session(
                SessionEvent::Started { id, .. }
                | SessionEvent::Opened { id, .. }
                | SessionEvent::Loading { id, .. },
            ) if !done.swap(true, Ordering::SeqCst) => Some(id.clone()),
            _ => None,
        };
        let sink = events.lock().expect("the sink is whole");
        sink(event);
        if let Some(session) = first {
            sink(AgentEvent::Session(SessionEvent::Update {
                session,
                time: None,
                update: SessionUpdate::Note(Note {
                    kind: NoteKind::Information,
                    text: SPEAKS_V1.to_owned(),
                }),
            }));
        }
    })
}

/// The downgrade stopped the v2 agent and starts the v1 agent. From now on,
/// a command waits for the v1 link.
fn downgrade_started(second: &Slot) {
    second.lock().expect("the slot is whole").downgrading = true;
}

/// Store the link to the v1 agent, and send it each command that waited.
///
/// The v1 agent can report `Connected` before `process::start` returns, and
/// the state then sends a command at once. That command waits in the queue.
fn publish(second: &Slot, link: Box<dyn AgentLink + Send>) {
    let mut second = second.lock().expect("the slot is whole");
    for command in std::mem::take(&mut second.queue) {
        link.send(command);
    }
    second.link = Some(link);
}

/// The link to the v2 agent process, and to the v1 process after a downgrade.
struct Fallback {
    first: Mutex<Option<Box<dyn AgentLink + Send>>>,
    second: Slot,
}

impl AgentLink for Fallback {
    fn send(&self, command: ModelCommand) {
        {
            let mut second = self.second.lock().expect("the slot is whole");
            if let Some(link) = second.link.as_ref() {
                return link.send(command);
            }
            if second.downgrading {
                second.queue.push(command);
                return;
            }
        }
        if let Some(link) = self.first.lock().expect("the link is whole").as_ref() {
            link.send(command);
        }
    }

    fn stop(self: Box<Self>) {
        // The first stop ends the supervisor of the v2 process, and with it a
        // downgrade that runs. The v1 process, if any, stops after it.
        let first = self.first.lock().expect("the link is whole").take();
        if let Some(first) = first {
            first.stop();
        }
        let second = self.second.lock().expect("the slot is whole").link.take();
        if let Some(second) = second {
            second.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lott_core::model::LocalId;

    /// A link that keeps each command that it gets.
    struct Recorder(Arc<Mutex<Vec<ModelCommand>>>);

    impl AgentLink for Recorder {
        fn send(&self, command: ModelCommand) {
            self.0.lock().unwrap().push(command);
        }

        fn stop(self: Box<Self>) {}
    }

    fn recorder() -> (Box<dyn AgentLink + Send>, Arc<Mutex<Vec<ModelCommand>>>) {
        let commands = Arc::new(Mutex::new(Vec::new()));
        (Box::new(Recorder(Arc::clone(&commands))), commands)
    }

    // Scenario: acp-v2 > Agent that selects version 1 > Agent of version 1
    #[test]
    fn a_command_before_the_v1_link_is_stored_reaches_the_v1_agent() {
        let (first, to_first) = recorder();
        let (second, to_second) = recorder();
        let slot: Slot = Default::default();
        let link = Fallback {
            first: Mutex::new(Some(first)),
            second: Arc::clone(&slot),
        };
        // The v1 agent can report `Connected` before `process::start` returns.
        // The state then sends the session command at once.
        downgrade_started(&slot);
        let command = ModelCommand::NewSession {
            local: LocalId(1),
            cwd: "/work".into(),
            additional_directories: Vec::new(),
        };
        link.send(command.clone());
        publish(&slot, second);
        assert!(
            to_first.lock().unwrap().is_empty(),
            "the stopped v2 link gets nothing"
        );
        assert_eq!(*to_second.lock().unwrap(), [command]);
    }
}
