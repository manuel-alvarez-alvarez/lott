# diagnostics Specification

## Purpose

The diagnostics capability lets the user see what `lott` and the agent send: a protocol log on the screen, a log file, and a status view of the connection.

## Requirements

### Requirement: Protocol log in memory
`lott` SHALL keep the last 2000 entries of the protocol log in memory. The reason for 2000 is bounded memory for about one long turn.
An entry SHALL be one sent message, one received message, or one received line that is not a valid message.
When entry 2001 arrives, `lott` SHALL drop the oldest entry.
The log SHALL cover the full run. A new agent process MUST NOT clear it.

#### Scenario: Oldest entry drops
- **WHEN** the log has 2000 entries and the agent sends one more notification
- **THEN** the log has 2000 entries
- **AND** the first entry of before is not in the log

#### Scenario: Log after a new agent process
- **WHEN** `lott` starts a new agent process after a terminal login
- **THEN** the log has the entries of the first process and then the `initialize` request to the second process

### Requirement: Data of a log entry
Each entry SHALL have the time, the direction, the kind, the method, the request ID, and the size in bytes.
The direction SHALL be send or receive. The kind SHALL be request, response, notification or invalid line.
The size SHALL be the number of bytes of the line, without the line end.
An entry of a response SHALL have the method of the request that it answers, when `lott` knows that request.

#### Scenario: Entry of a request
- **WHEN** `lott` sends a `session/prompt` request with the `id` 7 in a line of 1024 bytes
- **THEN** the log has an entry with the direction send, the kind request and the method `session/prompt`
- **AND** that entry has the ID 7 and the size 1024

#### Scenario: Entry of an invalid line
- **WHEN** a connected agent writes the line `hello`
- **THEN** the log has an entry with the direction receive, the kind invalid line and the size 5

### Requirement: Large message in the log
The log in memory SHALL keep at most the first 16 KiB of the text of each entry.
The reason for 16 KiB is that 2000 entries then use at most 32 MiB.
The size of the entry SHALL stay the size of the full line.

#### Scenario: Prompt with an image
- **WHEN** `lott` sends a `session/prompt` request in a line of 2 MiB
- **THEN** the entry keeps 16 KiB of text
- **AND** the entry has the size 2097152

### Requirement: Protocol log view
The action `app.protocol_log` SHALL open the protocol log as an overlay with the keys of the `viewer` context.
The view SHALL have the title `Protocol log` and one row for each entry, with the newest entry last.
With no entry, the view SHALL show `No messages`.
The action `app.protocol_log` SHALL close the view when the view is open.
The log SHALL work in each connection state.

#### Scenario: Open with the key
- **WHEN** the user presses `F12` in the composer
- **THEN** the screen shows `Protocol log` and a row for the `initialize` request

#### Scenario: Open with the slash name
- **WHEN** the user sends the draft `/log`
- **THEN** the protocol log opens
- **AND** no prompt goes to the agent

#### Scenario: Same key closes the view
- **WHEN** the protocol log is open and the user presses `F12`
- **THEN** the protocol log is closed

#### Scenario: Agent that did not start
- **WHEN** the screen shows `Agent failed to start` and the user presses `F12`
- **THEN** the protocol log shows `No messages`

### Requirement: Rows of the log
Each row SHALL show these parts in this order: time, direction mark, kind, method, ID and size.
The time SHALL show as `HH:MM:SS` in local time, the ID as `#<id>` and the size as `<bytes> B`.
The direction mark SHALL be `→` (ASCII `>`) for send and `←` (ASCII `<`) for receive.
The kind SHALL show as `request`, `response`, `notification` or `invalid line`.
A row of `session/update` SHALL also show the `sessionUpdate` value after the method.

#### Scenario: Row of a request
- **WHEN** `lott` sent `session/prompt` with the `id` 7 in 1024 bytes at 12:03:04
- **THEN** the row shows `12:03:04 → request session/prompt #7 1024 B`

#### Scenario: Row of an update
- **WHEN** the agent sent `session/update` with `"sessionUpdate": "agent_message_chunk"` in 310 bytes at 12:03:05
- **THEN** the row shows `12:03:05 ← notification session/update agent_message_chunk 310 B`

#### Scenario: ASCII symbols
- **WHEN** the setting `ui.ascii` is `true`
- **THEN** the row of a sent request shows `>` in place of `→`

### Requirement: Rows of responses and invalid lines
A row of a success response SHALL show `ok` after the ID. A row of an error response SHALL show `error <code>` after the ID.
A row of a response to a request that `lott` does not know SHALL show no method.
A row of an invalid line SHALL show the start of the line where a different row shows the method.
The rules of the capability `content-safety` apply to that text.

