//! The port to an agent.
//!
//! An adapter implements [`AgentPort`] for one protocol version. The types here
//! hold no protocol type, so a new protocol version changes only its adapter.

use std::ffi::OsString;
use std::fmt;

use crate::model::SessionEvent;

/// The command that starts the agent: a program and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCommand {
    /// A program name without `/` is found in `PATH`.
    pub program: OsString,
    /// Each argument goes to the program without change and without a shell.
    pub args: Vec<OsString>,
}

/// The usage of the command line.
pub const USAGE: &str = "usage: lott -- <program> [<argument>...]";

impl AgentCommand {
    /// Read the agent command from the arguments of `lott`, without the name
    /// of `lott`. The arguments must be `--`, the program and its arguments.
    pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Option<Self> {
        let mut args = args.into_iter();
        if args.next()? != "--" {
            return None;
        }
        let program = args.next()?;
        Some(AgentCommand {
            program,
            args: args.collect(),
        })
    }
}

/// The port to an agent.
pub trait AgentPort {
    /// Start the agent and its handshake, and return at once.
    ///
    /// The adapter sends each [`AgentEvent`] to `events`. It starts the agent
    /// one time only, also after a failure or an exit.
    fn connect(
        &self,
        command: AgentCommand,
        events: Box<dyn Fn(AgentEvent) + Send>,
    ) -> Box<dyn AgentLink>;
}

/// A started connection to an agent.
pub trait AgentLink {
    /// Stop the agent. Return only after the agent process stops.
    fn stop(self: Box<Self>);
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
    },
    /// The agent did not complete the handshake.
    Handshake {
        /// The cause for the user.
        cause: String,
    },
    /// The agent process exited or closed its output.
    Exit(ProcessEnd),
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
    /// The handshake has not ended.
    #[default]
    Connecting,
    Connected {
        name: String,
    },
    Failed(AgentFailure),
}

impl Connection {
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
            AgentEvent::Session(_) => return,
        };
    }
}

/// Replace each control character, so that agent text cannot control the terminal.
pub fn safe_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect()
}

fn safe_failure(failure: AgentFailure) -> AgentFailure {
    let kind = match failure.kind {
        FailureKind::Start { program, error } => FailureKind::Start {
            program: safe_text(&program),
            error: safe_text(&error),
        },
        FailureKind::Handshake { cause } => FailureKind::Handshake {
            cause: safe_text(&cause),
        },
        exit @ FailureKind::Exit(_) => exit,
    };
    AgentFailure {
        kind,
        error_output: failure.error_output.iter().map(|l| safe_text(l)).collect(),
    }
}
