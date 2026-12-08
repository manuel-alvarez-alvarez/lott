# acp-v1 Specification

## Purpose

The acp-v1 capability owns the wire rules of ACP version 1: each message that `lott` sends, and the model effect of each message from the agent.

## Requirements

### Requirement: Initialize parameters
`lott` SHALL send `initialize` with `protocolVersion` 1, with `clientInfo`, and with the client capabilities of the scenario `Parameters of the request`.
`clientInfo.name` SHALL be `lott`. `clientInfo.version` SHALL be the `lott` version.
`lott` MUST NOT declare `fs.readTextFile`, `fs.writeTextFile` or `terminal` as supported.
`lott` SHALL send `session.cursors` as `{}`, to announce that it keeps session cursors.

#### Scenario: Parameters of the request
- **WHEN** `lott` version `0.1.0` starts an agent with the default settings
- **THEN** the `params` of the `initialize` request are equal to this JSON object

```json
{
  "protocolVersion": 1,
  "clientInfo": { "name": "lott", "version": "0.1.0" },
  "clientCapabilities": {
    "fs": { "readTextFile": false, "writeTextFile": false },
    "terminal": false,
    "auth": { "terminal": true },
    "elicitation": { "form": {}, "url": {} },
    "plan": {},
    "subagents": {},
    "session": {
      "configOptions": { "boolean": {} },
      "notices": {},
      "compaction": {},
      "promptSuggestions": {},
      "cursors": {}
    },
    "_meta": { "terminal_output": true, "terminal-auth": true }
  }
}
```

#### Scenario: No session cursors
- **WHEN** the agent reads the `initialize` request
- **THEN** `clientCapabilities.session.cursors` is `{}`

### Requirement: Request IDs
Each request of `lott` SHALL have an integer `id`.
The `initialize` request SHALL have the `id` 1.
Each later request SHALL have the `id` of the request before it plus 1.
A new agent process SHALL start again at 1.
`lott` MUST NOT send a JSON-RPC batch.

#### Scenario: IDs increase
- **WHEN** `lott` sends `initialize` and then `session/new`
- **THEN** the `initialize` request has the `id` 1
- **AND** the `session/new` request has the `id` 2

#### Scenario: New agent process
- **WHEN** `lott` starts a new agent process after a terminal login
- **THEN** the `initialize` request to the new process has the `id` 1

### Requirement: Lines that lott ignores
After the handshake, `lott` SHALL ignore a line that is not one JSON-RPC 2.0 message. A line with a JSON array is such a line.
`lott` SHALL ignore a response whose `id` is not the `id` of a pending request.
`lott` SHALL read `params` with the value `null` as absent `params`.
The connection SHALL stay open in each case.
`lott` SHALL write each ignored line and each ignored response to the protocol log. The capability `diagnostics` owns the log.

#### Scenario: Invalid line between two updates
- **WHEN** a connected agent sends the line `hello` and then an `agent_message_chunk` with the text `Hi`
- **THEN** the timeline has an agent message with the text `Hi`
- **AND** the protocol log has the line `hello` with a mark

#### Scenario: Batch from the agent
- **WHEN** a connected agent sends one line with a JSON array of two notifications
- **THEN** `lott` applies no notification of the array
- **AND** the connection stays open

#### Scenario: Response with an unknown ID
- **WHEN** no request with the `id` 99 is pending and the agent sends a response with the `id` 99
- **THEN** no state of `lott` changes
- **AND** the protocol log has the response with a mark

#### Scenario: Null parameters
- **WHEN** the agent sends the request `terminal/create` with the `id` 4 and `"params": null`
- **THEN** `lott` answers the `id` 4 with the error code `-32601`

### Requirement: Method gates
`lott` SHALL send only the methods of the method table.
`lott` MUST NOT send a method when the gate of its row is absent.
The capability paths of the table are relative to `agentCapabilities` in the `initialize` result.

#### Scenario: Method table
- **WHEN** the gate of a row of this table is absent
- **THEN** `lott` does not send the method of that row

| Method | Kind | Gate |
| --- | --- | --- |
| `initialize` | request | None. |
| `authenticate` | request | The method ID is in `authMethods`, and the method is an agent method. |
| `logout` | request | `auth.logout` is an object. |
| `session/new` | request | None. |
| `session/load` | request | `loadSession` is `true`. |
| `session/resume` | request | `sessionCapabilities.resume` is an object. |
| `session/list` | request | `sessionCapabilities.list` is an object. |
| `session/close` | request | `sessionCapabilities.close` is an object. |
| `session/delete` | request | `sessionCapabilities.delete` is an object. |
| `session/fork` | request | `sessionCapabilities.fork` is an object. |
| `session/set_title` | request | `sessionCapabilities.title` is an object. |
| `session/archive` | request | `sessionCapabilities.archive` is an object. |
| `session/unarchive` | request | `sessionCapabilities.archive` is an object. |
| `providers/list` | request | `providers` is an object. |
| `providers/set` | request | `providers` is an object. |
| `providers/disable` | request | `providers` is an object, and the provider is not required. |
| `session/set_mode` | request | The session has `modes` and no config options. |
| `session/set_config_option` | request | The session has config options. |
| `session/prompt` | request | None. |
| `session/cancel` | notification | None. For a child session: the `capabilities.cancel` of the child is an object. |
| `$/cancel_request` | notification | A request of `lott` is pending. |
| `_session/steering` | request | `_meta.steering.supported` at the root of the `initialize` result is `true`. |

#### Scenario: Agent without session load
- **WHEN** the `initialize` result has no `loadSession` and the user opens a stored session
- **THEN** `lott` sends no `session/load` request

#### Scenario: Agent with session fork
- **WHEN** the `initialize` result has `"sessionCapabilities": {"fork": {}}` and the user runs `session.fork`
- **THEN** `lott` sends a `session/fork` request

#### Scenario: Agent with archive
- **WHEN** the `initialize` result has `"sessionCapabilities": {"archive": {}}` and the user archives a stored session
- **THEN** `lott` sends a `session/archive` request

#### Scenario: Agent with providers
- **WHEN** the `initialize` result has `"providers": {}` and the file has a provider
- **THEN** `lott` sends a `providers/set` request

### Requirement: Tolerant capability values
`lott` SHALL read a capability as present only when its value has the type that the method table names.
A value of a different type SHALL count as absent.
A value of `null` and a missing key SHALL count as absent.
A capability value that `lott` cannot read MUST NOT fail the handshake.

#### Scenario: Value of the wrong type
- **WHEN** the `initialize` result has `"loadSession": "yes"` and `"sessionCapabilities": {"list": true}`
- **THEN** the screen shows `Connected`
- **AND** `lott` sends no `session/load` request and no `session/list` request in this run

#### Scenario: Empty object is present
- **WHEN** the `initialize` result has `"sessionCapabilities": {"close": {}}` and the user closes a live session
- **THEN** `lott` sends a `session/close` request

### Requirement: Prompt content gates
`lott` SHALL send `text` and `resource_link` blocks in `session/prompt` to each agent.
`lott` MUST NOT send an `image` block unless `promptCapabilities.image` is `true`.
`lott` MUST NOT send an `audio` block unless `promptCapabilities.audio` is `true`.
`lott` MUST NOT send a `resource` block unless `promptCapabilities.embeddedContext` is `true`.
The capability `prompt-attachments` owns what `lott` does with content that it cannot send.

#### Scenario: Agent without embedded context
- **WHEN** the `initialize` result has no `promptCapabilities` and the user sends a prompt with a mentioned file
- **THEN** the `session/prompt` request has no block of the type `resource`