#### Scenario: Row of an error response
- **WHEN** the agent answered the `session/new` request with the `id` 2 with the error code `-32000` in 96 bytes at 12:03:06
- **THEN** the row shows `12:03:06 ← response session/new #2 error -32000 96 B`

#### Scenario: Row of an invalid line
- **WHEN** the agent wrote the line `hello` at 12:03:07
- **THEN** the row shows `12:03:07 ← invalid line hello 5 B`

### Requirement: Log rows on a narrow screen
On a screen with fewer than 80 columns, a row SHALL NOT show the time and the size.
A row that is still wider than the screen SHALL be cut at the right edge.

#### Scenario: Screen of 40 columns
- **WHEN** the screen has 40 columns and the log has the request `session/request_permission` with the `id` 12 from the agent
- **THEN** the row shows `← request session/request_permission #12`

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

### Requirement: Follow of new entries
When the view opens, the cursor SHALL be on the last row.
While the cursor is on the last row, a new entry SHALL move the cursor to the new last row.
While the cursor is on a different row, a new entry MUST NOT move the cursor or scroll the view.
`view.bottom` SHALL start the follow again.

#### Scenario: Log follows the agent
- **WHEN** the protocol log is open with the cursor on the last row and the agent sends a notification
- **THEN** the new row shows, and the cursor is on it

#### Scenario: User reads older rows
- **WHEN** the user moves the cursor up by three rows and the agent sends a notification
- **THEN** the cursor stays on its row
- **AND** the rows on the screen do not move

### Requirement: Message detail
`view.toggle_item` SHALL show the text of the entry of the cursor below its row, and SHALL fold it again.
For a valid message, the text SHALL be the JSON of the message.
The JSON SHALL have one key on each line and an indent of 2 spaces.
For an invalid line, the text SHALL be the line.
For a cut entry, the text SHALL be the kept text with no change.
The line `… +<bytes> bytes` (ASCII `... +<bytes> bytes`) SHALL follow it.
The rules of the capability `content-safety` apply to the text.

#### Scenario: Detail of a request
- **WHEN** the cursor is on the row of the `initialize` request and the user presses `Enter`
- **THEN** the lines below the row show `"method": "initialize"` and `"protocolVersion": 1` on separate lines

#### Scenario: Detail of a cut entry
- **WHEN** the cursor is on an entry of 2097152 bytes and the user presses `Enter`
- **THEN** the detail ends with `… +2080768 bytes`

#### Scenario: Escape sequence in a message
- **WHEN** an entry has a string with the character U+001B and the user opens its detail
- **THEN** the detail shows `\u001b` as text
- **AND** the terminal does not receive the byte `0x1B` from the entry

### Requirement: Search in the log
`view.search` SHALL search the rows and the kept text of each entry, with no difference between upper and lower case.
`view.search_next` and `view.search_previous` SHALL move the cursor to the next match and to the match before.
With no match, the footer message SHALL be `No match`.

#### Scenario: Search for a method
- **WHEN** the user presses `/`, types `request_permission` and presses `Enter`
- **THEN** the cursor is on the next row with `session/request_permission`

#### Scenario: Search for ignored messages
- **WHEN** the user searches for `ignored:`
- **THEN** the cursor is on a marked row

#### Scenario: No match
- **WHEN** the user searches for `zzzz` and no entry has that text
- **THEN** the footer shows `No match`

### Requirement: Copy from the log
`view.copy_item` SHALL copy the detail text of the entry of the cursor to the clipboard.
The footer message SHALL be `Copied 1 message`.
In the section of the agent error output, `view.copy_item` SHALL copy the line of the cursor. The footer message SHALL be `Copied 1 line`.

#### Scenario: Copy a message
- **WHEN** the cursor is on the row of the `initialize` request and the user presses `y`
- **THEN** the clipboard has the JSON of that request with an indent of 2 spaces
- **AND** the footer message starts with `Copied 1 message`

### Requirement: Close the log
`view.close` SHALL close the protocol log. The view under it SHALL show as before.
The log view MUST NOT change the draft, the queue or a pending request.
A viewer action that this capability does not name SHALL have no effect in the log view.

#### Scenario: Close with q
- **WHEN** the draft is `fix the test`, the protocol log is open and the user presses `q`
- **THEN** the protocol log is closed
- **AND** the draft is `fix the test`

#### Scenario: Action for a tool call
- **WHEN** the protocol log is open and the user presses `x`
- **THEN** `lott` sends no message to the agent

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

### Requirement: Long line of the agent error output
`lott` SHALL keep at most the first 10 000 characters of each line of the agent error output.
The reason is bounded memory. The number is the display limit of the capability `content-safety`.

