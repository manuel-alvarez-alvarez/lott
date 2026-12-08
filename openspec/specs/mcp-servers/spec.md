# mcp-servers Specification

## Purpose

The MCP servers capability sends the MCP servers of the user to the agent in each session setup request, and shows what it sent.

## Requirements

### Requirement: Servers in the configuration file
A table `[mcp_servers.<name>]` in the configuration file SHALL name one MCP server. `<name>` SHALL be the name that `lott` sends.
The key `type` SHALL be `stdio`, `http` or `sse`. With no `type`, the server SHALL be `stdio`.
A `stdio` server SHALL have `command`, and MAY have `args`, a list of strings, and `env`, a table of strings.
An `http` or `sse` server SHALL have `url`, and MAY have `headers`, a table of header values.
`lott` MUST NOT write the configuration file.

#### Scenario: Server of each transport
- **WHEN** the file has `[mcp_servers.fs]` with `command = "/usr/bin/mcp-fs"`, `[mcp_servers.docs]` with `type = "http"` and `url = "https://docs.example/mcp"`, and `[mcp_servers.old]` with `type = "sse"` and `url = "https://old.example/sse"`
- **THEN** `lott` has three servers, `fs` as `stdio`, `docs` as `http` and `old` as `sse`, in this order

#### Scenario: Type left out
- **WHEN** the file has `[mcp_servers.fs]` with `command = "/usr/bin/mcp-fs"` and no `type`
- **THEN** the server `fs` is `stdio`

### Requirement: Servers that are not valid
A server table with an unknown `type`, with no `command` for `stdio`, with no `url` for `http` or `sse`, or with a field of a wrong type SHALL be dropped.
`lott` SHALL write one warning note for each dropped server, with its name and the cause. The rule of `Setting that is not valid` of `configuration` applies.
All other servers SHALL stay.

#### Scenario: Stdio server with no command
- **WHEN** the file has `[mcp_servers.fs]` with `type = "stdio"` and no `command`, and a valid server `docs`
- **THEN** a warning note shows `mcp_servers.fs`
- **AND** `lott` sends `docs` and no `fs`

#### Scenario: Unknown type
- **WHEN** the file has `[mcp_servers.x]` with `type = "acp"`
- **THEN** a warning note shows `mcp_servers.x`
- **AND** the status view has no server `x`

### Requirement: Servers in a setup request
`lott` SHALL send the key `mcpServers` in each setup request that carries it: `session/new`, `session/load`, `session/resume` and `session/fork` in version 1, and the same without `session/load` in version 2.
The value SHALL be the servers that the agent accepts, in the order of the file, or `[]`.

#### Scenario: No server configured
- **WHEN** the file has no `mcp_servers` table and the user makes a session
- **THEN** the `params` of `session/new` have `"mcpServers": []`

### Requirement: Wire form of a server
A `stdio` server SHALL have `name`, `command`, `args` and `env`, and in version 2 also `"type": "stdio"`.
An `http` or `sse` server SHALL have `type`, `name`, `url` and `headers`.
`env` and `headers` SHALL be lists of `{name, value}` entries.

#### Scenario: Stdio server in a new session
- **WHEN** the file has `[mcp_servers.fs]` with `command = "/usr/bin/mcp-fs"`, `args = ["--ro"]` and `env = { LOG = "1" }`, and the user makes a session
- **THEN** `session/new` has `"mcpServers": [{"name":"fs","command":"/usr/bin/mcp-fs","args":["--ro"],"env":[{"name":"LOG","value":"1"}]}]`

#### Scenario: Stdio server in version 2
- **WHEN** a version 2 agent has `"session": {"mcp": {"stdio": {}}}`, the file has the server `fs` with `command = "/usr/bin/mcp-fs"`, and the user makes a session
- **THEN** `session/new` has `"mcpServers": [{"type":"stdio","name":"fs","command":"/usr/bin/mcp-fs","args":[],"env":[]}]`

#### Scenario: Http server in a stored session
- **WHEN** the agent accepts `http`, the file has the `http` server `docs` with the header `X-Key` of `k1`, and the user opens a stored session with `session/resume`
- **THEN** `session/resume` has the server `docs` with `"type":"http"` and `"headers":[{"name":"X-Key","value":"k1"}]`

