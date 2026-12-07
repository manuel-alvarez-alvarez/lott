# session-config Specification

## Purpose

The session-config capability shows and changes the config options of a session: the mode, the model, the thought level and each other option that the agent gives.

## Requirements

### Requirement: Source of the options
A session SHALL use the config options of the agent when the agent gave a list that is not empty.
If not, and the agent gave `modes`, the session SHALL have one synthetic option.
That option SHALL have the category `mode`, the ID `mode` and the name `Mode`.
The values of the synthetic option SHALL be the modes, in the order of the agent. Its current value SHALL be `currentModeId`.
If the agent gave neither, the session SHALL have no option.

#### Scenario: Agent gives config options and modes
- **WHEN** the response to `session/new` has `configOptions` with the option `model` and `modes` with the modes `default` and `plan`
- **THEN** the list of `session.config` shows the option `model`
- **AND** the list does not show an option `Mode`

#### Scenario: Agent gives only modes
- **WHEN** the response to `session/new` has no `configOptions` and has `modes` with `default` and `plan` and the `currentModeId` `default`
- **THEN** the list of `session.config` shows one option `Mode` with the value of the mode `default`

#### Scenario: Agent gives neither
- **WHEN** the response to `session/new` has no `configOptions` and no `modes`
- **THEN** the list of `session.config` shows `The agent has no options`

### Requirement: Config options that arrive later
The synthetic option SHALL go away when a list of config options that is not empty arrives for its session.
While a session has config options, `lott` SHALL ignore `current_mode_update`.
For a session with the synthetic option, a `current_mode_update` SHALL set the current value of that option.

#### Scenario: Config options replace the synthetic option
- **WHEN** a session has the synthetic option and the agent sends a `config_option_update` with one option of the category `mode` and the ID `approval`
- **THEN** the list of `session.config` shows `approval`
- **AND** `Shift+Tab` sends `session/set_config_option` and not `session/set_mode`

#### Scenario: Mode update for the synthetic option
- **WHEN** a session has the synthetic option with the value `default` and the agent sends a `current_mode_update` with the `currentModeId` `plan`
- **THEN** the footer shows the name of the mode `plan`

#### Scenario: Mode update with config options
- **WHEN** a session has config options with the mode value `default` and the agent sends a `current_mode_update` with `plan`
- **THEN** the footer shows the name of the value `default`

### Requirement: Each list replaces the full list
Each list of config options SHALL replace the full list of the session.
This applies to the list of a setup response, of a `config_option_update` and of the response to a set request.
`lott` SHALL keep no option and no value of the old list.
An open picker and an open config list SHALL show the new list at once.

#### Scenario: Option leaves the list
- **WHEN** the session has the options `model` and `effort`, and the agent sends a `config_option_update` with only `model`
- **THEN** the list of `session.config` does not show `effort`
- **AND** the footer shows no thought level

#### Scenario: Change of the model changes the levels
- **WHEN** the user sets a model and the response has a thought level option with the values `low` and `high` only
- **THEN** the thought level picker shows `low` and `high` and no other value

### Requirement: Options by category
The mode option SHALL be the first option of the list with the category `mode`.
The model option SHALL be the first option with the category `model`.
The thought level option SHALL be the first option with the category `thought_level`.
Each other option SHALL be reachable only in the list of `session.config`. This includes a later option of the same category and an option with no category.

#### Scenario: Two options of the category mode
- **WHEN** the list has the options `mode` and `sandbox`, in this order, each with the category `mode`
- **THEN** `Shift+Tab` changes the option `mode`
- **AND** the list of `session.config` shows `mode` and `sandbox`

#### Scenario: Option with an unknown category
- **WHEN** the list has the option `speed` with the category `_speed`
- **THEN** the footer does not show the value of `speed`
- **AND** the list of `session.config` shows `speed`

### Requirement: Order of the values
The values of a select option SHALL be in the order of the agent.
For an option with groups, `lott` SHALL take the groups in the order of the agent. In each group, it SHALL take the values in the order of the agent.

#### Scenario: Values in groups
- **WHEN** the mode option has the group `Sandbox` with `read-only` and `workspace-write`, and then the group `Profiles` with `strict`
- **THEN** the order of the values is `read-only`, `workspace-write`, `strict`

### Requirement: Set request
To set a value, `lott` SHALL send `session/set_config_option` with the option ID and the value.
For the synthetic option, `lott` SHALL send `session/set_mode` with the mode ID.
The list of the response to `session/set_config_option` SHALL replace the list of the session.
After a result for `session/set_mode`, the synthetic option SHALL have the new value.
On an error, the value SHALL stay as it was, and the footer message SHALL be the error text.