### Requirement: Session setup parameters
`lott` SHALL send the key `mcpServers` in `session/new`, `session/load`, `session/resume` and `session/fork`. The value SHALL be the servers that `mcp-servers` allows, and `[]` with none.
`cwd` SHALL be an absolute path.
`lott` SHALL send `additionalDirectories` only when the agent has `sessionCapabilities.additionalDirectories` and the session has one or more additional directories.
`lott` MUST NOT send `systemPrompt`, `configOptions` or `_meta` in these requests.

#### Scenario: New session
- **WHEN** `lott` runs in `/work/app` with no additional directory and makes a session
- **THEN** the `params` of `session/new` are `{"cwd":"/work/app","mcpServers":[]}`

#### Scenario: Additional directory with the capability
- **WHEN** the agent has `"sessionCapabilities": {"additionalDirectories": {}}` and the run has the additional directory `/work/lib`
- **THEN** the `params` of `session/new` have `"additionalDirectories": ["/work/lib"]`

#### Scenario: Additional directory without the capability
- **WHEN** the agent has no `sessionCapabilities.additionalDirectories` and the run has the additional directory `/work/lib`
- **THEN** the `params` of `session/new` have no key `additionalDirectories`

#### Scenario: Resume sends the server list
- **WHEN** `lott` sends `session/resume` for the session `s1`
- **THEN** the `params` have `"mcpServers": []`

### Requirement: Session setup result
A setup result is the result of `session/new`, `session/load`, `session/resume` or `session/fork`.
A `configOptions` list with one or more options SHALL replace the config option list of the session.
`lott` SHALL then ignore `modes`.
While the session has `modes` and no option from the agent, it SHALL have the mode option of `Mode option from modes`.
A result of `null` SHALL count as a result with no field.
A `session/new` or `session/fork` result with no `sessionId` SHALL fail as an error does.

#### Scenario: Result with config options and modes
- **WHEN** the `session/new` result has `configOptions` with the option `model` and has `modes` with `default` and `plan`
- **THEN** the session has one config option with the ID `model`
- **AND** the session has no option from `modes`

#### Scenario: Result with no field
- **WHEN** the agent answers `session/load` with `"result": null`
- **THEN** the session is live
- **AND** the session has no config option

### Requirement: Mode option from modes
The mode option SHALL have the ID `mode`, the name `Mode` and the category `mode`.
It SHALL have one value for each entry of `availableModes`, in the same order.
Each value SHALL have the `id`, the `name` and the `description` of its entry.
Its current value SHALL be `currentModeId`.
`current_mode_update` SHALL set its current value to `currentModeId`.
When the session has config options from the agent, `current_mode_update` SHALL have no effect.

#### Scenario: Result with modes only
- **WHEN** the `session/new` result has no `configOptions` and has `modes` with `currentModeId` `default` and the modes `default` and `plan`
- **THEN** the session has one config option with the ID `mode` and the category `mode`
- **AND** its values are `default` and `plan`, and its current value is `default`

#### Scenario: Agent changes the mode
- **WHEN** that session gets `current_mode_update` with `"currentModeId": "plan"`
- **THEN** the current value of the mode option is `plan`

#### Scenario: Mode update with config options
- **WHEN** a session has the config option `mode` from the agent with the value `default`, and gets `current_mode_update` with `plan`
- **THEN** the current value of that option is `default`

### Requirement: Config option list
`config_option_update` SHALL replace the config option list of the session with `configOptions`.
Each option SHALL have `id`, `name`, `type` and `currentValue`, and the optional `description` and `category`.
The `options` of a `select` option SHALL be a list of values or a list of groups.
Each group SHALL have `group`, `name` and `options`.
Each value SHALL have `value`, `name` and the optional `description`.
`lott` SHALL keep the order of the agent.

#### Scenario: Update replaces the list
- **WHEN** a session has the options `model` and `effort`, and gets `config_option_update` with only `model`
- **THEN** the session has one config option, with the ID `model`

#### Scenario: Grouped values
- **WHEN** the option `mode` has `options` with the group `sandbox` that holds the values `read-only` and `workspace-write`
- **THEN** the option has the two values in this order, in the group `sandbox`

### Requirement: Set a config option
For a `select` option, `lott` SHALL send `session/set_config_option` with `sessionId`, `configId` and `value`, and with no `type`.
For a `boolean` option, `lott` SHALL also send `type` with the value `boolean`.
For the mode option from `modes`, `lott` SHALL send `session/set_mode` with `sessionId` and `modeId`.
The `configOptions` of a success response SHALL replace the list of the session.
After a success response to `session/set_mode`, the mode option SHALL have the requested value.

#### Scenario: Select value
- **WHEN** the user sets the option `model` of the session `s1` to `opus`
- **THEN** the `params` of `session/set_config_option` are `{"sessionId":"s1","configId":"model","value":"opus"}`

#### Scenario: Boolean value
- **WHEN** the user sets the boolean option `fast` of the session `s1` to on
- **THEN** the `params` are `{"sessionId":"s1","configId":"fast","type":"boolean","value":true}`

#### Scenario: Mode from modes
- **WHEN** the session `s1` has the mode option from `modes` and the user selects `plan`
- **THEN** `lott` sends `session/set_mode` with `{"sessionId":"s1","modeId":"plan"}`
- **AND** `lott` sends no `session/set_config_option` request

### Requirement: Permission request from the agent
`session/request_permission` SHALL make one permission request of the session `sessionId` for the capability `permissions`.
`lott` SHALL apply `toolCall` to the tool call `toolCall.toolCallId` with the rules of `tool_call_update`.
The request SHALL hold that tool call and the options, in the order of the agent.
Each option SHALL have `optionId`, `name` and `kind`.
A request with an empty `options` list SHALL also go to the capability `permissions`.

#### Scenario: Request with two options
- **WHEN** the agent sends `session/request_permission` for the tool call `call_1` with the title `Edit main.rs` and the options `Yes` and `No`
- **THEN** the session has one permission request with the options `Yes` and `No` in this order
- **AND** the tool call `call_1` has the title `Edit main.rs`

#### Scenario: Request for a tool call that the session does not have
- **WHEN** the agent sends `session/request_permission` with `"toolCall": {"toolCallId": "call_9", "title": "Run ls"}` and the session has no tool call `call_9`
- **THEN** the timeline has the tool call `call_9` with the title `Run ls` and the status `pending`

### Requirement: Permission answer
`lott` SHALL answer each permission request exactly one time.
For the option that the user selects, the result SHALL be `{"outcome":{"outcome":"selected","optionId":"<optionId>"}}`.
For a cancelled request, the result SHALL be `{"outcome":{"outcome":"cancelled"}}`.
`lott` MUST NOT send `selected` for an option that the user did not select.

#### Scenario: User selects an option
- **WHEN** the request with the `id` 5 has the option `allow-once` and the user selects it
- **THEN** `lott` sends the response `{"jsonrpc":"2.0","id":5,"result":{"outcome":{"outcome":"selected","optionId":"allow-once"}}}`

#### Scenario: Cancelled request
- **WHEN** the request with the `id` 5 waits and the user interrupts the turn
- **THEN** `lott` sends the response `{"jsonrpc":"2.0","id":5,"result":{"outcome":{"outcome":"cancelled"}}}`
- **AND** `lott` sends no second response for the `id` 5

### Requirement: Question from the agent
`elicitation/create` SHALL make one question for the capability `elicitation`.
A request with `sessionId` SHALL belong to that session. A request with `requestId` and no `sessionId` SHALL belong to the connection.
The question SHALL hold `mode`, `message`, `toolCallId`, `requestedSchema`, `elicitationId` and `url`, as the request gives them.
`lott` SHALL keep the keys of `requestedSchema.properties` in the order of the JSON text.