### Requirement: Transports that the agent accepts
`lott` SHALL send a server only when the gate of its transport is present, as the gate table shows. The paths are relative to `agentCapabilities` in version 1 and to `capabilities` in version 2.
`lott` SHALL skip each other server. The reason of the skip SHALL be the text of the table.

#### Scenario: Gate table
- **WHEN** the gate of a row of this table is absent or the other condition of the row holds
- **THEN** `lott` does not send the server and the reason is the text of the row

| Version | Transport | Gate | Reason of the skip |
| --- | --- | --- | --- |
| 1 | `stdio` | None. | none |
| 1 | `http` | `mcpCapabilities.http` is `true`. | `the agent does not accept http` |
| 1 | `sse` | `mcpCapabilities.sse` is `true`. | `the agent does not accept sse` |
| 2 | `stdio` | `session.mcp.stdio` is an object, and `command` is an absolute path. | `the agent does not accept stdio`, or `the command is not an absolute path` |
| 2 | `http` | `session.mcp.http` is an object. | `the agent does not accept http` |
| 2 | `sse` | The transport does not exist in version 2. | `sse does not exist in ACP 2` |

#### Scenario: Version 1 agent without http
- **WHEN** the version 1 agent has `"mcpCapabilities": {"sse": true}` and the file has an `http` server `docs` and an `sse` server `old`
- **THEN** `session/new` has `old` and not `docs`

#### Scenario: Version 1 agent with no capability
- **WHEN** the version 1 `initialize` result has no `mcpCapabilities` and the file has a `stdio` server `fs` and an `http` server `docs`
- **THEN** `session/new` has `fs` and not `docs`

#### Scenario: Version 2 agent
- **WHEN** the version 2 agent has `"session": {"mcp": {"http": {}}}` and the file has `stdio`, `http` and `sse` servers
- **THEN** `session/new` has only the `http` server

### Requirement: Servers in the status view
The status view of `diagnostics` SHALL show under the heading `MCP servers` one line for each server of the configuration, in the order of the file.
The line SHALL be `<name>: <transport>, sent` or `<name>: <transport>, skipped: <reason>`, with the reason of the gate table or of an unset variable.
With no server, the view SHALL show `none`. Before a handshake succeeds, each line SHALL end with `not connected`.
No line SHALL show a header value or an environment value.

#### Scenario: Sent and skipped
- **WHEN** the version 1 agent has no `mcpCapabilities` and the file has the `stdio` server `fs` and the `http` server `docs`
- **THEN** the status view shows `fs: stdio, sent` and `docs: http, skipped: the agent does not accept http`

#### Scenario: No server
- **WHEN** the file has no `mcp_servers` table
- **THEN** the status view shows `none` under `MCP servers`

#### Scenario: Secret in a header
- **WHEN** the `http` server `docs` has the header `Authorization` with the value `s3cret`
- **THEN** the status view and its copy do not hold `s3cret`

### Requirement: Servers that the agent rejects
When a setup request that carried one or more servers fails with the error `-32602`, `lott` SHALL send that request again once, with `"mcpServers": []`.
When the second request succeeds, the timeline SHALL have one warning note `The agent rejected the MCP servers: <names>. <error text>`, with the server names and `, ` between them, and the error text of the first request.
A request with no server, or another error code, SHALL NOT start a second request.

#### Scenario: Agent rejects the servers
- **WHEN** the agent answers `session/new` with the servers `fs` and `docs` with the error `-32602` and the message `bad server`, and then answers the second request with a `sessionId`
- **THEN** the second `session/new` has `"mcpServers": []`
- **AND** the timeline has the warning note `The agent rejected the MCP servers: fs, docs. Error -32602: bad server`

#### Scenario: Other error
- **WHEN** the agent answers `session/new` with the servers `fs` with the error `-32603`
- **THEN** `lott` sends no second `session/new`

### Requirement: Second request that fails
When the second request of `Servers that the agent rejects` fails, `Session start failure` of `sessions` SHALL apply to `session/new` and `session/fork`, and `Open failure` SHALL apply to `session/load` and `session/resume`.

#### Scenario: Second request fails
- **WHEN** the agent answers `session/resume` of `s9` with servers with the error `-32602`, and then answers the second request with the error `-32603` and the message `boom`
- **THEN** the footer shows `Error -32603: boom`
- **AND** the session `s9` is not live
