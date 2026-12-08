# acp-v2 Specification

## Purpose

The acp-v2 capability owns the selection of ACP version 2 and its wire rules: each message that `lott` sends, and how each message of version 2 maps to the model.

## Requirements

### Requirement: Protocol selection
`lott` SHALL ask an agent for ACP version 2 only when the protocol setting in effect is 2.
The setting in effect SHALL be the first of these that is set: the option `--protocol`, the setting `agents.<name>.protocol`, the setting `protocol`.
With none of them, `lott` SHALL ask for version 1, as the capability `acp-v1` defines.

#### Scenario: Default
- **WHEN** no protocol setting is set and the user runs `lott -- fake-agent`
- **THEN** the `initialize` request has `protocolVersion` 1

#### Scenario: Setting of one agent
- **WHEN** the file sets `protocol = 1` and `agents.claude.protocol = 2`, and the user runs `lott claude`
- **THEN** the `initialize` request has `protocolVersion` 2

#### Scenario: Option on the command line
- **WHEN** the file sets `agents.claude.protocol = 2` and the user runs `lott --protocol 1 claude`
- **THEN** the `initialize` request has `protocolVersion` 1

### Requirement: Initialize parameters of version 2
For version 2, `lott` SHALL send `initialize` with `protocolVersion` 2, with `info`, and with the capabilities of the scenario `Parameters of the request`.
`info.name` SHALL be `lott`. `info.version` SHALL be the `lott` version.
`lott` MUST NOT send `clientInfo`, `clientCapabilities` or `_meta` in this request.

#### Scenario: Parameters of the request
- **WHEN** `lott` version `0.1.0` starts an agent with the protocol setting 2
- **THEN** the `params` of the `initialize` request are equal to this JSON object

```json
{
  "protocolVersion": 2,
  "info": { "name": "lott", "version": "0.1.0" },
  "capabilities": {
    "auth": { "terminal": {} },
    "elicitation": { "form": {}, "url": {} },
    "session": { "promptSuggestions": {} }
  }
}
```

### Requirement: Version of the response
After a request for version 2, the `protocolVersion` of the `initialize` result SHALL select what `lott` does.
With 2, `lott` SHALL use the rules of this capability for the connection.
With 1, `lott` SHALL do the steps of the requirement `Agent that selects version 1`.
With each other value, the handshake SHALL fail with the cause `unsupported protocol version <value>`.

#### Scenario: Agent selects version 2
- **WHEN** the agent answers the version 2 request with `"protocolVersion": 2`
- **THEN** the screen shows `Connected`
- **AND** `lott` reads the capabilities from `capabilities`

#### Scenario: Agent selects version 3
- **WHEN** the agent answers with `"protocolVersion": 3`
- **THEN** the screen shows `Handshake failed` and `unsupported protocol version 3`
- **AND** the agent process stops

### Requirement: Agent that selects version 1
The agent can answer a version 2 request with `protocolVersion` 1.
`lott` SHALL then stop that agent process with the shutdown steps of `agent-connection`.
Then `lott` SHALL start the same command one more time and do the version 1 handshake of `acp-v1`.
The screen SHALL show `Connecting` until that handshake ends.
`lott` SHALL write the note `The agent speaks ACP v1` in the first session that it shows.
`lott` SHALL do this at most one time for each start of an agent.

#### Scenario: Agent of version 1
- **WHEN** the protocol setting is 2 and the agent answers with `"protocolVersion": 1`
- **THEN** the first agent process stops
- **AND** a second agent process gets an `initialize` request with `protocolVersion` 1 and `clientCapabilities`
- **AND** the first session shows the note `The agent speaks ACP v1`

#### Scenario: Second process fails
- **WHEN** the second agent process answers `initialize` with the error code `-32603`
- **THEN** the screen shows `Handshake failed` and `-32603`
- **AND** `lott` starts no third agent process

### Requirement: Unsupported version error
When the agent answers `initialize` with the error code `-32022`, the handshake SHALL fail.
The cause SHALL be `unsupported protocol version <requested> (agent supports: <list>)`.
`<list>` SHALL be the numbers of `data.supported` with `, ` between them.
With no readable `data.supported`, the cause SHALL be `unsupported protocol version <requested>`.
`lott` MUST NOT start a second agent process in this case.

#### Scenario: Agent supports a later version only
- **WHEN** the agent answers the version 2 request with the code `-32022` and `"data": {"requested": 2, "supported": [3, 4]}`
- **THEN** the screen shows `Handshake failed` and `unsupported protocol version 2 (agent supports: 3, 4)`

#### Scenario: Error without data
- **WHEN** the agent answers the version 2 request with the code `-32022` and no `data`
- **THEN** the screen shows `Handshake failed` and `unsupported protocol version 2`

### Requirement: Agent information of version 2
The agent name SHALL be `info.title`. Without a title, it SHALL be `info.name`.
Without `info`, it SHALL be the file name of the agent program.
The agent version SHALL be `info.version`.
A result with `protocolVersion` 2 and no `info` MUST NOT fail the handshake.

#### Scenario: Agent with a title
- **WHEN** the agent answers with `"info": {"name": "fake", "title": "Fake Agent", "version": "2.0.0"}`
- **THEN** the screen shows `Connected` and `Fake Agent`

#### Scenario: Agent without information
- **WHEN** the program `/opt/bin/fake-agent` answers with `"protocolVersion": 2` and no `info`
- **THEN** the screen shows `Connected` and `fake-agent`

### Requirement: Capabilities of version 2
`lott` SHALL read what the agent offers from `capabilities` and `authMethods` of the `initialize` result, as the capability table shows.
A capability SHALL be present only when its value is a JSON object. Each other value SHALL count as absent.