#### Scenario: Set a model
- **WHEN** the user selects the value `opus` of the option `model` in the session `s1`
- **THEN** `lott` sends `session/set_config_option` with the `sessionId` `s1`, the `configId` `model` and the `value` `opus`

#### Scenario: Set a legacy mode
- **WHEN** the session `s1` has the synthetic option and the user selects the mode `plan`
- **THEN** `lott` sends `session/set_mode` with the `sessionId` `s1` and the `modeId` `plan`
- **AND** after the result, the footer shows the name of the mode `plan`

#### Scenario: Agent refuses the value
- **WHEN** the mode is `default`, the user selects `plan`, and the agent answers with the error code -32602 and the message `unknown value`
- **THEN** the footer shows `Error -32602: unknown value`
- **AND** the mode is `default`

### Requirement: Pending value
While a set request has no response, the value of the request SHALL be the pending value of that option.
The footer shows a pending value dim (capability `status-line`).
A next step for the same option before the response SHALL start from the pending value.
`lott` SHALL send the set requests in the order of the actions of the user.

#### Scenario: Two steps before the first response
- **WHEN** the mode option has the values `default`, `plan` and `auto`, the mode is `default`, and the user presses `Shift+Tab` two times before the agent answers
- **THEN** `lott` sends a set request for `plan` and then a set request for `auto`

### Requirement: Mode cycle
The action `session.mode_cycle` SHALL set the next value of the mode option, in the order of the values.
After the last value, it SHALL set the first value.
When the mode option has one value, `lott` SHALL send nothing.
When the session has no mode option, `lott` SHALL send nothing, and the footer message SHALL be `The agent has no modes`.

#### Scenario: Next mode
- **WHEN** the mode option has the values `default`, `plan` and `auto`, the mode is `default`, and the user presses `Shift+Tab`
- **THEN** `lott` sends a set request for `plan`

#### Scenario: Last mode goes to the first mode
- **WHEN** the mode is `auto`, the last value, and the user presses `Shift+Tab`
- **THEN** `lott` sends a set request for `default`

#### Scenario: Session with no mode option
- **WHEN** the session has no option of the category `mode` and no `modes`, and the user presses `Shift+Tab`
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent has no modes`

### Requirement: Boolean options
A boolean option SHALL have the two values `off` and `on`, in this order. `off` is `false` and `on` is `true`.
Each action that sets a value SHALL work on these two values as on the values of a select option.
`lott` SHALL send the set request of a boolean option with a boolean value.

#### Scenario: Boolean mode option
- **WHEN** the mode option is a boolean option with the ID `plan_mode` and the value `false`, and the user presses `Shift+Tab`
- **THEN** `lott` sends `session/set_config_option` with the `configId` `plan_mode`, the `type` `boolean` and the `value` `true`

#### Scenario: Boolean value by name
- **WHEN** the thought level option is a boolean option with the value `true` and the user sends the draft `/thinking off`
- **THEN** `lott` sends a set request with the `value` `false`

### Requirement: Value pickers
`session.mode`, `session.model` and `session.thought_level` with no argument SHALL open a picker for the option of that category.
The picker SHALL be an overlay with the context `list`. It SHALL have one row for each value, in the order of the values.
Before the values of each group, a heading row SHALL show the group name.
A row SHALL show the value name and the description. The row of the current value SHALL have the mark `✓` (ASCII `+`).
The selection SHALL start on the current value.

#### Scenario: Model picker
- **WHEN** the model option has the values `opus` with the name `Opus` and `haiku` with the name `Haiku`, the model is `haiku`, and the user presses `Alt+M`
- **THEN** the picker shows the rows `Opus` and `Haiku`, in this order
- **AND** the row `Haiku` has the mark `✓` and the selection

#### Scenario: Picker with groups
- **WHEN** the mode option has the group `Sandbox` with two values and the group `Profiles` with one value, and the user sends the draft `/mode`
- **THEN** the picker shows the heading `Sandbox`, two value rows, the heading `Profiles` and one value row

### Requirement: Keys of a value picker
In a value picker, `list.accept` SHALL send the set request for the selected value and close the picker.
When the selected value is the current value, `lott` SHALL send nothing and close the picker.
`list.cancel` SHALL close the picker and send nothing.
Text that the user types SHALL filter the rows by the value name and the value ID. Case SHALL make no difference.
The selection SHALL NOT stop on a heading row. A heading row SHALL show only while a row of its group shows.

#### Scenario: Select a value
- **WHEN** the model picker is open, the user selects `Opus` with the value ID `opus`, and presses `Enter`
- **THEN** `lott` sends a set request for `opus`
- **AND** the picker is closed

#### Scenario: Filter the values
- **WHEN** the picker has the rows `Opus` and `Haiku` and the user types `hai`
- **THEN** the picker shows `Haiku`
- **AND** the picker does not show `Opus`

#### Scenario: Escape
- **WHEN** the model picker is open and the user presses `Esc`
- **THEN** the picker is closed
- **AND** `lott` sends no set request

### Requirement: Value by argument
With an argument, `session.mode`, `session.model` and `session.thought_level` SHALL open no picker.
`lott` SHALL set the first value, in the order of the values, whose ID or name equals the argument. Upper and lower case SHALL make no difference.
With no such value, `lott` SHALL send nothing, and the footer message SHALL be `No value <text>` with the argument.
When that value is the current value, `lott` SHALL send nothing.

#### Scenario: Value by name
- **WHEN** the mode option has the value `acceptEdits` with the name `Accept edits` and the user sends the draft `/mode accept edits`
- **THEN** `lott` sends a set request for `acceptEdits`

#### Scenario: Value by ID
- **WHEN** the model option has the value `opus` and the user sends the draft `/model OPUS`
- **THEN** `lott` sends a set request for `opus`

#### Scenario: Unknown value
- **WHEN** the user sends the draft `/model gpt`, and no value of the model option has the ID or the name `gpt`
- **THEN** `lott` sends nothing
- **AND** the footer shows `No value gpt`

### Requirement: Session with no option of a category
When the session has no option of the category, the action of that category SHALL NOT be available.
For the mode, the reason SHALL be `The agent has no modes`. For the model, it SHALL be `The agent has no model choice`.
For the thought level, it SHALL be `The agent has no thought levels`.

#### Scenario: No model option
- **WHEN** the session has no option of the category `model` and the user presses `Alt+M`
- **THEN** no picker opens
- **AND** the footer shows `The agent has no model choice`

#### Scenario: No thought level option
- **WHEN** the session has no option of the category `thought_level` and the user presses `Alt+=`
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent has no thought levels`