#### Scenario: Line of 1 MiB
- **WHEN** the agent writes one line of 1 MiB to standard error
- **THEN** `lott` keeps 10 000 characters of that line
- **AND** `lott` continues to read the messages of the agent

### Requirement: Log is not in the transcript
`lott` MUST NOT show an entry of the protocol log in a timeline.
`lott` MUST NOT show a line of the agent error output in a timeline.
An ignored message MUST NOT make an item or a footer message. Its one effect on a timeline SHALL be the note of `Note of ignored messages`.

#### Scenario: Unknown notification
- **WHEN** the configuration changes no key, and the agent sends the notification `_vendor/ping` and writes `debug` to standard error
- **THEN** the footer does not change
- **AND** the only new item of the transcript is the note `lott ignored 1 message · F12 log`
- **AND** the transcript does not show `debug`
- **AND** the protocol log has the notification

### Requirement: Log file
With a value in `log.file`, `lott` SHALL append one JSON line to that file for each entry, at once.
A valid message SHALL be `{"time":"<time>","dir":"<dir>","message":<message>}`. `<dir>` SHALL be `send` or `recv`. `<message>` SHALL be the full JSON-RPC message.
An invalid line SHALL be `{"time":"<time>","dir":"recv","invalid":"<text>"}`.
A line of the agent error output SHALL be `{"time":"<time>","stderr":"<line>"}`.
`<time>` SHALL be RFC 3339 in UTC with milliseconds.

#### Scenario: Lines of a handshake
- **WHEN** the user runs `lott --log /tmp/acp.jsonl -- fake-agent` and the handshake succeeds
- **THEN** line 1 of `/tmp/acp.jsonl` has `"dir":"send"` and a `message` with `"method":"initialize"`
- **AND** line 2 has `"dir":"recv"` and a `message` with `"id":1` and `result`

#### Scenario: Invalid line and error output
- **WHEN** the agent writes `hello` to standard output and `warn: slow` to standard error
- **THEN** the file has a line with `"dir":"recv"` and `"invalid":"hello"`
- **AND** the file has a line with `"stderr":"warn: slow"` and no `dir`

#### Scenario: Time format
- **WHEN** `lott` sends a message at 12:03:04.123 UTC on 2026-12-06
- **THEN** the line has `"time":"2026-12-06T12:03:04.123Z"`

#### Scenario: Large message in the file
- **WHEN** `lott` sends a `session/prompt` request in a line of 2 MiB
- **THEN** the `message` of the file line is the full request

### Requirement: Path and mode of the log file
`lott` SHALL open the log file before it starts the agent.
A relative path SHALL be relative to the directory where `lott` started. A path that starts with `~/` SHALL start at the home directory.
When `lott` makes the file, the file SHALL have the mode `0600`. `lott` MUST NOT change the mode or the content of a file that exists.
`lott` MUST NOT make a directory for the log file. `lott` SHALL set no limit on the size of the file.

#### Scenario: New file
- **WHEN** `/tmp/acp.jsonl` does not exist and the user runs `lott --log /tmp/acp.jsonl -- fake-agent`
- **THEN** the file exists with the mode `0600`

#### Scenario: File that exists
- **WHEN** `/tmp/acp.jsonl` has 3 lines and the user runs `lott --log /tmp/acp.jsonl -- fake-agent`
- **THEN** the first 3 lines of the file do not change
- **AND** the line of the `initialize` request is line 4

#### Scenario: No log file
- **WHEN** the setting `log.file` has no value and the option `--log` is absent
- **THEN** `lott` writes no log file

### Requirement: Fault of the log file
When `lott` cannot open or write the log file, it SHALL stop the writes to the file.
`lott` SHALL continue to run.
`lott` SHALL write one note `Cannot write the log file <path>: <system error>`.
The note SHALL be in the visible session. With no visible session, it SHALL be in the first session that `lott` shows.
The log in memory SHALL continue.

#### Scenario: Directory that does not exist
- **WHEN** the user runs `lott --log /no/such/dir/acp.jsonl -- fake-agent`
- **THEN** the handshake succeeds
- **AND** the first session shows one note that starts with `Cannot write the log file /no/such/dir/acp.jsonl:`

#### Scenario: Write fault during the run
- **WHEN** a write to the log file fails and the agent then sends 10 notifications
- **THEN** the session has one note for the log file
- **AND** the protocol log in memory has the 10 notifications

### Requirement: Log file at a reload
At `config.reload`, a changed `log.file` SHALL apply at once: `lott` SHALL close the old file and open the new file.
A removed `log.file` SHALL stop the writes.
After a fault of the log file, `config.reload` SHALL make `lott` open the file again.
The option `--log` SHALL keep its file for the full run.