#### Scenario: Capability table
- **WHEN** the source of a row of this table is absent
- **THEN** `lott` does not send the methods or the content of that row

| What the agent offers | Source in the `initialize` result |
| --- | --- |
| `session/new`, `session/list`, `session/resume` with a replay, `session/close`, `session/prompt`, `session/cancel` | `capabilities.session` is an object. |
| `session/delete` | `capabilities.session.delete` is an object. |
| `session/fork` | `capabilities.session.fork` is an object. |
| `session/set_title` | `capabilities.session.title` is an object. |
| `session/archive`, `session/unarchive` and the filter `archived` | `capabilities.session.archive` is an object. |
| `stdio` MCP servers in the setup requests | `capabilities.session.mcp.stdio` is an object. |
| `http` MCP servers in the setup requests | `capabilities.session.mcp.http` is an object. |
| `providers/list`, `providers/set` and `providers/disable` | `capabilities.providers` is an object. |
| `additionalDirectories` in the setup requests | `capabilities.session.additionalDirectories` is an object. |
| `image` blocks in a prompt | `capabilities.session.prompt.image` is an object. |
| `audio` blocks in a prompt | `capabilities.session.prompt.audio` is an object. |
| `resource` blocks in a prompt | `capabilities.session.prompt.embeddedContext` is an object. |
| `auth/login` and `auth/logout` | `authMethods` has one or more entries. |

#### Scenario: Agent with sessions and no delete
- **WHEN** the result has `"capabilities": {"session": {}}` and the user opens the session list
- **THEN** `lott` sends `session/list`
- **AND** the action `session.delete` is not available

#### Scenario: Boolean in place of an object
- **WHEN** the result has `"capabilities": {"session": {"prompt": {"image": true}}}`
- **THEN** `lott` sends no `image` block in a prompt

#### Scenario: Agent with archive
- **WHEN** the result has `"capabilities": {"session": {"archive": {}}}` and the user archives a stored session
- **THEN** `lott` sends `session/archive`

#### Scenario: Agent with MCP
- **WHEN** the result has `"capabilities": {"session": {"mcp": {"stdio": {}}}}`
- **THEN** `lott` sends the `stdio` servers and no `http` server

### Requirement: Agent without sessions
When the `initialize` result has no `capabilities.session` object, `lott` MUST NOT send a method that starts with `session/`.
The start view SHALL show `The agent offers no sessions`.
`lott` SHALL continue to run until the user quits.

#### Scenario: Result without the session capability
- **WHEN** the agent answers the version 2 request with `"capabilities": {}`
- **THEN** the start view shows `The agent offers no sessions`
- **AND** `lott` sends no `session/new` request

### Requirement: Methods that version 2 does not have
On a version 2 connection, `lott` MUST NOT send `session/load`, `session/set_mode`, `authenticate`, `logout` or `_session/steering`.
`lott` SHALL answer a request of the agent for `fs/read_text_file`, `fs/write_text_file` or a `terminal/` method with the error `-32601`.
A setup result SHALL give no mode option from `modes`.

#### Scenario: Agent asks for a file
- **WHEN** a version 2 agent sends the request `fs/read_text_file` with the `id` 4
- **THEN** `lott` answers the `id` 4 with the error code `-32601`

#### Scenario: Modes in a setup result
- **WHEN** a version 2 `session/new` result has `modes` and an empty `configOptions` list
- **THEN** the session has no config option

### Requirement: JSON-RPC rules of version 2
Each request of `lott` SHALL have an `id` that is not `null`. `lott` MUST NOT send a batch.
When the agent sends a message with a `method` and `"id": null`, `lott` SHALL answer with the error `-32600` and `"id": null`.
When the agent sends a line with a JSON array, `lott` SHALL answer with one error `-32600` and `"id": null`.
`lott` SHALL apply no message of that array.
For each other line, the requirement `Lines that lott ignores` of `acp-v1` applies.

#### Scenario: Request with a null ID
- **WHEN** a version 2 agent sends `{"jsonrpc":"2.0","id":null,"method":"session/request_permission","params":{}}`
- **THEN** `lott` sends one error response with the code `-32600` and `"id": null`
- **AND** no dialog opens

#### Scenario: Batch
- **WHEN** a version 2 agent sends one line with a JSON array of two notifications
- **THEN** `lott` sends one error response with the code `-32600` and `"id": null`

### Requirement: Session setup of version 2
`lott` SHALL send `session/new`, `session/resume` and `session/fork` by the requirement `Session setup parameters` of `acp-v1`.
The gate of `additionalDirectories` SHALL be the one of the capability table.
The `configOptions` of a setup result SHALL replace the config option list of the session.
The `availableCommands` of a setup result SHALL replace the agent command list of the session.
A setup result MUST NOT change the activity of the session.

#### Scenario: New session with commands
- **WHEN** the `session/new` result has `"sessionId": "s1"`, the config option `model` and the command `web`
- **THEN** the session `s1` has the config option `model` and the agent command `web`

#### Scenario: State before the setup result
- **WHEN** the agent sends `state_update` with `"state": "running"` for `s1` and then the `session/resume` result for `s1`
- **THEN** the session `s1` is `running`

### Requirement: Open a stored session with a replay
To open a stored session, `lott` SHALL send `session/resume` with `"replayFrom": {"type": "start"}`.
Each update of that session that arrives before the update `replay_complete` SHALL be history.
`replay_complete` SHALL end the history. Each later update SHALL be a current update.
When the success response arrives with no `replay_complete` before it, the response SHALL end the history.
In the history, a `subagent_update` SHALL give a child session no activity and no permission to cancel.

#### Scenario: Replay with a marker
- **WHEN** `lott` sends `session/resume` for `s1` and the agent sends `user_message`, `agent_message`, `replay_complete` and then `state_update` with `running`
- **THEN** the timeline of `s1` has the two messages as history
- **AND** the session `s1` is `running`