#### Scenario: Form question keeps the field order
- **WHEN** the agent sends `elicitation/create` with `"mode": "form"`, `"sessionId": "s1"` and the properties `zeta` and then `alpha`
- **THEN** the session `s1` has one question with the fields `zeta` and `alpha` in this order

#### Scenario: Question of the connection
- **WHEN** the agent sends `elicitation/create` with `"mode": "url"`, `"requestId": 3`, an `elicitationId` and a `url`, and with no `sessionId`
- **THEN** `lott` has one question that belongs to no session

### Requirement: Question answer
`lott` SHALL answer each question exactly one time.
The result SHALL be `{"action":"accept","content":{…}}` for a form that the user sends.
The result SHALL be `{"action":"accept"}` for a URL that the user accepts.
The result SHALL be `{"action":"decline"}` or `{"action":"cancel"}` in the other cases.
`elicitation/complete` SHALL mark the URL question with that `elicitationId` as complete.
`lott` SHALL ignore it for an `elicitationId` that it does not know.

#### Scenario: Form answer
- **WHEN** the question with the `id` 8 has the field `name` and the user sends the form with `Ada`
- **THEN** `lott` sends the result `{"action":"accept","content":{"name":"Ada"}}` for the `id` 8

#### Scenario: Completion for an unknown ID
- **WHEN** the agent sends `elicitation/complete` with `"elicitationId": "none"` and no such question exists
- **THEN** no state of `lott` changes

### Requirement: Methods that lott does not serve
`lott` SHALL answer `fs/read_text_file`, `fs/write_text_file` and each method that starts with `terminal/` with the JSON-RPC error `-32601`.
`lott` SHALL answer each other request whose method this capability does not name with the error `-32601`. This includes a method that starts with `_`.
`lott` SHALL send these answers at once, with no user action.
Each request of the agent SHALL get exactly one response.

#### Scenario: File read request
- **WHEN** the agent sends the request `fs/read_text_file` with the `id` 7
- **THEN** `lott` answers the `id` 7 with the error code `-32601`

#### Scenario: Extension request
- **WHEN** the agent sends the request `_cursor/ask_question` with the `id` 12 during a turn
- **THEN** `lott` answers the `id` 12 with the error code `-32601`
- **AND** the turn continues

### Requirement: Malformed request from the agent
When `lott` cannot read the `params` of `session/request_permission` or `elicitation/create`, it SHALL answer with the error `-32602`.
The cases of the scenario `Malformed request table` are such requests.
`lott` SHALL show no dialog and no form for such a request.

#### Scenario: Malformed request table
- **WHEN** the agent sends a request with a fault of this table
- **THEN** `lott` answers with the error code `-32602`

| Method | Fault |
| --- | --- |
| `session/request_permission` | `sessionId` is missing or is not a string. |
| `session/request_permission` | Version 1: `toolCall` or `toolCall.toolCallId` is missing. |
| `session/request_permission` | Version 2: `title` is missing. |
| `session/request_permission` | `options` is missing or is not a list. |
| `elicitation/create` | `mode` or `message` is missing. |
| `elicitation/create` | `mode` is not `form` and not `url`. |
| `elicitation/create` | `mode` is `form` and `requestedSchema` is missing. |
| `elicitation/create` | `mode` is `url` and `elicitationId` or `url` is missing. |
| `elicitation/create` | `sessionId` and `requestId` are missing. |

#### Scenario: Question with an unknown mode
- **WHEN** the agent sends `elicitation/create` with the `id` 9 and `"mode": "voice"`
- **THEN** `lott` answers the `id` 9 with the error code `-32602`
- **AND** no form opens

### Requirement: Request for an unknown session
A request of the agent can name a `sessionId` that `lott` does not know: no live session and no announced child session.
`lott` SHALL answer such a request with the error `-32002`.
The `data` of the error SHALL be `{"sessionId":"<sessionId>"}`.

#### Scenario: Permission request for an unknown session
- **WHEN** the agent sends `session/request_permission` with the `id` 6 and `"sessionId": "ghost"`, and no session `ghost` exists
- **THEN** `lott` answers the `id` 6 with the error code `-32002` and `"data": {"sessionId": "ghost"}`
- **AND** no dialog opens

### Requirement: Request that the agent withdraws
The notification `$/cancel_request` from the agent SHALL withdraw the pending request whose `id` is `requestId`.
`lott` SHALL close the dialog or the form of that request.
`lott` SHALL answer a permission request with the outcome `cancelled` and a question with the action `cancel`.
`lott` SHALL ignore `$/cancel_request` for an `id` that is not pending, and SHALL write it to the protocol log.

#### Scenario: Agent withdraws a permission request
- **WHEN** the permission request with the `id` 5 waits and the agent sends `$/cancel_request` with `"requestId": 5`
- **THEN** the dialog closes
- **AND** `lott` sends the result `{"outcome":{"outcome":"cancelled"}}` for the `id` 5

#### Scenario: Late withdrawal
- **WHEN** `lott` answered the request with the `id` 5 and the agent then sends `$/cancel_request` with `"requestId": 5`
- **THEN** `lott` sends no message
- **AND** the protocol log has the notification with a mark

### Requirement: Unknown notifications
`lott` SHALL ignore each notification whose method is not `session/update`, `elicitation/complete` or `$/cancel_request`.
This includes a method that starts with `_` and a method that starts with `$/`.
`lott` SHALL send no response to a notification.
`lott` SHALL write each ignored notification to the protocol log.

#### Scenario: Extension notification
- **WHEN** the agent sends the notification `_kiro.dev/compaction/status`
- **THEN** `lott` sends no message
- **AND** the protocol log has the notification with a mark

### Requirement: Session updates
`lott` SHALL map each `session/update` notification to the model effect of the session update table.
The discriminator is `update.sessionUpdate`. The session is `sessionId`.
`lott` SHALL apply the updates of a session in the order of arrival.
`lott` SHALL apply updates also while no `session/prompt` request is pending.

#### Scenario: Session update table
- **WHEN** the agent sends `session/update` with a `sessionUpdate` value of this table for a live session
- **THEN** the model has the effect of that row

| `sessionUpdate` | Model effect |
| --- | --- |
| `user_message_chunk` | Append one content block to a user message. |
| `agent_message_chunk` | Append one content block to an agent message. |
| `agent_thought_chunk` | Append one content block to a thought. |
| `tool_call` | Make the tool call `toolCallId`, or replace the given fields of it. |
| `tool_call_update` | Change the given fields of the tool call `toolCallId`, or make it. |
| `plan` | Replace the plan with the ID `default`. |
| `plan_update` | Replace the plan `plan.planId`. |
| `plan_removed` | Remove the plan `planId`. |
| `available_commands_update` | Replace the agent command list. |
| `current_mode_update` | Set the current value of the mode option from `modes`. |
| `config_option_update` | Replace the config option list. |
| `session_info_update` | Change the title and the time of the last activity. |
| `usage_update` | Set the context use, and the cost when the update gives one. |
| `notice` | Add one Notice item. |
| `compaction_update` | Make or change the Compaction item `compactionId`. |
| `compaction_summary_chunk` | Append one content block to the summary of the Compaction item `compactionId`. |
| `subagent_update` | Make or change the child session `update.sessionId` and its Subagent item. |
| `session_message` | Make or change the Session message item `messageId`. |
| `session_message_chunk` | Append one content block to the Session message item `messageId`. |
| `prompt_suggestions_update` | Replace the prompt suggestions. |
| `cursor_update` | Make or change the cursor `cursorId`, by `session-cursors`. |
| Any other value | No effect. The protocol log has the message with a mark. |