#### Scenario: New path at a reload
- **WHEN** the file sets `log.file = "/tmp/a.jsonl"`, the user changes it to `/tmp/b.jsonl` and runs `config.reload`
- **THEN** the next message is in `/tmp/b.jsonl`
- **AND** the next message is not in `/tmp/a.jsonl`

### Requirement: Secrets in the diagnostics
`lott` gives environment entries to the agent process and to a login command.
`lott` MUST NOT write the value of such an entry.
This applies to the log in memory, the log file and the status view.
In an `initialize` result, `lott` SHALL replace each `env` value of an auth method with `***` in the two logs.
The status view SHALL show each environment entry of the agent as `<NAME>=•••` (ASCII `<NAME>=***`).

#### Scenario: Environment of a named agent
- **WHEN** the file sets `agents.claude.env = { API_KEY = "s3cret" }` and the user runs `lott --log /tmp/acp.jsonl claude`
- **THEN** the status view shows `API_KEY=•••`
- **AND** the status view and the file `/tmp/acp.jsonl` do not hold `s3cret`

#### Scenario: Environment of a terminal auth method
- **WHEN** the `initialize` result has a terminal method with `"env": {"TOKEN": "s3cret"}`
- **THEN** the detail of that entry in the protocol log shows `"TOKEN": "***"`
- **AND** the log file does not hold `s3cret`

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

### Requirement: Status values that are not known
A value that the agent did not report SHALL show as `not reported`.
An empty list SHALL show as `none`. With no visible session, `Session` SHALL show `none`.
With no configuration file, `Configuration` SHALL show the default path and ` (no file)`.
Until a handshake succeeds, `Protocol`, `Agent`, `Agent title`, `Agent version` and `Auth methods` SHALL show `not connected`.
With no visible session, `Directory` SHALL show the directory where `lott` started.

#### Scenario: Agent without agent information
- **WHEN** the `initialize` result has no `agentInfo` and no `authMethods`
- **THEN** the view shows `Agent: not reported`, `Agent version: not reported` and `Auth methods: none`

#### Scenario: Before the handshake
- **WHEN** the agent did not answer `initialize` and the user runs `app.status`
- **THEN** the view shows `Protocol: not connected` and `Session: none`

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

### Requirement: Copy of the status
In the status view, `view.copy_item` SHALL copy all lines of the view to the clipboard as plain text.
The footer message SHALL be `Copied the status`.
The copied text SHALL have the hidden values as the view shows them.

#### Scenario: Copy the status
- **WHEN** the status view is open and the user presses `y`
- **THEN** the clipboard has the line `Protocol: ACP 1`
- **AND** the footer message starts with `Copied the status`

### Requirement: Headings of the status view
Each heading of the status view SHALL be on its own row, in bold with the role `accent`, from column 4.
One empty row SHALL be before each heading, with the exception of the first.
The lines under a heading SHALL start in column 4. The copy of the status SHALL have the headings as plain lines.

#### Scenario: Headings in order
- **WHEN** the status view is open on a connected agent and the footer showed one message
- **THEN** the view shows the headings `lott`, `Agent`, `Session`, `MCP servers`, `Terminal`, `Capabilities` and `Messages`, in this order

### Requirement: Note of ignored messages
For the messages that `Marks for ignored messages` marks, the timeline SHALL get one dim information note for each turn: `lott ignored <N> messages · <key> log`, or `1 message`.
The key SHALL be that of `app.protocol_log`. With no key, the note SHALL end with ` · /log`. The count SHALL change in place. Messages outside a turn SHALL share one note until the next turn starts.
The note SHALL go in the session of the message, or else in the visible session.

#### Scenario: Three ignored messages in a turn
- **WHEN** the configuration changes no key and the agent sends three `session/update` messages with an unknown `sessionUpdate` in one turn of the visible session
- **THEN** the timeline has one note `lott ignored 3 messages · F12 log`

#### Scenario: One ignored message
- **WHEN** the configuration changes no key and the agent sends one line that is not a JSON-RPC 2.0 message during a turn
- **THEN** the timeline has one note `lott ignored 1 message · F12 log`

#### Scenario: Log action with no key
- **WHEN** the configuration has `[keys.global]` with `"app.protocol_log" = []` and the agent sends one ignored message in a turn
- **THEN** the timeline has one note `lott ignored 1 message · /log`

#### Scenario: Two turns
- **WHEN** the agent sends one ignored message in a turn and two ignored messages in the next turn
- **THEN** the timeline has the note `lott ignored 1 message · F12 log` and later the note `lott ignored 2 messages · F12 log`

#### Scenario: Messages outside a turn
- **WHEN** no turn runs and the agent sends two messages that `lott` ignores
- **THEN** the timeline has one note `lott ignored 2 messages · F12 log`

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
