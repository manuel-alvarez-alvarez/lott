//! Agent connection layer of lott. It implements the port of `lott-core`.
//!
//! [`process`] runs the agent process. That part does not depend on the
//! protocol version. [`v1`] holds each type and rule of ACP v1.
//! A new protocol version adds a module beside [`v1`].

mod process;
pub mod v1;

use lott_core::{AgentCommand, AgentEvent, AgentLink, AgentPort};

/// The agent port for ACP v1, on the standard streams of the agent process.
#[derive(Clone, Copy, Debug, Default)]
pub struct Acp;

impl AgentPort for Acp {
    fn connect(
        &self,
        command: AgentCommand,
        events: Box<dyn Fn(AgentEvent) + Send>,
    ) -> Box<dyn AgentLink> {
        process::start(&command, events, &v1::V1)
    }
}