#### Scenario: Update after the turn
- **WHEN** no `session/prompt` request is pending and the agent sends `available_commands_update` with the command `web`
- **THEN** the session has the agent command `web`

#### Scenario: Cursor update
- **WHEN** the agent sends `cursor_update` with `"cursorId": "c1"` and an anchor for a live session
- **THEN** the session has the cursor `c1`

### Requirement: Message chunks
A chunk SHALL carry its kind, one content block from `content`, and the `messageId` when the agent gives one.
The kind SHALL be user message, agent message or thought.
A `messageId` of `null` SHALL count as absent.
The capability `transcript` owns how chunks become items.

#### Scenario: Chunk with a message ID
- **WHEN** the agent sends `agent_message_chunk` with `"messageId": "m1"` and a `text` block `Hello`
- **THEN** the model gets one chunk of the kind agent message, with the ID `m1` and the text `Hello`

#### Scenario: Chunk without a message ID
- **WHEN** the agent sends `agent_thought_chunk` with `"messageId": null` and a `text` block `Hm`
- **THEN** the model gets one chunk of the kind thought, with no ID

### Requirement: Tool call creation
`tool_call` for a `toolCallId` that the session does not have SHALL make a tool call item.
A field that the agent does not give SHALL have this value: `kind` `other`, `status` `pending`, an empty `content` list, an empty `locations` list.
With no `title`, the title SHALL be `name`. With no `name`, it SHALL be `Tool call`.
`tool_call` for a `toolCallId` that the session has SHALL replace the fields that it gives and keep the other fields.

#### Scenario: Tool call with only an ID and a title
- **WHEN** the agent sends `tool_call` with `"toolCallId": "call_1"` and `"title": "Terminal"`
- **THEN** the timeline has the tool call `call_1` with the title `Terminal`, the kind `other` and the status `pending`

#### Scenario: Second tool call message for the same ID
- **WHEN** the tool call `call_1` has the title `Terminal` and the status `in_progress`
- **AND** the agent sends `tool_call` for `call_1` with `"title": "ls -la"`
- **THEN** the timeline has one tool call `call_1` with the title `ls -la` and the status `in_progress`

### Requirement: Tool call update for an unknown ID
`tool_call_update` for a `toolCallId` that the session does not have SHALL make the tool call.
The title SHALL be `title`. With no `title`, it SHALL be `name`. With no `name`, it SHALL be `Tool call`.
The kind SHALL be `kind`, or `other` with no `kind`.
The status SHALL be `status`, or `pending` with no `status`.

#### Scenario: Update before the tool call
- **WHEN** the session has no tool call `call_7` and the agent sends `tool_call_update` with `"toolCallId": "call_7"` and `"status": "completed"`
- **THEN** the timeline has the tool call `call_7` with the title `Tool call`, the kind `other` and the status `completed`

#### Scenario: Update with a name and no title
- **WHEN** the session has no tool call `call_8` and the agent sends `tool_call_update` with `"toolCallId": "call_8"` and `"name": "read_file"`
- **THEN** the tool call `call_8` has the title `read_file` and the status `pending`

### Requirement: Tool call field merge
For `tool_call_update`, a field that is absent or `null` SHALL keep the stored value.
A field with a value SHALL replace the stored value.
`content` and `locations` SHALL replace the full stored list. An empty list SHALL empty the stored list.
These rules apply to `title`, `name`, `kind`, `status`, `content`, `locations`, `rawInput` and `rawOutput`.
An update MUST NOT change the place of the tool call in the timeline.

#### Scenario: Null keeps the value
- **WHEN** the tool call `call_1` has the title `Edit` and the agent sends `tool_call_update` with `"title": null` and `"status": "in_progress"`
- **THEN** the tool call has the title `Edit` and the status `in_progress`

#### Scenario: Content list replaces the list
- **WHEN** the tool call `call_1` has two content items and the agent sends `tool_call_update` with one content item
- **THEN** the tool call has one content item

#### Scenario: Empty list empties the list
- **WHEN** the tool call `call_1` has two locations and the agent sends `tool_call_update` with `"locations": []`
- **THEN** the tool call has no location

### Requirement: Tool call content items
`lott` SHALL map each `content` item of a tool call by its `type`, as the tool content table shows.
A `diff` item with an `oldText` that is absent or `null` SHALL be the change `add`. With an `oldText`, it SHALL be the change `modify`.
An item with a `type` that the table does not name SHALL stay in the list.
It SHALL be an unsupported content item with that type name.

#### Scenario: Tool content table
- **WHEN** a tool call has a content item with a `type` of this table
- **THEN** the tool call holds the model item of that row

| `type` | Model item |
| --- | --- |
| `content` | The content block of the field `content`. |
| `diff` | A diff with one file change for `path`, the old text `oldText` and the new text `newText`. |
| `terminal` | A reference to the display terminal `terminalId`. |
| `session` | A reference to the session `sessionId`. |
| Any other value | An unsupported content item that keeps the type name. |

#### Scenario: Diff for a new file
- **WHEN** a tool call has the item `{"type":"diff","path":"/work/a.txt","oldText":null,"newText":"hi\n"}`
- **THEN** the tool call holds a diff with the change `add` for `/work/a.txt`

### Requirement: Tool call locations
Each item of `locations` SHALL be one location with `path` and the optional `line`.
A `line` of 0 SHALL count as absent.

#### Scenario: Location with line zero
- **WHEN** a tool call has the location `{"path":"/work/a.rs","line":0}`
- **THEN** the tool call has one location with the path `/work/a.rs` and no line

### Requirement: Plan without an ID
The update `plan` SHALL replace the plan with the fixed ID `default` of the session.
The plan SHALL have the type `items`, with one entry for each item of `entries`.
Each entry SHALL have `content`, `priority` and `status`.
An empty `entries` list SHALL make a plan with no entry.

#### Scenario: Plan replaces the plan
- **WHEN** the plan `default` has three entries and the agent sends `plan` with two entries
- **THEN** the plan `default` has those two entries

#### Scenario: Plan next to a named plan
- **WHEN** the session has the plan `p1` from `plan_update` and the agent sends `plan` with one entry
- **THEN** the session has the plans `p1` and `default`

### Requirement: Plans with an ID
`plan_update` SHALL replace the plan `plan.planId` of the session as a whole, also when its `type` changes.
A `type` of `items` SHALL give entries from `entries`. A `type` of `markdown` SHALL give the Markdown text `content` and the optional `path`.
A plan with a different `type` SHALL stay as a plan of an unknown type that keeps the type name.
`plan_removed` SHALL remove the plan `planId`. `lott` SHALL ignore `plan_removed` for a plan that the session does not have.

#### Scenario: Markdown plan replaces an items plan
- **WHEN** the plan `p1` has the type `items` and the agent sends `plan_update` with `"type": "markdown"`, `"planId": "p1"` and `"content": "# Steps"`
- **THEN** the plan `p1` has the type `markdown` and the text `# Steps`

#### Scenario: Removal of an unknown plan
- **WHEN** the session has no plan `p9` and the agent sends `plan_removed` with `"planId": "p9"`
- **THEN** the plans of the session do not change

### Requirement: Agent command update
`available_commands_update` SHALL replace the agent command list of the session with `availableCommands`.
Each command SHALL have `name` and `description`, and the hint `input.hint` when the agent gives one.
An `input` that `lott` cannot read SHALL count as absent.

