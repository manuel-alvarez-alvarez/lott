//! The status view of the `diagnostics` capability.
//!
//! The view is a list of `<label>: <value>` lines. [`State`](crate::State)
//! builds the lines at each draw from the facts that the host gave and the
//! state of the connection.

use std::path::{Path, PathBuf};

use crate::agent::{Abilities, AgentCommand};
use crate::mcp::McpServer;
use crate::safety::{TextPlace, clean_single_line};

/// What the agent told in the `initialize` result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandshakeInfo {
    /// The protocol version that `lott` uses: 1 or 2.
    pub protocol: u8,
    /// The `name` of `agentInfo`.
    pub name: Option<String>,
    /// The `title` of `agentInfo`.
    pub title: Option<String>,
    /// The `version` of `agentInfo`.
    pub version: Option<String>,
}

/// The facts of the status view that the host layer gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusContext {
    /// The configuration file and whether it exists. `None`: no path is set.
    pub config: Option<(PathBuf, bool)>,
    /// The program and the arguments of the agent.
    pub command: Option<AgentCommand>,
    /// The names of the environment entries that `lott` adds for the agent.
    pub environment: Vec<String>,
    /// The terminal features that the start probes found.
    pub terminal: Vec<String>,
}

/// The default path of the configuration file, when no path is set.
const DEFAULT_CONFIG: &str = "~/.config/lott/config.toml";

/// The inputs of [`lines`].
pub(crate) struct StatusInput<'a> {
    pub context: &'a StatusContext,
    pub handshake: Option<&'a HandshakeInfo>,
    pub abilities: &'a Abilities,
    pub auth_methods: Vec<&'a str>,
    pub session: Option<&'a str>,
    pub directory: &'a Path,
    pub additional_directories: &'a [PathBuf],
    pub live_sessions: usize,
    pub ascii: bool,
    pub mcp_servers: &'a [McpServer],
}

/// The headings of the status view. A heading is a line with no value.
pub const HEADINGS: [&str; 7] = [
    "lott",
    "Agent",
    "Session",
    "MCP servers",
    "Terminal",
    "Capabilities",
    "Messages",
];

/// The lines of the status view, in the order of the status table.
pub(crate) fn lines(input: &StatusInput<'_>) -> Vec<String> {
    let context = input.context;
    let line = |label: &str, value: String| format!("{label}: {}", clean(&value));
    let reported = |value: Option<&String>| match (input.handshake, value) {
        (None, _) => "not connected".to_owned(),
        (Some(_), None) => "not reported".to_owned(),
        (Some(_), Some(value)) => value.clone(),
    };
    let handshake = input.handshake;
    let config = match &context.config {
        Some((path, true)) => path.display().to_string(),
        Some((path, false)) => format!("{} (no file)", path.display()),
        None => format!("{DEFAULT_CONFIG} (no file)"),
    };
    let command = context.command.as_ref().map_or_else(
        || "not reported".to_owned(),
        |command| {
            std::iter::once(&command.program)
                .chain(&command.args)
                .map(|part| part.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" ")
        },
    );
    let mask = if input.ascii { "***" } else { "•••" };
    let environment = list(
        context
            .environment
            .iter()
            .map(|name| format!("{name}={mask}"))
            .collect(),
    );
    let protocol = handshake.map_or_else(
        || "not connected".to_owned(),
        |info| format!("ACP {}", info.protocol),
    );
    let auth = if handshake.is_some() {
        list(input.auth_methods.iter().map(ToString::to_string).collect())
    } else {
        "not connected".to_owned()
    };
    let additional = list(
        input
            .additional_directories
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
    );
    let terminal = list(context.terminal.clone());
    let mut lines = vec![
        "lott".to_owned(),
        line("lott", env!("CARGO_PKG_VERSION").to_owned()),
        line("Configuration", config),
        "Agent".to_owned(),
        line("Agent", reported(handshake.and_then(|i| i.name.as_ref()))),
        line(
            "Agent title",
            reported(handshake.and_then(|i| i.title.as_ref())),
        ),
        line(
            "Agent version",
            reported(handshake.and_then(|i| i.version.as_ref())),
        ),
        line("Command", command),
        line("Environment", environment),
        line("Protocol", protocol),
        line("Auth methods", auth),
        "Session".to_owned(),
        line("Session", input.session.unwrap_or("none").to_owned()),
        line("Directory", input.directory.display().to_string()),
        line("Additional directories", additional),
        line("Live sessions", input.live_sessions.to_string()),
        "MCP servers".to_owned(),
    ];
    lines.extend(server_lines(input));
    lines.extend(["Terminal".to_owned(), line("Terminal", terminal)]);
    if handshake.is_some() {
        let a = input.abilities;
        lines.push("Capabilities".to_owned());
        let yes = |value: bool| if value { "yes" } else { "no" };
        for (name, value) in [
            ("session/load", a.load_session),
            ("session/resume", a.resume_session),
            ("session/list", a.list_sessions),
            ("session/close", a.close_session),
            ("session/delete", a.delete_session),
            ("session/fork", a.fork_session),
            ("session/set_title", a.rename_session),
            ("additional directories", a.additional_directories),
            ("image", a.image_prompt),
            ("audio", a.audio_prompt),
            ("embedded context", a.embedded_context),
            ("logout", a.logout),
            ("steering", a.steering),
            ("session/archive", a.archive),
            ("providers", a.providers),
        ] {
            lines.push(format!("{name}: {}", yes(value)));
        }
    }
    lines
}

/// One line for each server of the configuration, or `none`. A line never
/// shows a header value or an environment value.
fn server_lines(input: &StatusInput<'_>) -> Vec<String> {
    if input.mcp_servers.is_empty() {
        return vec!["none".to_owned()];
    }
    input
        .mcp_servers
        .iter()
        .map(|server| {
            let state = match input.handshake {
                None => "not connected".to_owned(),
                Some(info) => match server.gate(info.protocol, input.abilities) {
                    Ok(()) => "sent".to_owned(),
                    Err(reason) => format!("skipped: {reason}"),
                },
            };
            clean(&format!(
                "{}: {}, {state}",
                server.name,
                server.transport_name()
            ))
        })
        .collect()
}

/// A list with `, ` between the items, or `none`.
fn list(items: Vec<String>) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}

/// Agent text cannot control the terminal.
fn clean(text: &str) -> String {
    clean_single_line(text, TextPlace::Plain)
}