#### Scenario: Parameters of the request
- **WHEN** the user opens the stored session `s1` with the directory `/work/app`
- **THEN** the `params` of `session/resume` are `{"sessionId":"s1","cwd":"/work/app","mcpServers":[],"replayFrom":{"type":"start"}}`

### Requirement: History that is cut
A replay is cut when the `session/resume` request gets an error response before `replay_complete` arrives.
A replay is also cut when the agent process ends before `replay_complete` arrives.
`lott` SHALL keep the items of a cut replay.
When there are one or more such items, `lott` SHALL write the note `The history is not complete` after them.
The capability `sessions` owns what `lott` then does with the session.

#### Scenario: Error in the middle of a replay
- **WHEN** the agent sends two `agent_message` updates for `s1` and then answers `session/resume` with the error code `-32603`
- **THEN** the timeline of `s1` has the two messages
- **AND** the timeline ends with the note `The history is not complete`

#### Scenario: Error before the first update
- **WHEN** the agent answers `session/resume` with the error code `-32002` and sends no update
- **THEN** `lott` writes no note `The history is not complete`

### Requirement: Prompt request of version 2
`lott` SHALL send `session/prompt` with `sessionId`, `prompt` and `idempotencyKey`.
`idempotencyKey` SHALL be a new random UUID in the text form of 36 characters with lower case letters.
`lott` MUST NOT send the same `idempotencyKey` in two requests.
`lott` SHALL send `session/prompt` in each activity of the session. This is the send-now action of version 2.
`prompt.submit` in a busy session SHALL still put the prompt in the queue of `lott`.

#### Scenario: Key of a prompt
- **WHEN** the user sends two prompts in the session `s1`
- **THEN** each `session/prompt` request has an `idempotencyKey` of 36 characters
- **AND** the two keys are different

#### Scenario: Send now in a running session
- **WHEN** the session `s1` is `running` and the user runs `prompt.send_now` with the draft `Use port 8080`
- **THEN** `lott` sends `session/prompt` at once
- **AND** `lott` sends no `session/cancel`

#### Scenario: Enter in a running session
- **WHEN** the session `s1` is `running` and the user presses `Enter` with the draft `Next step`
- **THEN** `lott` sends no `session/prompt` request
- **AND** the queue of `s1` has the prompt `Next step`

### Requirement: Prompt that the agent takes
The result of `session/prompt` SHALL mark the prompt as accepted, also with no `messageId`. It MUST NOT end a turn.
The user message of the prompt SHALL get the key `messageId` of the result.
When the timeline has a user message with that `messageId` from the agent, the two SHALL become one item.
That item SHALL keep the earlier place of the two and SHALL have the content from the agent.
A later `user_message` or `user_message_chunk` with that `messageId` SHALL change that item.

#### Scenario: Response and then the user message
- **WHEN** the agent answers `session/prompt` with `"messageId": "u1"` and then sends `user_message` with `"messageId": "u1"` and the text `fix the test`
- **THEN** the timeline has one user message, with the text `fix the test`

#### Scenario: User message and then the response
- **WHEN** the agent sends `user_message` with `"messageId": "u1"` and then answers `session/prompt` with `"messageId": "u1"`
- **THEN** the timeline has one user message, at the place of the prompt

### Requirement: Prompt that the agent does not take
A JSON-RPC error response to `session/prompt` SHALL mean that the agent did not insert the prompt.
The user message of a prompt from an idle session SHALL get the state `not sent`, with the error.
A prompt sent into a busy session SHALL go back to the front of the queue (`prompt-turn`).
The error MUST NOT end a turn or change the activity.
With the code `-32800`, the cause SHALL be a cancel.
With the code `-32000`, `lott` SHALL also report a login need to `authentication`.

#### Scenario: Error on a prompt in a running session
- **WHEN** the session `s1` is `running`, `lott` sent `fix it` into it with `session/prompt`, and the agent answers with the error code `-32602`
- **THEN** the first prompt of the queue of `s1` is `fix it`
- **AND** the session `s1` is `running`

#### Scenario: Prompt that a cancel drops
- **WHEN** the user sends a prompt in the idle session `s1`, the agent reports `running`, the user interrupts `s1`, and the agent answers that `session/prompt` with the error code `-32800`
- **THEN** the user message of that prompt has the state `not sent`, with the cause of a cancel

### Requirement: Activity from state updates
`state_update` SHALL set the reported state of the session, as the state table shows.
A session SHALL be `idle` until its first `state_update`.
While a permission request or a question of the session waits for the user, the activity SHALL be `requires action`.
At each other time, the activity SHALL be the reported state.

#### Scenario: State table
- **WHEN** the agent sends `state_update` with a `state` of this table and no request waits
- **THEN** the session has the activity of that row

| `state` | Activity |
| --- | --- |
| `running` | `running` |
| `idle` | `idle` |
| `requires_action` | `requires action` |
| `unknown` | `unknown` |
| Any other text | `busy` |

#### Scenario: Unknown state text
- **WHEN** the agent sends `state_update` with `"state": "_compacting"`
- **THEN** the session is `busy`
- **AND** the screen shows no error

#### Scenario: Request for background work
- **WHEN** the reported state of `s1` is `idle` and the agent sends `session/request_permission` for `s1`
- **THEN** the session `s1` is `requires action`
- **AND** the session `s1` is `idle` again after `lott` answers the request

### Requirement: Turn of version 2
A turn SHALL start when a `state_update` changes the reported state from `idle` to a different state.
The turn SHALL end at the next `state_update` with `idle`.
`stopReason` of that update SHALL be the stop reason of the turn. An absent or `null` `stopReason` SHALL be not reported.
With the stop reason `error`, the `error` object of the update SHALL be the error of the turn.
`usage` of that update SHALL be the token use of the turn, with the fields of `acp-v1`.

