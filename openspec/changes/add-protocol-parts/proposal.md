## Why

The agents of `lott` can take MCP servers and provider settings, archive sessions and fork a session at a cursor.
`lott` sends no MCP server, no provider setting, no archive request and no cursor today.
The user wants these four parts, with the settings in the configuration file and no editor in the UI.

## What Changes

The change has four parts. Each part is one code task in [tasks.md](tasks.md). Each requirement belongs to one part.

### Part: MCP servers

- A `[mcp_servers.<name>]` table in the configuration file names each server. A server is `stdio`, `http` or, in version 1 only, `sse`.
- `lott` sends the servers in each setup request that has `mcpServers`. It sends only the transports that the agent accepts.
- The status view lists each server with its transport and `sent`, or the reason for the skip.
- When the agent rejects the servers, the setup goes on without them and the transcript gets a warning note.

### Part: providers

- A `[agents.<name>.providers.<id>]` table gives the API type, the base URL and the headers. A header value can name an environment variable.
- `lott` sends `providers/set` once after the `initialize` result, only when the agent has the `providers` capability.
- The action `providers.view`, with the slash name `/providers`, opens a sheet with each provider and its API type and base URL, or `disabled`.
- The action `providers.disable`, with the key `x` in the new context `providers`, disables the selected provider until the agent restarts. A required provider cannot be disabled.
- No header value shows in a sheet, the status view, the protocol log or the log file.

### Part: archive

- The action `session.archive` archives the selected row of the session list. A live row asks for a confirmation first.
- `Tab` reaches the scope `Archived`. In that scope the same action puts a session back.
- `list.accept` on an archived row puts the session back and opens it.
- The actions, the scope and the `archived` filter exist only when the agent has the archive capability.

### Part: cursors

- `lott` stores each cursor of a `cursor_update` with the patch rules of the protocol. In version 1, `lott` advertises `session.cursors`.
- In the transcript viewer, an item with a cursor that can fork shows the dim fact `⑂ fork after` or `⑂ fork before`. The action `view.fork_here` forks the session at that item.
- An item with no cursor, or with an anchor that `lott` cannot place, has no fact and no action. The main view does not change.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `mcp-servers` | Servers in the configuration file | Added |
| `mcp-servers` | Servers that are not valid | Added |
| `mcp-servers` | Servers in a setup request | Added |
| `mcp-servers` | Wire form of a server | Added |
| `mcp-servers` | Transports that the agent accepts | Added |
| `mcp-servers` | Servers in the status view | Added |
| `mcp-servers` | Servers that the agent rejects | Added |
| `mcp-servers` | Second request that fails | Added |
| `providers` | Providers in the configuration file | Added |
| `providers` | Header values from the environment | Added |
| `providers` | Provider settings at the start | Added |
| `providers` | Provider settings after a restart | Added |
| `providers` | Provider sheet | Added |
| `providers` | States of the provider sheet | Added |
| `providers` | Provider sheet without the capability | Added |
| `providers` | Disable a provider | Added |
| `sessions` | Stored sessions from the agent | Modified |
| `sessions` | Header of the session list | Modified |
| `sessions` | Confirmation dialog | Modified |
| `sessions` | Cycle of the scopes | Added |
| `sessions` | Archive a session | Added |
| `sessions` | Archive of a live session | Added |
| `sessions` | Archived scope | Added |
| `sessions` | Put a session back | Added |
| `sessions` | Open an archived session | Added |
| `sessions` | Archive without the capability | Added |
| `configuration` | Tables of servers and providers | Added |
| `diagnostics` | Capability lines of the status view | Modified |
| `diagnostics` | Headings of the status view | Modified |
| `diagnostics` | Marks for ignored messages | Modified |
| `diagnostics` | Secrets of servers and providers | Added |
| `session-cursors` | Stored cursors | Added |
| `session-cursors` | Patch of cursor capabilities | Added |
| `session-cursors` | Fork fact | Added |
| `session-cursors` | Fork at a cursor | Added |
| `session-cursors` | Availability of the fork at a cursor | Added |
| `session-cursors` | Timeline of a fork at a cursor | Added |
| `session-cursors` | Items with no usable cursor | Added |
| `icons` | Fork icon | Added |
| `acp-v1` | Initialize parameters | Modified |
| `acp-v1` | Method gates | Modified |
| `acp-v1` | Session setup parameters | Modified |
| `acp-v1` | Session updates | Modified |
| `acp-v1` | Unknown and malformed updates | Modified |
| `acp-v2` | Capabilities of version 2 | Modified |
| `acp-v2` | Updates without a capability | Modified |
| `commands` | Client commands | Modified |
| `commands` | Groups of the palette and the help | Modified |
| `keymap` | Contexts | Modified |
| `keymap` | Default keys of the session list | Modified |
| `keymap` | Default keys of the provider sheet | Added |
| `keymap` | Default keys of the viewer fork | Added |

## Capabilities

### New Capabilities

- `mcp-servers`: the servers, their gates, their status and their rejection.
- `providers`: the provider tables, the start, the sheet and the disable action.
- `session-cursors`: the stored cursors, the fork fact and the fork at a cursor.

### Modified Capabilities

- `sessions`: the archive actions, the scope `Archived` and the open of an archived session.
- `configuration`: the tables `mcp_servers` and `agents.<name>.providers`.
- `diagnostics`: the secrets, the status view and its capability lines.
- `acp-v1` and `acp-v2`: the gates and the updates of the four parts. `cursor_update` is no longer an unknown update.
- `commands` and `keymap`: the actions, their groups, the context `providers` and their keys.
- `icons`: the fork icon.

## Impact

- Code: `crates/lott-acp/src/v1/` and `v2/` for the wire, `crates/lott-core` for the model and the actions, `crates/lott-tui` for the sheet and the fact.
- Tests: each requirement has scenarios that the code tasks cite.
- Out of scope: the transport `acp` and the method `mcp/message`, the client methods `fs/*` and `terminal/*`, a form that edits a server or a provider, and a write to the configuration file.
- Open an archived session by ID, as `--resume <id>` does, is also out of scope. The open error shows as today.
- This change modifies no requirement that the change `revamp-look` modifies. It adds its viewer key and its fact in new requirements beside the viewer of that change.