### Requirement: Raise and lower the thought level
The action `session.thought_raise` SHALL set the next value of the thought level option, in the order of the values.
The action `session.thought_lower` SHALL set the value before the current value.
The protocol tells the agent to list the lowest level first.

#### Scenario: Raise the level
- **WHEN** the thought level option has the values `low`, `medium` and `high`, the level is `low`, and the user presses `Alt+=`
- **THEN** `lott` sends a set request for `medium`

#### Scenario: Lower the level
- **WHEN** the level is `high` and the user presses `Alt+-`
- **THEN** `lott` sends a set request for `medium`

### Requirement: Ends of the thought levels
`session.thought_raise` and `session.thought_lower` SHALL NOT go from the last value to the first, or from the first to the last.
At the last value, `session.thought_raise` SHALL send nothing. The footer message SHALL be `Highest thought level`.
At the first value, `session.thought_lower` SHALL send nothing. The footer message SHALL be `Lowest thought level`.

#### Scenario: Highest level
- **WHEN** the level is `high`, the last value, and the user presses `Alt+=`
- **THEN** `lott` sends nothing
- **AND** the footer shows `Highest thought level`

#### Scenario: Lowest level
- **WHEN** the level is `low`, the first value, and the user presses `Alt+-`
- **THEN** `lott` sends nothing
- **AND** the footer shows `Lowest thought level`

### Requirement: Thought level in the model picker
In the model picker, the row of the current model SHALL also show the current thought level.
The level name SHALL come after the model name and ` · `.
`Left` SHALL run `session.thought_lower` and `Right` SHALL run `session.thought_raise`. The picker SHALL stay open.
With no thought level option, the row SHALL show no level, and the two keys SHALL have no effect.

#### Scenario: Level on the row of the current model
- **WHEN** the model is `Opus`, the thought level is `medium`, and the user opens the model picker
- **THEN** the row of the current model shows `Opus · medium`

#### Scenario: Change the level in the picker
- **WHEN** the model picker is open, the thought level is `medium` with the next value `high`, and the user presses `Right`
- **THEN** `lott` sends a set request for `high`
- **AND** the picker is open
- **AND** after the response, the row of the current model shows `Opus · high`

#### Scenario: Model with no thought level
- **WHEN** the session has no thought level option, the model picker is open, and the user presses `Left`
- **THEN** `lott` sends nothing
- **AND** the footer shows no message

### Requirement: Config list
The action `session.config` SHALL open an overlay with the context `list`. It SHALL have one row for each option, in the order of the agent.
A row SHALL show the option name, the name of the current value, and the description.
An option of a type that `lott` does not know SHALL NOT show.
With no option, the overlay SHALL show `The agent has no options`.