#### Scenario: Turn with a stop reason
- **WHEN** the agent sends `state_update` with `running` and then with `{"state":"idle","stopReason":"end_turn"}`
- **THEN** one turn ends with the stop reason `end_turn`

#### Scenario: Turn that fails
- **WHEN** the agent sends `{"state":"idle","stopReason":"error","error":{"code":-32603,"message":"model overloaded"}}` after `running`
- **THEN** the turn ends with the stop reason `error`, the code `-32603` and the message `model overloaded`

#### Scenario: Idle without a stop reason
- **WHEN** the agent sends `state_update` with `running` and then with `{"state":"idle"}`
- **THEN** one turn ends, and its stop reason is not reported

### Requirement: Repeated idle state
A `state_update` with `idle` for a session whose reported state is `idle` MUST NOT end a turn.
`lott` SHALL ignore the `stopReason`, the `error` and the `usage` of such an update.
`lott` SHALL apply the `background` of such an update.

#### Scenario: Two idle updates
- **WHEN** the agent sends `running`, then `{"state":"idle","stopReason":"end_turn"}`, then `{"state":"idle","stopReason":"end_turn","background":[]}`
- **THEN** one turn ends
- **AND** the background work of the session is none

### Requirement: Background work
The `background` of each `state_update` SHALL replace the background work of the session.
An absent `background` and a `background` of `null` SHALL mean not reported. An empty list SHALL mean none.
An item SHALL have the type `terminal` with `terminalId`, `tool_call` with `toolCallId`, or `subagent` with `sessionId`.
An item with a different `type` SHALL stay in the list with its type name. It SHALL count as work that runs.

#### Scenario: Three states of the list
- **WHEN** the agent sends `state_update` with a `background` of this table
- **THEN** the background work of the session is the value of that row

| `background` | Background work |
| --- | --- |
| Absent | Not reported |
| `null` | Not reported |
| `[]` | None |
| `[{"type":"terminal","terminalId":"t1"}]` | The terminal `t1` |

#### Scenario: Item of an unknown type
- **WHEN** the agent sends `state_update` with `"background": [{"type":"_job","id":"j1"}]`
- **THEN** the background work has one item of the type `_job`

### Requirement: Whole messages
`user_message`, `agent_message` and `agent_thought` SHALL make or change the item with the key session, kind and `messageId`.
A `content` list SHALL replace the full content. A `content` of `null` or `[]` SHALL empty the content. An absent `content` SHALL keep it.
An update for a new key SHALL make the item at the end of the timeline.
The same `messageId` for two kinds SHALL be two items.

#### Scenario: Message replaces the streamed content
- **WHEN** the agent message `m1` has the text `Helo` and the agent sends `agent_message` with `"messageId": "m1"` and the text `Hello`
- **THEN** the timeline has one agent message `m1` with the text `Hello`
- **AND** the item keeps its place in the timeline

#### Scenario: Null clears the content
- **WHEN** the agent sends `agent_message` with `"messageId": "m1"` and `"content": null`
- **THEN** the agent message `m1` has no content

#### Scenario: Same ID for two kinds
- **WHEN** the agent sends `agent_thought` and `agent_message` with the same `"messageId": "x1"`
- **THEN** the timeline has one thought and one agent message

### Requirement: Message chunks of version 2
`user_message_chunk`, `agent_message_chunk` and `agent_thought_chunk` SHALL append one content block to the item with the key session, kind and `messageId`.
A chunk for a `messageId` that the session does not have for that kind SHALL make the item.
A chunk with no `messageId` is a malformed update.
A chunk for a different item MUST NOT end or move an item.

#### Scenario: Two messages in turns
- **WHEN** the agent sends chunks for the agent messages `m1`, `m2` and then `m1` again
- **THEN** the timeline has the two agent messages `m1` and `m2` in this order
- **AND** the third chunk is at the end of `m1`

#### Scenario: Chunk without an ID
- **WHEN** a version 2 agent sends `agent_message_chunk` with no `messageId`
- **THEN** the timeline does not change
- **AND** the protocol log has the message with a mark

### Requirement: Tool call updates of version 2
`tool_call_update` SHALL make the tool call `toolCallId` when the session does not have it. Else it SHALL change it.
An absent field SHALL keep the stored value. `null` SHALL clear it. A value SHALL replace it.
The fields are `title`, `name`, `kind`, `status`, `content`, `locations`, `rawInput`, `rawOutput` and `capabilities`.
With no title, the title SHALL be `name`, or `Tool call` with no name.
With no kind, the kind SHALL be `other`. With no status, the status SHALL be `pending`.

#### Scenario: First update makes the tool call
- **WHEN** the session has no tool call `call_1` and the agent sends `tool_call_update` with `"toolCallId": "call_1"` and `"title": "Run tests"`
- **THEN** the timeline has the tool call `call_1` with the title `Run tests`, the kind `other` and the status `pending`

#### Scenario: Null clears a field
- **WHEN** the tool call `call_1` has the title `Run tests` and the name `bash`, and the agent sends `tool_call_update` with `"title": null`
- **THEN** the tool call `call_1` has the title `bash`

#### Scenario: Absent field keeps the value
- **WHEN** the tool call `call_1` has two locations and the agent sends `tool_call_update` with only `"status": "completed"`
- **THEN** the tool call `call_1` has two locations and the status `completed`

### Requirement: Tool call content chunk
`tool_call_content_chunk` SHALL append the one content item of `content` to the content list of the tool call `toolCallId`.
A chunk for a `toolCallId` that the session does not have SHALL make the tool call.
A later `tool_call_update` with a `content` list SHALL replace the whole list, also the appended items.