#### Scenario: Command with a hint
- **WHEN** the agent sends `available_commands_update` with `{"name":"web","description":"Search","input":{"hint":"query"}}`
- **THEN** the session has the agent command `web` with the hint `query`

#### Scenario: Command with a malformed input
- **WHEN** the agent sends the command `web` with `"input": 5`
- **THEN** the session has the agent command `web` with no hint

### Requirement: Session information update
In `session_info_update`, an absent `title` SHALL keep the title of the session.
A `title` of `null` SHALL clear the title. A string SHALL replace the title.
`updatedAt` SHALL change the time of the last activity with the same three states.

#### Scenario: Three states of the title
- **WHEN** the session has the title `Port race` and gets `session_info_update` with a state of this table
- **THEN** the title is the value of that row

| `title` in the update | Title of the session |
| --- | --- |
| Absent | `Port race` |
| `null` | No title |
| `"Fix the port race"` | `Fix the port race` |

### Requirement: Usage update
`usage_update` SHALL set the context use of the session to `used` tokens of `size` tokens.
A `cost` with `amount` and `currency` SHALL replace the cost of the session.
An absent `cost`, a `cost` of `null` and a `cost` that `lott` cannot read SHALL keep the last cost.

#### Scenario: Update without a cost
- **WHEN** the session has the cost 0.42 `USD` and gets `usage_update` with `"used": 5000`, `"size": 200000` and no `cost`
- **THEN** the context use is 5000 of 200000 tokens
- **AND** the cost is 0.42 `USD`

#### Scenario: Update with a cost
- **WHEN** the session gets `usage_update` with `"cost": {"amount": 0.5, "currency": "USD"}`
- **THEN** the cost is 0.5 `USD`

### Requirement: Notice update
`notice` SHALL add one Notice item with `severity`, `title` and the optional `description` to the timeline of the session.
A `severity` that is not `info`, `warning` or `error` SHALL stay as text.
A `notice` with no `title` or an empty `title` is a malformed update.

#### Scenario: Warning notice
- **WHEN** the agent sends `notice` with `"severity": "warning"`, `"title": "Rate limit"` and `"description": "Slow down"`
- **THEN** the timeline has one Notice item with the severity `warning`, the title `Rate limit` and the description `Slow down`

### Requirement: Compaction updates
`compaction_update` SHALL make or change the Compaction item `compactionId`. A new item SHALL have the status `in_progress`.
`status` SHALL replace the status. An unknown status SHALL stay as text.
A `summary` list SHALL replace the summary. A `summary` of `null` or `[]` SHALL clear it. An absent `summary` SHALL keep it.
`error` SHALL have the same three states.
`compaction_summary_chunk` SHALL append one block to the summary, and SHALL make the item when the session does not have it.

#### Scenario: Chunk before the update
- **WHEN** the session has no compaction `c1` and the agent sends `compaction_summary_chunk` with `"compactionId": "c1"` and the text `Summary`
- **THEN** the timeline has the Compaction item `c1` with the status `in_progress` and the summary `Summary`

#### Scenario: Summary replaces the chunks
- **WHEN** the compaction `c1` has the summary `Summary`
- **AND** the agent sends `compaction_update` with `"status": "completed"` and a summary with the text `Done`
- **THEN** the Compaction item `c1` has the status `completed` and the summary `Done`

### Requirement: Subagent update
`subagent_update` on a session SHALL announce or change the child session `update.sessionId`. The session of the notification is the parent.
The first update SHALL make the child session and one Subagent item in the timeline of the parent.
For `title`, `description`, `capabilities`, `state`, `cwd` and `additionalDirectories`: an absent field SHALL keep the value, `null` SHALL clear it, and a value SHALL replace it.
The capability `subagents` owns the display.

#### Scenario: First announcement
- **WHEN** the agent sends `subagent_update` on the session `s1` with `"sessionId": "c1"` and `"title": "Tests"`
- **THEN** `lott` has the child session `c1` with the parent `s1` and the title `Tests`
- **AND** the timeline of `s1` has one Subagent item for `c1`

#### Scenario: Capabilities are replaced as a whole
- **WHEN** the child `c1` has `"capabilities": {"cancel": {}}` and the agent sends `subagent_update` with `"capabilities": {}`
- **THEN** `lott` cannot cancel the child `c1`

### Requirement: Activity of a child session
The `state` of a `subagent_update` SHALL give the activity of the child session, as the child state table shows.
A `state` of `null` SHALL give the activity `unknown`.
A child session with no `state` yet SHALL have the activity `unknown`.
The `stopReason` and the `error` of an `idle` state SHALL be the stop reason of the child.

#### Scenario: Child state table
- **WHEN** a `subagent_update` has a `state.state` of this table
- **THEN** the child session has the activity of that row

| `state.state` | Activity |
| --- | --- |
| `running` | `running` |
| `idle` | `idle` |
| `requires_action` | `requires action` |
| `unknown` | `unknown` |
| Any other text | `busy` |

#### Scenario: Cancelled child
- **WHEN** the agent sends `subagent_update` for `c1` with `"state": {"state": "idle", "stopReason": "cancelled"}`
- **THEN** the child `c1` is `idle` with the stop reason `cancelled`

### Requirement: Session messages
`session_message` SHALL make or change the Session message item `messageId` in the timeline of the session `sessionId`.
For `senderSessionId`, `recipientSessionId`, `senderMessageId`, `recipientMessageId` and `content`: an absent field SHALL keep the value, `null` SHALL clear it, and a value SHALL replace it.
`session_message_chunk` SHALL append one block to the content, and SHALL make the item when the session does not have it.
`lott` MUST NOT send a prompt because a session message arrives.

#### Scenario: Chunk and then the message
- **WHEN** the agent sends `session_message_chunk` with `"messageId": "sm1"` and the text `Run the tests`, and then `session_message` with `"messageId": "sm1"` and `"recipientSessionId": "c1"`
- **THEN** the timeline has one Session message item `sm1` with the text `Run the tests` and the recipient `c1`
- **AND** `lott` sends no `session/prompt` request

### Requirement: Prompt suggestions update
`prompt_suggestions_update` SHALL replace the prompt suggestions of the session with `suggestions`, in the order of the agent.
Each suggestion SHALL hold the content blocks of `prompt`.
`lott` SHALL drop a suggestion that has no block, or a block that is not `text` or `resource_link`.
An empty list SHALL leave the session with no suggestion.

#### Scenario: New list replaces the old list
- **WHEN** the session has the suggestion `Run the tests` and the agent sends `prompt_suggestions_update` with `"suggestions": []`
- **THEN** the session has no suggestion

#### Scenario: Suggestion with an image block
- **WHEN** the agent sends two suggestions and the first one has an `image` block
- **THEN** the session has only the second suggestion

### Requirement: Unknown and malformed updates
`lott` SHALL ignore a `session/update` with a `sessionUpdate` value that the session update table does not name.
`lott` SHALL ignore a `session/update` of a known kind that lacks a required field. Such an update is a malformed update.
In each case, `lott` SHALL write the message to the protocol log and SHALL show no error.
The connection SHALL stay open.

#### Scenario: Unknown update
- **WHEN** the agent sends `session/update` with `"sessionUpdate": "_vendor_update"` and then an `agent_message_chunk` with the text `Hi`
- **THEN** the timeline has an agent message with the text `Hi`
- **AND** the timeline has no item and no note for the first update

#### Scenario: Tool call without an ID
- **WHEN** the agent sends `tool_call` with no `toolCallId`
- **THEN** the timeline does not change
- **AND** the protocol log has the message with a mark