#### Scenario: Options in the order of the agent
- **WHEN** the agent gives the options `Model` with the value `Opus`, `Fast mode` with the value `false`, and `Mode` with the value `Plan`, in this order
- **THEN** the overlay shows the rows `Model` with `Opus`, `Fast mode` with `off`, and `Mode` with `Plan`, in this order

#### Scenario: Option of an unknown type
- **WHEN** the agent gives the option `Budget` with the type `number`
- **THEN** the overlay shows no row `Budget`

### Requirement: Change a value in the config list
In the config list, `list.accept` on a select option SHALL open the value picker of that option. After the choice, the config list SHALL show again.
`list.accept` or `Space` on a boolean option SHALL set its other value. On that row, `Space` SHALL NOT go into the filter text.
The config list SHALL stay open after a change.

#### Scenario: Select option
- **WHEN** the user presses `Enter` on the row `Model`, selects `Haiku` and presses `Enter`
- **THEN** `lott` sends a set request for the value of `Haiku`
- **AND** the config list shows

#### Scenario: Boolean option
- **WHEN** the row `Fast mode` has the ID `fast` and shows `off`, and the user presses `Space` on it
- **THEN** `lott` sends `session/set_config_option` with the `configId` `fast`, the `type` `boolean` and the `value` `true`
- **AND** the config list is open

### Requirement: Change at any time
Each action that sets a value SHALL be available also while the session is busy.
`lott` SHALL send the set request at once. It SHALL NOT wait for the end of the turn.

#### Scenario: Mode change in a turn
- **WHEN** a `session/prompt` of the visible session is pending and the user presses `Shift+Tab`
- **THEN** `lott` sends the set request before the agent answers `session/prompt`

### Requirement: Note for a change by the agent
When the agent changes the current value of the mode option by itself, `lott` SHALL write the note `Mode: <old> → <new>`.
For the model option, the note SHALL be `Model: <old> → <new>`.
`<old>` and `<new>` SHALL be the value names. The ASCII form of `→` SHALL be `->`.
`lott` SHALL write no note for a different option.

#### Scenario: Agent leaves the plan mode
- **WHEN** the mode is `Plan` and the agent sends a `config_option_update` with the current mode value of the name `Default`
- **THEN** the timeline gets the note `Mode: Plan → Default`

#### Scenario: Agent changes a legacy mode
- **WHEN** a session has the synthetic option with the mode `Plan` and the agent sends a `current_mode_update` for the mode with the name `Default`
- **THEN** the timeline gets the note `Mode: Plan → Default`

#### Scenario: Agent changes the model
- **WHEN** the model is `Opus` and the agent sends a `config_option_update` with the model value of the name `Haiku`
- **THEN** the timeline gets the note `Model: Opus → Haiku`

#### Scenario: Agent changes the thought level
- **WHEN** the agent sends a `config_option_update` that changes only the thought level
- **THEN** the timeline gets no note

### Requirement: Change that the user asked for
A change SHALL count as asked by the user in two cases: it arrives in the response to a set request, or a set request of that session is pending.
For such a change, `lott` SHALL write no note.
`lott` SHALL also write no note for the first list of a session and for an update of a replay.

#### Scenario: User changes the mode
- **WHEN** the user presses `Shift+Tab` and the response has the new mode
- **THEN** the timeline gets no note

#### Scenario: Update while a set request is pending
- **WHEN** a set request for the model is pending and the agent sends a `config_option_update` with a new model and a new mode
- **THEN** the timeline gets no note

#### Scenario: First list of a session
- **WHEN** the response to `session/new` gives the mode `Default`
- **THEN** the timeline gets no note

### Requirement: Options of a child session
The config list of a child view SHALL show the options of the child session. `list.accept` and `Space` SHALL change nothing there.
For a child session, each action that sets a value SHALL NOT be available. The reason SHALL be `A subagent has its own settings`.
`lott` MUST NOT send `session/set_config_option` or `session/set_mode` with the ID of a child session.

#### Scenario: Mode key in a child view
- **WHEN** a child view is open and the user presses `Shift+Tab`
- **THEN** `lott` sends nothing
- **AND** the footer shows `A subagent has its own settings`

#### Scenario: Config list of a child
- **WHEN** a child session has the option `Model` with the value `Haiku`, its child view is open, and the user runs `session.config` and presses `Enter` on the row `Model`
- **THEN** the overlay shows the row `Model` with `Haiku`
- **AND** no picker opens