#### Scenario: Chunk appends an item
- **WHEN** the tool call `call_1` has one content item and the agent sends `tool_call_content_chunk` with a `text` block `line 2`
- **THEN** the tool call `call_1` has two content items, and the second one is `line 2`

#### Scenario: Chunk for an unknown tool call
- **WHEN** the session has no tool call `call_5` and the agent sends `tool_call_content_chunk` for `call_5`
- **THEN** the timeline has the tool call `call_5` with the title `Tool call` and one content item

### Requirement: Tool call status and kind of version 2
The status of a tool call SHALL be `pending`, `in_progress`, `paused`, `completed`, `failed` or `cancelled`.
The statuses `completed`, `failed` and `cancelled` SHALL be final.
`lott` SHALL treat each other `status` text as `in_progress`.
`lott` SHALL keep a `kind` that it does not know as text.
A `line` of 0 in a location SHALL count as absent.

#### Scenario: Unknown status
- **WHEN** the agent sends `tool_call_update` with `"status": "waiting_for_slot"`
- **THEN** the tool call has the status `in_progress`

#### Scenario: Unknown kind
- **WHEN** the agent sends `tool_call_update` with `"kind": "browse"`
- **THEN** the tool call has the kind `browse`

#### Scenario: Paused tool call
- **WHEN** the agent sends `tool_call_update` with `"status": "paused"`
- **THEN** the tool call has the status `paused`, and the status is not final

### Requirement: Stop of one tool call
`lott` SHALL be able to stop a tool call only while its stored `capabilities` has `cancel` with a JSON object.
To stop it, `lott` SHALL send the request `tool_call/cancel` with `sessionId` and `toolCallId`.
A success response MUST NOT change the tool call. Only an update of the agent changes it.
For an error `-32602`, the footer message SHALL be `The agent cannot stop this tool call`.
For each other error, the footer message SHALL be the error text of `acp-v1`.

#### Scenario: Tool call that the user stops
- **WHEN** the tool call `call_1` of `s1` has `"capabilities": {"cancel": {}}` and the user runs `view.cancel_item` on it
- **THEN** `lott` sends `tool_call/cancel` with `{"sessionId":"s1","toolCallId":"call_1"}`
- **AND** the tool call keeps its status until the agent sends an update

#### Scenario: Capability is cleared
- **WHEN** the agent sends `tool_call_update` for `call_1` with `"capabilities": null` and the user runs `view.cancel_item` on it
- **THEN** `lott` sends no `tool_call/cancel` request

#### Scenario: Agent refuses the stop
- **WHEN** the agent answers `tool_call/cancel` with the error code `-32602`
- **THEN** the footer shows `The agent cannot stop this tool call`

### Requirement: Terminal updates
`terminal_update` SHALL make or change the display terminal `terminalId` of the session.
Each field SHALL have the three states of a tool call update.
`command` and `cwd` SHALL be text. `size` SHALL hold `cols` and `rows`.
`output.data` SHALL be a snapshot in base64 that replaces all stored bytes of the terminal.
An `exitStatus` object with `exitCode` and `signal` SHALL end the terminal. Each of the two can be `null`.
`capabilities.cancel` with a JSON object SHALL permit a stop of the terminal.

#### Scenario: Snapshot replaces the output
- **WHEN** the terminal `t1` has the output `old` and the agent sends `terminal_update` with `"output": {"data": "bmV3"}`
- **THEN** the terminal `t1` has the output `new`

#### Scenario: Exit with a negative code
- **WHEN** the agent sends `terminal_update` for `t1` with `"exitStatus": {"exitCode": -1, "signal": null}`
- **THEN** the terminal `t1` is ended with the exit code -1

#### Scenario: First update with a command
- **WHEN** the session has no terminal `t2` and the agent sends `terminal_update` with `"terminalId": "t2"`, `"command": "npm test"` and `"cwd": "/work"`
- **THEN** the session has the display terminal `t2` with the command `npm test`, the directory `/work` and no exit

### Requirement: Terminal output chunks
`terminal_output_chunk` SHALL append the bytes of `data` to the terminal `terminalId`. `data` is base64.
`lott` SHALL decode each chunk alone and then append its bytes.
`lott` SHALL read characters from the joined bytes, because two chunks can share one UTF-8 sequence.
A chunk for a `terminalId` that the session does not have SHALL make the terminal.
A chunk whose `data` is not base64 is a malformed update.

#### Scenario: Character in two chunks
- **WHEN** the agent sends a chunk for `t1` with the data `ww==`, which is the byte `0xC3`
- **AND** the agent then sends a chunk for `t1` with the data `qQ==`, which is the byte `0xA9`
- **THEN** the output of `t1` is the one character `é`

#### Scenario: Chunk for an unknown terminal
- **WHEN** the session has no terminal `t3` and the agent sends `terminal_output_chunk` with `"terminalId": "t3"` and `"data": "aGk="`
- **THEN** the session has the display terminal `t3` with the output `hi`

#### Scenario: Data that is not base64
- **WHEN** the agent sends `terminal_output_chunk` with `"data": "%%%"`
- **THEN** no terminal gets output
- **AND** the protocol log has the message with a mark

### Requirement: Stop of one terminal
`lott` SHALL be able to stop a display terminal only while its stored `capabilities` has `cancel` with a JSON object.
A terminal with an exit MUST NOT get a stop request.
To stop it, `lott` SHALL send the request `terminal/cancel` with `sessionId` and `terminalId`.
A success response MUST NOT change the terminal.
For an error `-32602`, the footer message SHALL be `The agent cannot stop this terminal`.
For each other error, the footer message SHALL be the error text of `acp-v1`.