### Requirement: Update for an unknown session
A `session/update` can name a `sessionId` that `lott` does not know.
A known `sessionId` is a live session, a session that `lott` loads, or an announced child session.
`lott` SHALL ignore an update for each other `sessionId` and SHALL write the message to the protocol log.

#### Scenario: Update for a session that lott does not have
- **WHEN** the agent sends an `agent_message_chunk` with `"sessionId": "ghost"` and no session `ghost` exists
- **THEN** no timeline changes
- **AND** the protocol log has the message with a mark

### Requirement: Child session routing
After `subagent_update` announces a child session, `lott` SHALL apply each `session/update` for its `sessionId` to that child session.
A request of the agent with that `sessionId` SHALL belong to the child session. `lott` SHALL answer it.
IDs of tool calls and messages SHALL be separate for each session.
The capability `subagents` owns the display.

#### Scenario: Update for a child
- **WHEN** the child `c1` of the session `s1` is announced and the agent sends `tool_call` with `"sessionId": "c1"` and `"toolCallId": "call_1"`
- **THEN** the timeline of `c1` has the tool call `call_1`
- **AND** the timeline of `s1` has no tool call `call_1`

#### Scenario: Permission request of a child
- **WHEN** the agent sends `session/request_permission` with `"sessionId": "c1"`
- **THEN** the child session `c1` has one permission request

### Requirement: Unknown content block
A content block SHALL have one of the types `text`, `image`, `audio`, `resource_link` and `resource`.
A block with a different `type` SHALL become an unsupported content block that keeps the type name.
A block of a known type that lacks a required field is malformed.

#### Scenario: Block of an unknown type
- **WHEN** the agent sends `agent_message_chunk` with the block `{"type":"video","data":"AAAA"}`
- **THEN** the model gets one chunk with an unsupported content block of the type `video`
- **AND** the connection stays open

### Requirement: Unknown values
`lott` SHALL handle a value that ACP version 1 does not define as the unknown value table shows.
An unknown value MUST NOT end the connection and MUST NOT show as an error.
`lott` SHALL ignore each field that it does not know.

#### Scenario: Unknown value table
- **WHEN** the agent sends a field of this table with a value that ACP version 1 does not define
- **THEN** `lott` has the effect of that row

| Field | Effect |
| --- | --- |
| `stopReason` of a `session/prompt` result | The stop reason is the value as text. |
| `kind` of a permission option | The option stays in the list. Its kind is unknown. |
| `kind` of a tool call | The kind is `other`. |
| `status` in `tool_call` for a new tool call | The status is `pending`. |
| `status` in a later tool call message | The status does not change. |
| `type` of a config option | `lott` drops that option and keeps the other options. |
| `category` of a config option | The category is the value as text. |
| `priority` or `status` of a plan entry | The entry stays. That field is unknown. |
| `type` of an auth method | The method is an agent method. |

#### Scenario: Unknown stop reason
- **WHEN** the agent answers `session/prompt` with `"stopReason": "paused_for_review"`
- **THEN** the turn ends with the stop reason `paused_for_review`

#### Scenario: Unknown tool status
- **WHEN** the tool call `call_1` has the status `in_progress` and the agent sends `tool_call_update` with `"status": "waiting"`
- **THEN** the tool call `call_1` has the status `in_progress`

#### Scenario: Unknown field
- **WHEN** the agent sends `tool_call` with `"toolCallId": "call_1"`, `"title": "Run"` and `"futureField": 1`
- **THEN** the timeline has the tool call `call_1` with the title `Run`

### Requirement: Malformed list item
When one item of a list in a message from the agent is malformed, `lott` SHALL drop that item.
`lott` SHALL keep the other items in their order and SHALL apply the message.
An item is malformed when it lacks a required field or when a required field has the wrong type.
`lott` SHALL write the message to the protocol log with a mark.

#### Scenario: Permission option without an ID
- **WHEN** a permission request has the options `{"name":"Bad","kind":"allow_once"}` and `{"optionId":"no","name":"No","kind":"reject_once"}`
- **THEN** the permission request has one option, with the name `No`

#### Scenario: Plan entry without content
- **WHEN** the agent sends `plan` with three entries and the second entry has no `content`
- **THEN** the plan `default` has the first and the third entry in this order

### Requirement: Turn start and end
A turn of a session SHALL start when `lott` sends `session/prompt` for it.
The turn SHALL end when the response to that request arrives.
A success response SHALL end the turn with the `stopReason` of the result.
A success response with no `stopReason` SHALL end the turn with a stop reason that is not reported.
`lott` MUST NOT send `session/prompt` for a session while a `session/prompt` request of that session is pending.

#### Scenario: Turn that ends
- **WHEN** `lott` sends `session/prompt` and the agent answers with `"stopReason": "end_turn"`
- **THEN** the session is `running` from the request to the response
- **AND** the turn ends with the stop reason `end_turn`

#### Scenario: Second prompt in a busy session
- **WHEN** a `session/prompt` request of the session is pending and the user sends a second prompt
- **THEN** `lott` sends no second `session/prompt` request before the response arrives

### Requirement: Turn error
A JSON-RPC error response to `session/prompt` SHALL end the turn with the stop reason `error` and the error object.
When the error code is `-32000`, `lott` SHALL also report a login need to the capability `authentication`.

#### Scenario: Error response
- **WHEN** the agent answers `session/prompt` with the error code `-32603` and the message `model overloaded`
- **THEN** the turn ends with the stop reason `error`, the code `-32603` and the message `model overloaded`
- **AND** the session is `idle`

#### Scenario: Authentication error
- **WHEN** the agent answers `session/prompt` with the error code `-32000`
- **THEN** the turn ends with the stop reason `error`
- **AND** the login view opens

### Requirement: End-turn token use
A `session/prompt` result can have `usage` with `inputTokens`, `outputTokens` and `totalTokens`.
`lott` SHALL keep these three counts as the token use of the turn.
`lott` SHALL also keep `thoughtTokens`, `cachedReadTokens` and `cachedWriteTokens` when the result gives them.
With no `usage`, the token use of the turn SHALL be not reported.
The same applies to a `usage` that lacks one of the three counts.

#### Scenario: Result with usage
- **WHEN** the result has `"usage": {"inputTokens": 1200, "outputTokens": 300, "totalTokens": 1500}`
- **THEN** the turn has the token use 1200 in, 300 out and 1500 in total
- **AND** the thought tokens of the turn are not reported

#### Scenario: Result without usage
- **WHEN** the result has only `"stopReason": "end_turn"`
- **THEN** the token use of the turn is not reported

### Requirement: Activity of a session
A session with no pending `session/prompt` request and no waiting request SHALL be `idle`.
A session with a pending `session/prompt` request and no waiting request SHALL be `running`.
A session SHALL be `requires action` while one of its permission requests or questions waits for the user.
Only a child session can be `unknown` or `busy`. Each other session MUST NOT have these two activities.

#### Scenario: Permission request during a turn
- **WHEN** a `session/prompt` request is pending and the agent sends `session/request_permission`
- **THEN** the session is `requires action`
- **AND** the session is `running` again after `lott` answers the request

### Requirement: Interrupt of a turn
To interrupt a turn, `lott` SHALL send the notification `session/cancel` with the `sessionId`.
Then `lott` SHALL at once answer each pending permission request of that session with `cancelled`.
`lott` SHALL also answer each pending question of that session with the action `cancel`.
`lott` MUST NOT wait for `$/cancel_request` to do so.
`lott` SHALL continue to apply the updates of the session until the `session/prompt` response arrives.

