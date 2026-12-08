## MODIFIED Requirements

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