#### Scenario: Terminal that the user stops
- **WHEN** the terminal `t1` of `s1` has `"capabilities": {"cancel": {}}` and no exit, and the user runs `view.cancel_item` on it
- **THEN** `lott` sends `terminal/cancel` with `{"sessionId":"s1","terminalId":"t1"}`

#### Scenario: Agent refuses the stop
- **WHEN** the agent answers `terminal/cancel` with the error code `-32602`
- **THEN** the footer shows `The agent cannot stop this terminal`

### Requirement: Diff content of version 2
A `diff` content item SHALL hold the file changes of `changes` and the optional `patch`.
Each change SHALL have `operation` and `path`, and the optional `oldPath`, `fileType` and `mimeType`.
The operations are `add`, `delete`, `modify`, `move` and `copy`. `lott` SHALL keep each other `operation` as text.
`lott` SHALL drop a change with no `path`. A `move` or a `copy` with no `oldPath` SHALL stay, as an exception to `Malformed list item`.
The other content item types are those of `acp-v1`.

#### Scenario: Move with a patch
- **WHEN** a tool call has a `diff` item with the change `{"operation":"move","oldPath":"/work/a.rs","path":"/work/b.rs"}`
- **THEN** the diff has one change of the kind `move` from `/work/a.rs` to `/work/b.rs`

#### Scenario: Unknown operation
- **WHEN** a `diff` item has the change `{"operation":"chmod","path":"/work/run.sh"}`
- **THEN** the diff has one change with the operation text `chmod` for `/work/run.sh`

### Requirement: Patch formats
`lott` SHALL keep the `format` and the `text` of a `patch` with the diff.
The capability `tool-calls` owns how a diff shows each format, and how a diff with no `patch` shows.

#### Scenario: Git patch
- **WHEN** a `diff` item has `"patch": {"format": "git_patch", "text": "--- /work/a.rs\n+++ /work/a.rs\n@@ -1 +1 @@\n-a\n+b\n"}`
- **THEN** the diff has the patch format `git_patch` and that patch text

#### Scenario: Other patch format
- **WHEN** a `diff` item has one change `modify` for `/work/a.rs` and `"patch": {"format": "_xdelta", "text": "…"}`
- **THEN** the diff has the change `modify` for `/work/a.rs`
- **AND** the diff has the patch format `_xdelta`

#### Scenario: Diff without a patch
- **WHEN** a `diff` item has one change `delete` for `/work/old.rs` and no `patch`
- **THEN** the diff has the change `delete` for `/work/old.rs` and no patch

### Requirement: Permission request of version 2
`session/request_permission` SHALL make a permission request with `title`, the optional `description`, a subject and the options.
For the subject type `tool_call`, `lott` SHALL apply `subject.toolCall` as a `tool_call_update`. The subject SHALL be that tool call.
For the type `command`, the subject SHALL be `command`, `cwd`, and the optional `toolCallId` and `terminalId`.
With no `subject` or a different type, the request SHALL have no subject.
`lott` SHALL keep each option `kind` as text.

#### Scenario: Tool call subject makes the tool call
- **WHEN** the agent sends a request with `"title": "Allow edit?"` and `"subject": {"type": "tool_call", "toolCall": {"toolCallId": "call_3", "title": "Edit a.rs"}}`
- **THEN** the timeline has the tool call `call_3` with the title `Edit a.rs`
- **AND** the permission request has the title `Allow edit?` and that tool call as its subject

#### Scenario: Command subject
- **WHEN** the agent sends a request with `"subject": {"type": "command", "command": "rm -rf build", "cwd": "/work"}`
- **THEN** the permission request has the command `rm -rf build` and the directory `/work`

#### Scenario: Unknown subject
- **WHEN** the agent sends a request with `"title": "Allow?"` and `"subject": {"type": "_network", "host": "example.com"}`
- **THEN** the permission request has the title `Allow?` and no subject

### Requirement: Interrupt of version 2
To interrupt a session, `lott` SHALL send the notification `session/cancel` with the `sessionId`.
A `state_update` with `idle` and the stop reason `cancelled` SHALL confirm the interrupt.
An `idle` state with a different stop reason SHALL end the turn with that stop reason.
`lott` SHALL continue to apply the updates of the session after `session/cancel`.

#### Scenario: Agent confirms the interrupt
- **WHEN** the user interrupts the session `s1` and the agent sends `{"state":"idle","stopReason":"cancelled"}`
- **THEN** the turn ends with the stop reason `cancelled`

#### Scenario: Work ends before the interrupt
- **WHEN** the user interrupts the session `s1` and the agent sends `{"state":"idle","stopReason":"end_turn"}`
- **THEN** the turn ends with the stop reason `end_turn`

### Requirement: Waiting requests after an interrupt of version 2
`lott` SHALL answer the waiting requests of a session at once after `session/cancel` in two reported states: `running` and `requires_action`.
The answer SHALL be `cancelled` for a permission request and the action `cancel` for a question.
In each other state, the requests SHALL wait for the user or for `$/cancel_request` of the agent.
An interrupt of a parent MUST NOT answer the requests of a child session.
An `idle` state MUST NOT answer a waiting request.

#### Scenario: Interrupt of running work
- **WHEN** the reported state of `s1` is `requires_action` and the permission request with the `id` 5 waits
- **AND** the user interrupts `s1`
- **THEN** `lott` sends `session/cancel` and then the outcome `cancelled` for the `id` 5

#### Scenario: Request for background work
- **WHEN** the reported state of `s1` is `idle` and the permission request with the `id` 6 waits
- **AND** the user interrupts `s1`
- **THEN** `lott` sends no response for the `id` 6
- **AND** the dialog stays open

#### Scenario: Agent withdraws the request
- **WHEN** the agent then sends `$/cancel_request` with `"requestId": 6`
- **THEN** the dialog closes
- **AND** `lott` sends the outcome `cancelled` for the `id` 6

