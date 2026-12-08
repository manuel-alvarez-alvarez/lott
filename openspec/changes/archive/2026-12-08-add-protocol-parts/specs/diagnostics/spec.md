## MODIFIED Requirements

### Requirement: Capability lines of the status view
After the status table, the view SHALL show the heading `Capabilities`.
Then it SHALL show one line for each row of the capability line table.
Each line SHALL be `<name>: yes` or `<name>: no`. The value `no` SHALL have the role `text_dim`.
The value SHALL be `yes` only when the gates of `acp-v1` or `acp-v2` let `lott` use that part.
Until a handshake succeeds, the view SHALL show no capability line.

#### Scenario: Capability line table
- **WHEN** the status view is open on a connected agent
- **THEN** the view has one line for each name of this table, in this order

| Name | Part |
| --- | --- |
| `session/load` | Open a stored session with `session/load` |
| `session/resume` | Open a stored session with `session/resume` |
| `session/list` | List the sessions of the agent |
| `session/close` | Close a session |
| `session/delete` | Delete a session |
| `session/fork` | Fork a session |
| `session/set_title` | Set the title of a session |
| `additional directories` | Send additional directories |
| `image` | Send an image in a prompt |
| `audio` | Send audio in a prompt |
| `embedded context` | Send the text of a file in a prompt |
| `logout` | Log out of the agent |
| `steering` | Send a prompt with `_session/steering` |
| `session/archive` | Archive and put back a session |
| `providers` | Set, list and disable providers |

#### Scenario: Agent with the base of the protocol
- **WHEN** the version 1 `initialize` result has no `agentCapabilities`
- **THEN** each capability line ends with `no`

#### Scenario: Agent that can load sessions
- **WHEN** the version 1 `initialize` result has `"loadSession": true`
- **THEN** the view shows `session/load: yes` and `session/resume: no`

### Requirement: Headings of the status view
Each heading of the status view SHALL be on its own row, in bold with the role `accent`, from column 4.
One empty row SHALL be before each heading, with the exception of the first.
The lines under a heading SHALL start in column 4. The copy of the status SHALL have the headings as plain lines.

#### Scenario: Headings in order
- **WHEN** the status view is open on a connected agent and the footer showed one message
- **THEN** the view shows the headings `lott`, `Agent`, `Session`, `MCP servers`, `Terminal`, `Capabilities` and `Messages`, in this order


### Requirement: Marks for ignored messages
The log SHALL mark each entry that `lott` ignored in full or in part.
A marked row SHALL start with `⚠` (ASCII `!`) and SHALL end with `ignored: <reason>`.
The reason SHALL be the text of the reason table.

#### Scenario: Reason table
- **WHEN** the agent sends a message with a cause of this table
- **THEN** the row of that message ends with `ignored:` and the reason of that row

| Cause | Reason |
| --- | --- |
| A line that is not a JSON-RPC 2.0 message | `invalid line` |
| A notification with a method that `lott` does not know | `unknown notification` |
| A `session/update` with a `sessionUpdate` value that `lott` does not know | `unknown update` |
| A `session/update` for a session that `lott` does not know | `unknown session` |
| A message of a known kind with a body that `lott` cannot read | `malformed` |
| A message with a list of which `lott` dropped one or more items | `item dropped` |
| A response with an ID that is not pending | `unknown response` |
| A `$/cancel_request` for a request that is not pending | `unknown request` |

#### Scenario: Unknown update
- **WHEN** the agent sends `session/update` with `"sessionUpdate": "_vendor_update"`
- **THEN** the row of that message starts with `⚠` and ends with `ignored: unknown update`

#### Scenario: Message that lott applies
- **WHEN** the agent sends `agent_message_chunk` for the visible session
- **THEN** the row of that message has no mark

## ADDED Requirements

### Requirement: Secrets of servers and providers
`lott` gives header values to the agent in `providers/set` and in `mcpServers`, and environment values in a `stdio` server.
`lott` MUST NOT write such a value in a sheet, the status view, the log in memory or the log file.
In the two logs, `lott` SHALL replace each header value of `providers/set` and each `value` of `headers` and `env` in `mcpServers` with `***`. The names SHALL stay.

#### Scenario: Header of a provider in the log
- **WHEN** `lott` sends `providers/set` with the header `Authorization` of `Bearer s3cret`
- **THEN** the detail of that entry in the protocol log shows `"Authorization": "***"`
- **AND** the log file does not hold `s3cret`

#### Scenario: Servers in the log
- **WHEN** `lott` sends `session/new` with the `http` server `docs` with the header `X-Key` of `s3cret` and the `stdio` server `fs` with the env `TOKEN` of `s3cret`
- **THEN** the log shows `"value": "***"` for both entries and the names `X-Key` and `TOKEN`
- **AND** the log file does not hold `s3cret`

#### Scenario: Status view
- **WHEN** the file has a provider with a header of `s3cret`, and the user opens the status view and copies it
- **THEN** the view and the clipboard do not hold `s3cret`