#### Scenario: Interrupt with a waiting request
- **WHEN** the permission request with the `id` 5 of the session `s1` waits and the user interrupts the turn
- **THEN** `lott` sends `session/cancel` with `"sessionId": "s1"`
- **AND** `lott` then sends the outcome `cancelled` for the `id` 5

#### Scenario: Update after the interrupt
- **WHEN** `lott` sent `session/cancel` and the agent sends `tool_call_update` with `"status": "failed"` before the `session/prompt` response
- **THEN** the tool call has the status `failed`

#### Scenario: Response to an interrupted turn
- **WHEN** the agent answers the `session/prompt` request with `"stopReason": "cancelled"`
- **THEN** the turn ends with the stop reason `cancelled`

### Requirement: Requests of a child session after an interrupt
An interrupt of a session MUST NOT answer the pending requests of its child sessions.
A child session can report `idle` with the stop reason `cancelled`.
`lott` SHALL then answer each pending permission request of that child with `cancelled`.
`lott` SHALL answer each pending question of that child with the action `cancel`.

#### Scenario: Child request stays after the interrupt of the parent
- **WHEN** the child `c1` of `s1` has the pending permission request with the `id` 9
- **AND** the user interrupts the turn of `s1`
- **THEN** `lott` sends no response for the `id` 9

#### Scenario: Child reports the cancel
- **WHEN** the agent then sends `subagent_update` for `c1` with `"state": {"state": "idle", "stopReason": "cancelled"}`
- **THEN** `lott` sends the outcome `cancelled` for the `id` 9

### Requirement: Waiting requests at the end
When the `session/prompt` response of a session arrives, requests of that session can still wait for the user.
`lott` SHALL answer each such permission request with `cancelled` and each such question with the action `cancel`.
Before `lott` closes a live session, it SHALL answer the waiting requests of that session in the same way.
This also applies to the waiting requests of its child sessions.

#### Scenario: Turn ends with a waiting request
- **WHEN** the permission request with the `id` 5 waits and the agent answers `session/prompt` with `"stopReason": "end_turn"`
- **THEN** `lott` sends the outcome `cancelled` for the `id` 5
- **AND** the dialog closes

#### Scenario: Session closes with a waiting question
- **WHEN** the question with the `id` 8 of the session `s1` waits and the user closes `s1`
- **THEN** `lott` sends `{"action":"cancel"}` for the `id` 8 before it sends `session/close`

### Requirement: History of a loaded session
An update of a session that arrives after the `session/load` request and before its response SHALL be history.
The response SHALL end the history.
In the history, a `subagent_update` SHALL give a child session no activity and no permission to cancel.
After `session/resume`, each update SHALL be a current update.

#### Scenario: Updates before the load response
- **WHEN** `lott` sends `session/load` for `s1`, the agent sends a `user_message_chunk` and an `agent_message_chunk` for `s1`, and then the response
- **THEN** the timeline of `s1` has the two messages as history
- **AND** the history ends at the response

#### Scenario: Child in the history
- **WHEN** the agent sends `subagent_update` with `"capabilities": {"cancel": {}}` and `"state": {"state": "running"}` before the `session/load` response
- **THEN** the child session has the activity `unknown`
- **AND** `lott` cannot cancel the child session

### Requirement: Display terminal creation
`_meta.terminal_info` on a `tool_call` or a `tool_call_update` SHALL make the display terminal `terminal_id` of the session.
Its `cwd` SHALL be the working directory of the terminal.
A `terminal` content item SHALL make the display terminal `terminalId`. That terminal has no output.
A terminal that the session has SHALL NOT be made again.
The command of a display terminal is not reported in version 1.
`lott` SHALL send no `terminal/` method for a display terminal.

#### Scenario: Terminal from the tool call
- **WHEN** the agent sends `tool_call` with `"_meta": {"terminal_info": {"terminal_id": "t1", "cwd": "/work"}}`
- **THEN** the session has the display terminal `t1` with the working directory `/work` and no output

#### Scenario: Terminal content with an unknown ID
- **WHEN** a tool call has the content item `{"type":"terminal","terminalId":"t9"}` and the session has no terminal `t9`
- **THEN** the session has the display terminal `t9` with no output

### Requirement: Display terminal output and exit
`_meta.terminal_output` on a `tool_call` or a `tool_call_update` SHALL append the text `data` to the output of the terminal `terminal_id`.
`_meta.terminal_output_delta` SHALL have the same effect as `terminal_output`.
`_meta.terminal_exit` SHALL end the terminal with `exit_code` and `signal`. Each of the two can be `null`.
In one message, `lott` SHALL apply `terminal_info` first, then the content, then the output, then the exit.

#### Scenario: Output is appended
- **WHEN** the terminal `t1` has the output `a\n` and the agent sends `tool_call_update` with `"_meta": {"terminal_output": {"terminal_id": "t1", "data": "b\n"}}`
- **THEN** the terminal `t1` has the output `a\nb\n`

#### Scenario: Output and exit in one update
- **WHEN** one `tool_call_update` has `terminal_output` with the data `done\n` and `terminal_exit` with `"exit_code": 0` for `t1`
- **THEN** the output of `t1` ends with `done\n`
- **AND** the terminal `t1` is ended with the exit code 0

#### Scenario: Exit without a code
- **WHEN** the agent sends `terminal_exit` with `"exit_code": null` and `"signal": null` for `t1`
- **THEN** the terminal `t1` is ended, and its exit code and its signal are not reported

#### Scenario: Output delta key
- **WHEN** the agent sends `tool_call_update` with `"_meta": {"terminal_output_delta": {"terminal_id": "t1", "data": "x"}}`
- **THEN** the output of `t1` ends with `x`

### Requirement: Terminal data before the terminal
When `terminal_output` or `terminal_exit` names a terminal that the session does not have, `lott` SHALL hold that data.
When the terminal appears, `lott` SHALL apply the held data in the order of arrival.
`lott` SHALL drop the held data when the session ends.

#### Scenario: Output before the terminal
- **WHEN** the agent sends `terminal_output` with the data `early\n` for `t2`, and then `tool_call` with `terminal_info` for `t2`
- **THEN** the terminal `t2` has the output `early\n`

### Requirement: Steering request
With the steering gate, `lott` SHALL send a send-now prompt of a busy session with the request `_session/steering`.
The `params` SHALL have `sessionId`, `prompt` with the content blocks, and `_meta.steering.idleBehavior` with the value `promptRequired`.
`lott` MUST NOT send a second `_session/steering` request for a session while one is pending.

#### Scenario: Steering parameters
- **WHEN** the session `s1` is busy and the user runs `prompt.send_now` with the draft `Use port 8080`
- **THEN** `lott` sends `_session/steering` with these `params`

```json
{
  "sessionId": "s1",
  "prompt": [{ "type": "text", "text": "Use port 8080" }],
  "_meta": { "steering": { "idleBehavior": "promptRequired" } }
}
```

#### Scenario: Agent without the steering gate
- **WHEN** the `initialize` result has no root `_meta.steering` and the user runs `prompt.send_now` in a busy session
- **THEN** `lott` sends no `_session/steering` request

### Requirement: Steering outcomes
`lott` SHALL handle the response to `_session/steering` as the steering outcome table shows.
After an error `-32601`, `lott` SHALL treat the steering gate as absent for the rest of the connection.

#### Scenario: Steering outcome table
- **WHEN** the agent answers `_session/steering` with a response of this table
- **THEN** `lott` has the effect of that row

