//! Agent connection layer of lott. It implements the port of `lott-core`.
//!
//! [`process`] runs the agent process. That part does not depend on the
//! protocol version. [`v1`] holds each type and rule of ACP v1, and [`v2`]
//! each type and rule of ACP v2. The protocol of the [`AgentCommand`]
//! selects the version.

mod process;
mod providers;
pub mod v1;
pub mod v2;

pub use providers::redact_sent_line;

use std::sync::Arc;
use std::time::SystemTime;

use lott_core::diagnostics::ClockTime;
use lott_core::settings::Protocol;
use lott_core::{AgentCommand, AgentEvent, AgentLink, AgentPort, WireTap};

/// The agent port for ACP, on the standard streams of the agent process.
#[derive(Clone, Default)]
pub struct Acp {
    tap: Option<Arc<dyn WireTap>>,
}

impl Acp {
    /// Create an ACP port with no external wire tap.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an ACP port that sends every wire message and error line to `tap`.
    pub fn with_tap(tap: Arc<dyn WireTap>) -> Self {
        Acp { tap: Some(tap) }
    }
}

impl std::fmt::Debug for Acp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Acp")
            .field("tap", &self.tap.is_some())
            .finish()
    }
}

impl AgentPort for Acp {
    fn connect(
        &self,
        command: AgentCommand,
        events: Box<dyn Fn(AgentEvent) + Send>,
    ) -> Box<dyn AgentLink> {
        match command.protocol {
            Protocol::V1 => process::start(&command, events, &v1::V1, self.tap.clone(), None),
            Protocol::V2 => v2::connect(command, events, self.tap.clone()),
        }
    }
}

/// Convert `time` to local wall-clock time (`HH:MM:SS`).
pub(crate) fn local_clock(time: SystemTime) -> ClockTime {
    let Ok(ts) = jiff::Timestamp::try_from(time) else {
        return ClockTime::from_utc(time);
    };
    let dt = jiff::tz::TimeZone::system().to_datetime(ts);
    ClockTime::new(dt.hour() as u8, dt.minute() as u8, dt.second() as u8)
}
