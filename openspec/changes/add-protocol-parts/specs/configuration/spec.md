## ADDED Requirements

### Requirement: Tables of servers and providers
The configuration file SHALL accept the tables `[mcp_servers.<name>]` and `[agents.<name>.providers.<id>]` as the capabilities `mcp-servers` and `providers` define them.
These tables are not in the settings table. Each has the effect that its capability gives.
`lott` SHALL read them at the start and at `config.reload`. A change at a reload SHALL apply to the next setup request and the next start of the agent. A warning note SHALL say so.

#### Scenario: Reload of a server
- **WHEN** the user adds the server `docs` to the file and runs `config.reload`
- **THEN** a warning note says that the change applies to the next session
- **AND** the next `session/new` has the server `docs`

#### Scenario: Unknown field of a server
- **WHEN** the file has `[mcp_servers.fs]` with `command = "/usr/bin/mcp-fs"` and `color = "red"`
- **THEN** a warning note shows `unknown setting mcp_servers.fs.color`
- **AND** `lott` sends the server `fs`