| Response | Effect |
| --- | --- |
| Result with `"outcome": "injected"` | The prompt is in the running turn. |
| Result with `"outcome": "startedNewTurn"` | The same as `injected`. |
| Result with `"outcome": "promptRequired"` | `lott` sends the same content blocks with `session/prompt`. |
| Result with `"outcome": "failed"` | The prompt returns to the front of the queue. The footer message is `The agent did not take the message`. |
| Result with a different `outcome`, or with none | The same as `failed`. |
| Error with the code `-32601` | `lott` interrupts the turn and then sends the prompt, as for an agent without steering. |
| Error with a different code | The same as `failed`. |

#### Scenario: Agent does not take the prompt
- **WHEN** the agent answers `_session/steering` with `{"outcome":"failed"}`
- **THEN** the prompt is the first prompt of the queue
- **AND** the footer shows `The agent did not take the message`

#### Scenario: Method not found
- **WHEN** the agent answers `_session/steering` with the error code `-32601`
- **THEN** `lott` sends `session/cancel`, and sends the prompt with `session/prompt` after the turn ends
- **AND** the next `prompt.send_now` in a busy session sends no `_session/steering` request

### Requirement: Prompt that steering does not take
For the outcome `promptRequired`, `lott` SHALL send the content blocks with `session/prompt`.
`lott` SHALL send it at once when no `session/prompt` request of the session is pending.
When such a request is pending, `lott` SHALL wait for its response first.
This prompt SHALL go before each prompt of the queue.
Until `lott` sends it, the `Sending` row of `prompt-turn` SHALL stay.

#### Scenario: Turn ended before the steering request
- **WHEN** the agent answers `session/prompt` with `end_turn` and then answers `_session/steering` with `{"outcome":"promptRequired","reason":"noRunningTurn"}`
- **THEN** `lott` sends `session/prompt` with the content blocks of the steering request

### Requirement: Auth methods
Each entry of `authMethods` SHALL be one auth method with `id`, `name` and the optional `description`.
An entry with `"type": "terminal"` SHALL be a terminal method with the list `args` and the JSON object `env`.
`env` SHALL map each name to its value.
Absent `args` and absent `env` SHALL be empty.
Each other entry SHALL be an agent method, unless the requirement `Legacy terminal auth` applies.
The capability `authentication` owns the login.

#### Scenario: Terminal method
- **WHEN** the result has the method `{"id":"login","name":"Log in","type":"terminal","args":["--login"],"env":{"NO_BROWSER":"1"}}`
- **THEN** `lott` has the terminal method `login` with the argument `--login` and the entry `NO_BROWSER`

#### Scenario: Method with no type
- **WHEN** the result has the method `{"id":"api-key","name":"API key"}`
- **THEN** `lott` has the agent method `api-key`

### Requirement: Legacy terminal auth
An entry of `authMethods` can have `_meta["terminal-auth"]` with a string `command`.
When its `type` is not `terminal`, that entry SHALL be a legacy terminal method.
The method SHALL run `command` with the `args` and the `env` of that `_meta` value. Absent `args` and absent `env` SHALL be empty.
`lott` SHALL NOT use `label`.
An entry with `"type": "terminal"` SHALL ignore `_meta["terminal-auth"]`.

#### Scenario: Legacy method
- **WHEN** the result has the method `{"id":"oc","name":"Login","_meta":{"terminal-auth":{"label":"Login","command":"opencode","args":["auth","login"]}}}`
- **THEN** `lott` has the legacy terminal method `oc` that runs `opencode auth login`

#### Scenario: Standard method with legacy data
- **WHEN** a method has `"type": "terminal"`, `"args": ["--login"]` and `_meta["terminal-auth"]` with the command `other`
- **THEN** `lott` has a terminal method with the argument `--login`
- **AND** the method does not run `other`

#### Scenario: Legacy data without a command
- **WHEN** a method has no `type` and has `"_meta": {"terminal-auth": {"label": "Login"}}`
- **THEN** `lott` has an agent method

### Requirement: Meta keys
`lott` SHALL read only the `_meta` keys of the meta key table, and SHALL ignore each other `_meta` key.
`lott` SHALL send only the `_meta` keys of that table.
A `_meta` value that `lott` cannot read SHALL count as absent, and `lott` SHALL apply the rest of the message.

#### Scenario: Meta key table
- **WHEN** `lott` reads or sends a message of this table
- **THEN** `lott` uses only the `_meta` keys of that row

| Message | Direction | Keys |
| --- | --- | --- |
| `initialize` request | send | `terminal_output` and `terminal-auth` in `clientCapabilities._meta` |
| `initialize` result | read | `steering.supported` in the root `_meta` |
| Entry of `authMethods` | read | `terminal-auth` |
| `tool_call` and `tool_call_update` | read | `terminal_info`, `terminal_output`, `terminal_output_delta`, `terminal_exit` |
| `_session/steering` request | send | `steering.idleBehavior` |
| Each other message | read and send | None |

#### Scenario: Private key of an agent
- **WHEN** the agent sends `tool_call_update` with `"status": "completed"` and `"_meta": {"claudeCode": {"toolName": "Bash"}}`
- **THEN** the tool call has the status `completed`
- **AND** no other state of `lott` changes

#### Scenario: Malformed terminal output
- **WHEN** the agent sends `tool_call_update` with `"status": "completed"` and `"_meta": {"terminal_output": "text"}`
- **THEN** the tool call has the status `completed`
- **AND** no terminal gets output

### Requirement: Cancel of a request of lott
To cancel one of its pending requests, `lott` SHALL send the notification `$/cancel_request`.
`requestId` SHALL be the `id` of that request.
The request SHALL stay pending until its response arrives.
An error response with the code `-32800` to such a request SHALL count as a cancelled request. `lott` MUST NOT show it as an error.

#### Scenario: User cancels a login request
- **WHEN** the `authenticate` request with the `id` 3 is pending and the user cancels it
- **THEN** `lott` sends `$/cancel_request` with `"requestId": 3`

#### Scenario: Agent confirms the cancel
- **WHEN** the agent then answers the `id` 3 with the error code `-32800`
- **THEN** the screen shows no error for that request

### Requirement: Error text
The display text of a JSON-RPC error SHALL be `Error <code>: <message>`.
A line break in `message` SHALL show as one space.
When `message` is absent or empty, `lott` SHALL use the name of the code from the error name table.
For a code that the table does not have, that name SHALL be `unknown error`.
The `data` of the error MUST NOT be in the display text.

#### Scenario: Error name table
- **WHEN** an error response has a code of this table and an empty `message`
- **THEN** the display text is `Error <code>: <name>` with the name of that row

| Code | Name |
| --- | --- |
| `-32700` | `parse error` |
| `-32600` | `invalid request` |
| `-32601` | `method not found` |
| `-32602` | `invalid params` |
| `-32603` | `internal error` |
| `-32800` | `request cancelled` |
| `-32000` | `authentication required` |
| `-32002` | `not found` |

#### Scenario: Error with a message
- **WHEN** an error response has the code `-32603` and the message `model overloaded`
- **THEN** the display text is `Error -32603: model overloaded`

#### Scenario: Unknown code without a message
- **WHEN** an error response has the code `-31000` and no `message`
- **THEN** the display text is `Error -31000: unknown error`

### Requirement: Response for a session that is not live
When a response arrives for a request of a session that is no longer live, `lott` SHALL write the response to the protocol log and SHALL change no state.
This includes a `session/prompt` response after the session closed.

#### Scenario: Prompt response after a close
- **WHEN** the user closes a busy session and the agent then answers its `session/prompt` with the stop reason `cancelled`
- **THEN** the session list has no live row for that session
- **AND** the protocol log shows the response