### Requirement: Session defaults
After the response to each `session/new`, `lott` SHALL apply the entries of `agents.<name>.session_defaults` of the agent of the run.
`lott` SHALL NOT apply them after `session/load`, `session/resume` or `session/fork`.
The order SHALL be `mode`, `model`, `thought_level`, and then the other categories by name.
`lott` SHALL wait for the response to one set request before it sends the next. A response can change the list.

#### Scenario: Defaults of a named agent
- **WHEN** the configuration has `[agents.claude.session_defaults]` with `thought_level = "high"` and `mode = "plan"`, the user runs `lott claude`, and the new session has the two options with other values
- **THEN** `lott` sends a set request for the mode value `plan`
- **AND** after the response, `lott` sends a set request for the thought level value `high`

#### Scenario: Stored session
- **WHEN** the same configuration applies and the user opens a stored session
- **THEN** `lott` sends no set request

### Requirement: One entry of the session defaults
For an entry `<category> = "<value>"`, `lott` SHALL use the first option of that category.
`lott` SHALL find the value whose ID or name equals the entry value. Upper and lower case SHALL make no difference.
When that value is not the current value, `lott` SHALL send the set request.
With no such option or value, `lott` SHALL send nothing and write the warning note `No <category> value <value>`.
On an error, `lott` SHALL write the error note with the error text and continue with the next entry.

#### Scenario: Value is current
- **WHEN** the entry is `mode = "plan"` and the mode of the new session is `plan`
- **THEN** `lott` sends no set request for the mode

#### Scenario: Value that the agent does not have
- **WHEN** the entry is `model = "gpt"` and no value of the model option has the ID or the name `gpt`
- **THEN** `lott` sends no set request for the model
- **AND** the timeline of the new session has the note `No model value gpt`

#### Scenario: Category that the agent does not have
- **WHEN** the entry is `thought_level = "high"` and the new session has no option of the category `thought_level`
- **THEN** the timeline of the new session has the note `No thought_level value high`

#### Scenario: Agent refuses a default
- **WHEN** the agent answers the set request of the entry `mode = "plan"` with the error code -32602 and the message `not now`, and a `model` entry follows
- **THEN** the timeline has the note `Error -32602: not now`
- **AND** `lott` sends the set request of the `model` entry

### Requirement: Session defaults before the first prompt
The session SHALL stay a starting session until the last set request of the session defaults has its response.
A change by the session defaults SHALL count as asked by the user.

#### Scenario: Prompt while the defaults apply
- **WHEN** the set request of a default is pending and the user sends the draft `hello`
- **THEN** `lott` sends no `session/prompt` before the response to the set request
- **AND** `lott` sends `session/prompt` with the text `hello` after that response

#### Scenario: No note for a default
- **WHEN** the session defaults change the mode from `Default` to `Plan`
- **THEN** the timeline has no note `Mode: Default → Plan`

### Requirement: Value that is not in the list
A select option can have a current value that is not in its value list. `lott` SHALL then show the raw value ID as the value name.
A value with an empty name SHALL show its ID.
A cycle or a raise from a current value that is not in the list SHALL set the first value. A lower SHALL send nothing.

#### Scenario: Current value outside the list
- **WHEN** the model option has the `currentValue` `custom-1` and the values `opus` and `haiku`
- **THEN** the footer shows `custom-1`
- **AND** the model picker has no row with the mark `✓`

#### Scenario: Cycle from an unknown value
- **WHEN** the mode option has the `currentValue` `x` and the values `default` and `plan`, and the user presses `Shift+Tab`
- **THEN** `lott` sends a set request for `default`

### Requirement: Descriptions
The description of an option and of a value SHALL be Markdown.
In a list, `lott` SHALL show it as inline Markdown on one line. It SHALL write a space for each line break and cut the text to the width with `…`.
With no description, the row SHALL show only the names.

#### Scenario: Description with Markdown
- **WHEN** a value has the description `Uses **more** tokens` with a line break after `more`
- **THEN** the row shows `Uses more tokens` on one line, with `more` in bold

#### Scenario: Value with no description
- **WHEN** the value `Haiku` has no description
- **THEN** the row shows `Haiku` and no other text

### Requirement: Set actions without a ready session
Each action that sets a value SHALL NOT be available in the states of the reason table. The reason SHALL be the reason of the row.

#### Scenario: Reason table
- **WHEN** the screen is in the state of a row of this table and the user presses `Shift+Tab`
- **THEN** `lott` sends nothing
- **AND** the footer shows the reason of that row

| State | Reason |
| --- | --- |
| No session is visible. | `There is no session` |
| The visible session is a starting or loading session. | `The session is not ready` |
| The visible session is disconnected. | `The session is disconnected` |
