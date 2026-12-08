//! The MCP servers of the `mcp-servers` capability.
//!
//! The configuration file names the servers. The adapter sends the servers
//! that the agent accepts, and the status view shows what it sent.

use crate::agent::Abilities;

/// An MCP server of the configuration file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServer {
    /// The name that `lott` sends.
    pub name: String,
    pub transport: McpTransport,
    /// The first environment variable of a header that is not set. `lott`
    /// skips the server then.
    pub unset_variable: Option<String>,
}

/// How `lott` reaches an MCP server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpTransport {
    Stdio {
        command: String,
        args: Vec<String>,
        /// The environment entries, in the order of the file.
        env: Vec<(String, String)>,
    },
    Http {
        url: String,
        /// The header entries, in the order of the file.
        headers: Vec<(String, String)>,
    },
    Sse {
        url: String,
        headers: Vec<(String, String)>,
    },
}

impl McpServer {
    /// The name of the transport, as the configuration file spells it.
    pub fn transport_name(&self) -> &'static str {
        match self.transport {
            McpTransport::Stdio { .. } => "stdio",
            McpTransport::Http { .. } => "http",
            McpTransport::Sse { .. } => "sse",
        }
    }

    /// `Ok` when the agent accepts the server in ACP version `protocol`.
    /// `Err` holds the reason of the skip.
    ///
    /// # Errors
    ///
    /// Gives the reason text of the gate table of `mcp-servers`.
    pub fn gate(&self, protocol: u8, abilities: &Abilities) -> Result<(), String> {
        self.transport_gate(protocol, abilities)
            .map_err(str::to_owned)?;
        match &self.unset_variable {
            Some(name) => Err(format!("unset variable {name}")),
            None => Ok(()),
        }
    }

    fn transport_gate(&self, protocol: u8, abilities: &Abilities) -> Result<(), &'static str> {
        match (&self.transport, protocol) {
            (McpTransport::Stdio { command, .. }, 2) => {
                if !abilities.mcp_stdio {
                    Err("the agent does not accept stdio")
                } else if !command.starts_with('/') {
                    Err("the command is not an absolute path")
                } else {
                    Ok(())
                }
            }
            (McpTransport::Stdio { .. }, _) => Ok(()),
            (McpTransport::Http { .. }, _) if abilities.mcp_http => Ok(()),
            (McpTransport::Http { .. }, _) => Err("the agent does not accept http"),
            (McpTransport::Sse { .. }, 2) => Err("sse does not exist in ACP 2"),
            (McpTransport::Sse { .. }, _) if abilities.mcp_sse => Ok(()),
            (McpTransport::Sse { .. }, _) => Err("the agent does not accept sse"),
        }
    }
}
