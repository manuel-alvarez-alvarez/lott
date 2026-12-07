## MODIFIED Requirements

### Requirement: Status view
The action `app.status` SHALL open a full sheet with the title `Status` and the keys of the `viewer` context.
The view SHALL show one line for each row of the status table, in that order, as `<label>: <value>`, under the heading of its row.
The label and its colon SHALL have the role `text_dim`, and the value the role `text`, so that the values stand out.
The view SHALL show the state at each draw. `view.close` SHALL close it.

#### Scenario: Status table
- **WHEN** the user runs `app.status` on a connected agent with a visible session
- **THEN** the view has a line for each row of this table, under the heading of its row

| Heading | Label | Value |
| --- | --- | --- |
| `lott` | `lott` | The `lott` version |
| `lott` | `Configuration` | The path of the configuration file |
| `Agent` | `Agent` | The name of the agent from the `initialize` result |
| `Agent` | `Agent title` | The title of the agent from the `initialize` result |
| `Agent` | `Agent version` | The version of the agent from the `initialize` result |
| `Agent` | `Command` | The agent program and its arguments |
| `Agent` | `Environment` | The environment entries that `lott` adds for the agent, with hidden values |
| `Agent` | `Protocol` | `ACP 1` or `ACP 2` |
| `Agent` | `Auth methods` | The names of the auth methods, with `, ` between them |
| `Session` | `Session` | The ID of the visible session |
| `Session` | `Directory` | The working directory of the visible session |
| `Session` | `Additional directories` | The additional directories of the visible session |
| `Session` | `Live sessions` | The number of live sessions |
| `Terminal` | `Terminal` | The terminal features that the capability `terminal-integration` found |

#### Scenario: Open with the slash name
- **WHEN** the agent `Fake Agent` with the name `fake` and the version `1.2.0` is connected and the user sends the draft `/status`
- **THEN** the view shows `Agent: fake`, `Agent title: Fake Agent`, `Agent version: 1.2.0` and `Protocol: ACP 1`
- **AND** no prompt goes to the agent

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

#### Scenario: Agent with the base of the protocol
- **WHEN** the version 1 `initialize` result has no `agentCapabilities`
- **THEN** each capability line ends with `no`

#### Scenario: Agent that can load sessions
- **WHEN** the version 1 `initialize` result has `"loadSession": true`
- **THEN** the view shows `session/load: yes` and `session/resume: no`

### Requirement: Agent error output section
`lott` SHALL keep the last 200 lines of the standard error of the agent. The reason for 200 is one long error report.
The action `view.next_section`, with the default key `tab`, SHALL change between the sections `Messages` and `Agent error output`.
The fact of the title rule of the protocol log SHALL name the section in view.
The second section SHALL show one row for each kept line, newest last. The follow rule of the log applies. With no line, it SHALL show `No error output`.

#### Scenario: Change of the section
- **WHEN** the agent wrote `warn: slow` to standard error, the protocol log is open and the user presses `Tab`
- **THEN** the view shows `Agent error output` and the row `warn: slow`

#### Scenario: More than 200 lines
- **WHEN** the agent wrote the lines `line-1` to `line-250` to standard error
- **THEN** the section shows `line-51` to `line-250`
- **AND** the section does not show `line-50`

#### Scenario: Agent that wrote nothing
- **WHEN** the agent wrote nothing to standard error and the user opens the second section
- **THEN** the section shows `No error output`

#### Scenario: Section in the title rule
- **WHEN** the protocol log opens
- **THEN** the title rule ends with `Messages ──`
- **AND** after `Tab` it ends with `Agent error output ──`

## ADDED Requirements

### Requirement: Headings of the status view
Each heading of the status view SHALL be on its own row, in bold with the role `accent`, from column 4.
One empty row SHALL be before each heading, with the exception of the first.
The lines under a heading SHALL start in column 4. The copy of the status SHALL have the headings as plain lines.

#### Scenario: Headings in order
- **WHEN** the status view is open on a connected agent and the footer showed one message
- **THEN** the view shows the headings `lott`, `Agent`, `Session`, `Terminal`, `Capabilities` and `Messages`, in this order
