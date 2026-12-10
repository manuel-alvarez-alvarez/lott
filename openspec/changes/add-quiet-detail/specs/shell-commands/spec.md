## MODIFIED Requirements

### Requirement: Output of a command
The item SHALL show the output while the command runs.
In compact detail the item SHALL show the last `shell.output_lines` lines. For N earlier lines it SHALL show `… +N lines` above them.
`transcript.tool_output_lines` SHALL NOT change the output of a command.
In full detail the item SHALL show all kept output.
A command that ended with no output SHALL show `(no output)`.
The `accessibility` capability owns the output in the screen reader mode.

#### Scenario: Live output
- **WHEN** the user runs `!echo one; sleep 5; echo two`
- **THEN** the item shows `one` and a spinner before the command ends

#### Scenario: Long output in compact detail
- **WHEN** `shell.output_lines` is 5 and a command writes the 12 lines `l1` to `l12`
- **THEN** the item shows `… +7 lines` and then `l8` to `l12`
- **AND** the item does not show `l7`

#### Scenario: Long output in full detail
- **WHEN** the detail is compact, a command wrote the 12 lines `l1` to `l12` and the user runs `transcript.detail_toggle`
- **THEN** the item shows `l1` to `l12`

#### Scenario: Silent command
- **WHEN** the user runs `!true`
- **THEN** the item shows `(no output)`

#### Scenario: Setting for the output of a command
- **WHEN** `shell.output_lines` is 3 and a command writes the 12 lines `l1` to `l12`
- **THEN** the item shows `… +9 lines` and then `l10` to `l12`

#### Scenario: Setting of the tool calls at zero
- **WHEN** `transcript.tool_output_lines` is 0, `shell.output_lines` is 5 and a command that ended writes the 12 lines `l1` to `l12`
- **THEN** the item shows `… +7 lines` and then `l8` to `l12`
