## MODIFIED Requirements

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
