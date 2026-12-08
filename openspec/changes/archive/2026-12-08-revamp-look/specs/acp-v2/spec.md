## MODIFIED Requirements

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