### Requirement: Close of a session of version 2
After a successful `session/close`, each tool call of the session that is not final SHALL get the status `cancelled`.
Each display terminal of the session with no exit SHALL be ended, with an exit that is not reported.
`lott` SHALL answer each request of the session that still waits with `cancelled`, or with the action `cancel`.

#### Scenario: Close with open work
- **WHEN** the session `s1` has the tool call `call_1` with the status `in_progress` and the terminal `t1` with no exit
- **AND** `session/close` for `s1` succeeds
- **THEN** the tool call `call_1` has the status `cancelled`
- **AND** the terminal `t1` is ended, and its exit code is not reported

### Requirement: Config options of version 2
Each config option SHALL have its ID in `configId`, and each group its ID in `groupId`. The other fields are those of `acp-v1`.
For a `select` option, `lott` SHALL send `session/set_config_option` with `"type": "id"` and the value ID in `value`.
For a `boolean` option, `lott` SHALL send `"type": "boolean"` and a JSON boolean in `value`.
`lott` SHALL drop an option of a different `type`.
Each response and each `config_option_update` SHALL replace the list.

#### Scenario: Select value
- **WHEN** the user sets the option `model` of the session `s1` to `opus`
- **THEN** the `params` of `session/set_config_option` are `{"sessionId":"s1","configId":"model","type":"id","value":"opus"}`

#### Scenario: Boolean value
- **WHEN** the user sets the boolean option `fast` of the session `s1` to off
- **THEN** the `params` are `{"sessionId":"s1","configId":"fast","type":"boolean","value":false}`

#### Scenario: Option of an unknown type
- **WHEN** the agent sends the options `model` of the type `select` and `budget` of the type `slider`
- **THEN** the session has one config option, with the ID `model`

### Requirement: Agent commands of version 2
Each `available_commands_update` SHALL replace the agent command list of the session.
An entry of `availableCommands` with `"type": "command"` SHALL be an agent command. An entry with `"type": "skill"` SHALL be a skill.
An `input` with `"type": "text"` SHALL give the hint `input.hint`. An `input` of a different type SHALL give no hint.
`lott` MUST NOT show an entry of a different `type` in the slash list.

#### Scenario: Command with a text input
- **WHEN** the agent sends `{"type":"command","name":"web","description":"Search","input":{"type":"text","hint":"query"}}`
- **THEN** the session has the agent command `web` with the hint `query`

#### Scenario: Entry of a different type
- **WHEN** the agent sends the entries `{"type":"skill","name":"review","description":"Review"}`, `{"type":"_macro","name":"m1"}` and `{"type":"command","name":"web","description":"Search"}`
- **THEN** the slash list shows `/web` and `/review`
- **AND** the slash list does not show `/m1`

### Requirement: Plans of version 2
`plan_update` and `plan_removed` SHALL have the effects that `acp-v1` gives them. The update `plan` does not exist in version 2.
A plan of an unknown `type` SHALL be a plan of that kind name. The capability `plans` owns how it shows.
The status of a plan entry SHALL be `pending`, `in_progress`, `completed` or `cancelled`.
An entry with a different `status` or a `priority` that `lott` does not know SHALL stay, with that field unknown.

#### Scenario: Plan of an unknown type
- **WHEN** the agent sends `plan_update` with `"plan": {"type": "_graph", "planId": "p1"}`
- **THEN** the session has the plan `p1` of the kind `_graph`

#### Scenario: Cancelled entry
- **WHEN** the agent sends `plan_update` of the type `items` with an entry of the status `cancelled`
- **THEN** the plan has that entry with the status `cancelled`

#### Scenario: Entry with an unknown priority
- **WHEN** the agent sends an entry with `"priority": "urgent"` and `"status": "pending"`
- **THEN** the plan has that entry with the status `pending` and an unknown priority

### Requirement: Updates without a capability
On a version 2 connection, `lott` SHALL apply `notice`, `compaction_update`, `compaction_summary_chunk`, `subagent_update`, `session_message`, `session_message_chunk` and `cursor_update` as `acp-v1` defines.
`lott` declares no capability for them in `initialize`, and needs none for `cursor_update`.
In `compaction_update`, an absent `status` SHALL keep the status, and a `status` of `null` SHALL set it to `in_progress`.

#### Scenario: Notice on a version 2 connection
- **WHEN** a version 2 agent sends `notice` with `"severity": "info"` and `"title": "Synced"`
- **THEN** the timeline has one Notice item with the title `Synced`

#### Scenario: Compaction update without a status
- **WHEN** the compaction `c1` has the status `completed` and the agent sends `compaction_update` with only `"error": "late fault"`
- **THEN** the Compaction item `c1` has the status `completed` and the error `late fault`

#### Scenario: Compaction status of null
- **WHEN** the compaction `c1` has the status `failed` and the agent sends `compaction_update` with `"status": null`
- **THEN** the Compaction item `c1` has the status `in_progress`

#### Scenario: Cursor update on a version 2 connection
- **WHEN** a version 2 agent sends `cursor_update` with `"cursorId": "c1"` and an anchor
- **THEN** the session has the cursor `c1`
- **AND** the `initialize` request had no cursor capability

### Requirement: State of a child session of version 2
A child session SHALL get its activity from two sources: the `state` of a `subagent_update` on its parent, and a `state_update` with its own `sessionId`.
The source that arrives last SHALL give the activity.
The state table of this capability applies to each of the two sources.

#### Scenario: Child reports its own state
- **WHEN** the agent sends `subagent_update` for `c1` with `"state": {"state": "running"}` and then `state_update` with `"sessionId": "c1"` and `{"state":"idle","stopReason":"end_turn"}`
- **THEN** the child `c1` is `idle` with the stop reason `end_turn`

### Requirement: Unknown data of version 2
`lott` SHALL handle each value of version 2 that it does not know as the unknown data table shows.
An unknown value MUST NOT end the connection and MUST NOT show as an error.

#### Scenario: Unknown data table
- **WHEN** a version 2 agent sends an item of this table with a discriminator that `lott` does not know
- **THEN** `lott` has the effect of that row

| Item | Effect |
| --- | --- |
| `sessionUpdate` of an update | No effect. The protocol log has the message with a mark. |
| `type` of a content block | An unsupported content block that keeps the type name. |
| `type` of a tool call content item | An unsupported content item that keeps the type name. |
| `state` of a `state_update` | The activity `busy`. |
| `stopReason` of an `idle` state | The stop reason is the value as text. |
| `type` of a background item | The item stays with its type name. |
| `kind` of a permission option, `severity`, `category`, `fileType` | The value stays as text. |
| `type` of an auth method | `lott` does not offer the method. The protocol log has a mark. |

#### Scenario: Unknown stop reason
- **WHEN** the agent sends `{"state":"idle","stopReason":"_budget"}` after `running`
- **THEN** the turn ends with the stop reason `_budget`

### Requirement: Malformed message of a known kind
A message can have a discriminator that `lott` knows and a body that `lott` cannot read.
`lott` SHALL ignore such a message.
`lott` MUST NOT handle such a message as an unknown value.
`lott` SHALL write the message to the protocol log, and the connection SHALL stay open.
For a request, `lott` SHALL answer with the error `-32602`.

#### Scenario: State update without a state
- **WHEN** the session is `running` and the agent sends `state_update` with no `state`
- **THEN** the session is `running`
- **AND** the protocol log has the message with a mark

#### Scenario: Terminal update without an ID
- **WHEN** the agent sends `terminal_update` with no `terminalId`
- **THEN** no terminal changes

### Requirement: Meta of version 2
`lott` SHALL ignore each `_meta` value of a version 2 message. A `_meta` patch MUST NOT change the model.
`lott` SHALL send no `_meta` on a version 2 connection.
The `_meta` rules of `acp-v1` for display terminals, steering and legacy terminal auth do not apply.

#### Scenario: Meta patch on a tool call
- **WHEN** the agent sends `tool_call_update` with `"status": "completed"` and `"_meta": {"terminal_output": {"terminal_id": "t1", "data": "x"}}`
- **THEN** the tool call has the status `completed`
- **AND** no terminal gets output

### Requirement: Cost of version 2
In a version 2 `usage_update`, an absent `cost` SHALL keep the cost of the session.
A `cost` of `null` SHALL clear the cost. A `cost` with `amount` and `currency` SHALL replace it.
`used` and `size` SHALL have the effect that `acp-v1` gives them.

#### Scenario: Three states of the cost
- **WHEN** the session has the cost 0.42 `USD` and gets `usage_update` with a `cost` of this table
- **THEN** the cost of the session is the value of that row

| `cost` in the update | Cost of the session |
| --- | --- |
| Absent | 0.42 `USD` |
| `null` | Not reported |
| `{"amount": 0.5, "currency": "USD"}` | 0.5 `USD` |

### Requirement: Auth of version 2
Each entry of `authMethods` SHALL have its ID in `methodId`.
An entry with the `type` `agent`, or with no `type`, SHALL be an agent method.
An entry with the `type` `terminal` SHALL be a terminal method. Its `env` SHALL be a list of objects with `name` and `value`.
`lott` SHALL send `auth/login` with `methodId` where `acp-v1` sends `authenticate`.
`lott` SHALL send `auth/logout` where `acp-v1` sends `logout`. `agent.logout` SHALL be available when `authMethods` has one or more entries.

#### Scenario: Terminal method with an environment list
- **WHEN** the result has the method `{"type":"terminal","methodId":"login","name":"Log in","args":["--login"],"env":[{"name":"NO_BROWSER","value":"1"}]}`
- **THEN** `lott` has the terminal method `login` with the argument `--login` and the entry `NO_BROWSER`

#### Scenario: Login request
- **WHEN** the user selects the agent method `api-key` in the login view of a version 2 connection
- **THEN** `lott` sends `auth/login` with `{"methodId":"api-key"}`
- **AND** `lott` sends no `authenticate` request

#### Scenario: Agent with no auth method
- **WHEN** the version 2 result has no `authMethods`
- **THEN** the action `agent.logout` is not available

### Requirement: Rules shared with version 1
On a version 2 connection, each requirement of `acp-v1` in the shared rule table SHALL apply. Only a requirement of this capability can change it.
Each other requirement of `acp-v1` SHALL apply only where a requirement of this capability names it.

#### Scenario: Shared rule table
- **WHEN** a version 2 agent sends the message of a scenario of a requirement of this table
- **THEN** `lott` has the effect of that scenario

| Requirement of `acp-v1` |
| --- |
| `Request IDs` |
| `Permission answer` |
| `Question from the agent` |
| `Question answer` |
| `Malformed request from the agent` |
| `Request for an unknown session` |
| `Request that the agent withdraws` |
| `Methods that lott does not serve` |
| `Unknown notifications` |
| `Session information update` |
| `Notice update` |
| `Subagent update` |
| `Activity of a child session` |
| `Session messages` |
| `Prompt suggestions update` |
| `Update for an unknown session` |
| `Child session routing` |
| `Malformed list item` |
| `Cancel of a request of lott` |
| `Error text` |

#### Scenario: Unknown extension request on version 2
- **WHEN** a version 2 agent sends the request `_vendor/ask` with the `id` 12
- **THEN** `lott` answers the `id` 12 with the error code `-32601`
