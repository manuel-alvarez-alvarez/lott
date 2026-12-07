# status-line Specification

## Purpose

The status-line capability owns the footer: the hints and the footer messages on its left side, and the items of the session on screen on its right side.

## Requirements

### Requirement: Footer row
The footer SHALL be the last row of the screen and SHALL have one row.
The left side SHALL show the hints or a footer message, from column 1.
The right side SHALL show the items of `footer.items` at the right edge, in the order of the setting, with the role `text_dim`. ` · ` SHALL be between two items.
An item that is absent SHALL take no column and SHALL have no separator.
At least 2 columns SHALL be between the left side and the right side.

#### Scenario: Default footer
- **WHEN** the screen has 100 columns, the agent name is `Fake Agent`, the mode is `Plan`, the model is `Opus`, the timeline has no item, and the session has no other data
- **THEN** the last row starts with ` Enter send  ? keys  / commands`
- **AND** the last row ends with `Plan · Opus` and one empty column

#### Scenario: Order from the setting
- **WHEN** the configuration sets `footer.items = ["model", "agent"]`, the agent name is `Fake Agent`, and the model is `Opus`
- **THEN** the last row ends with `Opus · Fake Agent` and one empty column
- **AND** the last row does not show the mode

#### Scenario: Footer under an overlay
- **WHEN** the session list is open
- **THEN** the last row still shows the items

### Requirement: Footer items
The footer SHALL have the items of the footer item table.
Each item SHALL show the content of its row, and SHALL be absent in the case of its row.

#### Scenario: Footer item table
- **WHEN** `footer.items` has the name of a row of this table
- **THEN** the footer shows the content of that row
- **AND** the footer shows nothing for the item in the case of the last column

| Item | Content | Absent when |
| --- | --- | --- |
| `agent` | The agent name | The handshake has not succeeded. |
| `mode` | The name of the current value of the mode option | The session has no mode option. |
| `model` | The name of the current value of the model option | The session has no model option. |
| `thought_level` | The name of the current value of the thought level option | The session has no thought level option. |
| `context` | `ctx <NN>%` | The agent reported no context use, or a size of 0. |
| `cost` | The amount with the currency | The agent reported no cost. |
| `sessions` | `<N> sessions` | Fewer than two sessions are live. |
| `tokens` | `<input> in / <output> out` | The agent reported no token use for a turn. |
| `cwd` | The last part of the working directory of the session | No session is on screen. |
| `session` | The title of the session | No session is on screen. |
| `protocol` | `ACP v1` or `ACP v2`, by the version that the handshake selected | The handshake has not succeeded. |

#### Scenario: Directory and protocol
- **WHEN** `footer.items` is `["cwd", "protocol"]`, the session has the working directory `/work/app`, and the agent selected protocol version 1
- **THEN** the last row ends with `app · ACP v1`

#### Scenario: Protocol of a v2 agent
- **WHEN** `footer.items` is `["protocol"]` and the handshake selected protocol version 2
- **THEN** the last row ends with `ACP v2`
- **AND** the last row does not show `ACP v1`

#### Scenario: Mode in its colour
- **WHEN** the session has the mode values `Default` and `Plan`, in this order, and the current value is `Plan`
- **THEN** the `mode` item shows `Plan` with the role `mode_other`

### Requirement: Item names that are not valid
For a name in `footer.items` that is not in the footer item table, `lott` SHALL skip the item.
`lott` SHALL write the warning note `footer.items: unknown item <name>`.
A name that the list has two times SHALL show one time, at its first place.

#### Scenario: Unknown item
- **WHEN** the configuration sets `footer.items = ["mode", "weather"]`
- **THEN** the footer shows the mode
- **AND** a note shows `footer.items: unknown item weather`

#### Scenario: Name two times
- **WHEN** the configuration sets `footer.items = ["mode", "model", "mode"]`, the mode is `Plan`, and the model is `Opus`
- **THEN** the last row ends with `Plan · Opus`

### Requirement: Option items
The items `mode`, `model` and `thought_level` SHALL show the option of that category as the capability `session-config` defines it.
For a select option, the item SHALL show the name of the current value.
For a boolean option, the item SHALL show the option name, `: ` and `on` or `off`.

#### Scenario: Select option
- **WHEN** the mode option has the current value `acceptEdits` with the name `Accept edits`
- **THEN** the `mode` item shows `Accept edits`

#### Scenario: Boolean option
- **WHEN** the thought level option is a boolean option with the name `Thinking` and the value `true`
- **THEN** the `thought_level` item shows `Thinking: on`

#### Scenario: Agent with no model option
- **WHEN** the session has no option of the category `model`
- **THEN** the footer shows no `model` item and no separator for it

### Requirement: Context item
The `context` item SHALL show `ctx <NN>%`. `<NN>` SHALL be `used` × 100 / `size` of the last `usage_update`, rounded down.
Each `usage_update` SHALL replace `used` and `size`.
The item SHALL be absent while the session has no `usage_update`, and when `size` is 0.

#### Scenario: Context use
- **WHEN** the agent sends a `usage_update` with `used` 50000 and `size` 200000
- **THEN** the `context` item shows `ctx 25%`

#### Scenario: Round down
- **WHEN** the agent sends a `usage_update` with `used` 159999 and `size` 200000
- **THEN** the `context` item shows `ctx 79%`

#### Scenario: Size of zero
- **WHEN** the agent sends a `usage_update` with `used` 500 and `size` 0
- **THEN** the footer shows no `context` item

#### Scenario: New update replaces the values
- **WHEN** the `context` item shows `ctx 25%` and the agent sends a `usage_update` with `used` 20000 and `size` 200000
- **THEN** the `context` item shows `ctx 10%`

### Requirement: Context warning
At 80% or more, the `context` item SHALL have the warning colour and the text mark `!` after the number.
At 95% or more, it SHALL have the error colour and the text mark `!!`.
The marks give the signal with no colour.
The first level tells the user in time to end the task. The second level tells the user that the next turn can fail.

#### Scenario: Warning table
- **WHEN** the context use is the value of a row of this table
- **THEN** the `context` item shows the text of that row, in the colour of that row

| Context use | Text | Colour |
| --- | --- | --- |
| 79% | `ctx 79%` | No special colour |
| 80% | `ctx 80% !` | Warning |
| 94% | `ctx 94% !` | Warning |
| 95% | `ctx 95% !!` | Error |
| 104% | `ctx 104% !!` | Error |

#### Scenario: No colour
- **WHEN** the variable `NO_COLOR` is `1` and the context use is 85%
- **THEN** the `context` item shows `ctx 85% !`

### Requirement: Cost item
The `cost` item SHALL show the amount with 2 decimal digits, rounded to the nearest value.
For the currency `USD`, the item SHALL show `$` and the amount. For each other currency, it SHALL show the amount, a space and the currency text.
A `usage_update` that does not give `cost` SHALL keep the last cost.
A cost that the agent clears in v2 SHALL make the item absent.

#### Scenario: Cost in dollars
- **WHEN** the agent sends a `usage_update` with the `cost` amount 0.416 and the currency `USD`
- **THEN** the `cost` item shows `$0.42`

#### Scenario: Other currency
- **WHEN** the agent sends a `usage_update` with the `cost` amount 12 and the currency `credits`
- **THEN** the `cost` item shows `12.00 credits`

#### Scenario: Update with no cost
- **WHEN** the `cost` item shows `$0.42` and a v1 agent sends a `usage_update` with `used`, `size` and no `cost`
- **THEN** the `cost` item shows `$0.42`

#### Scenario: Agent reports no cost
- **WHEN** no `usage_update` of the session had a `cost`
- **THEN** the footer shows no `cost` item

### Requirement: Sessions item
With two or more live sessions, the `sessions` item SHALL show `<N> sessions`. `<N>` SHALL be the number of live sessions.
When one or more live sessions have the mark needs the user, the item SHALL continue with `, <M> wait`. `<M>` SHALL be the number of these sessions.
Child sessions SHALL NOT count.

#### Scenario: One live session
- **WHEN** one session is live
- **THEN** the footer shows no `sessions` item

#### Scenario: Three live sessions
- **WHEN** three sessions are live and no session has the mark needs the user
- **THEN** the `sessions` item shows `3 sessions`

#### Scenario: One session waits
- **WHEN** three sessions are live and a permission request of one of them waits
- **THEN** the `sessions` item shows `3 sessions, 1 wait`

### Requirement: Tokens item
The `tokens` item SHALL show the input and output token counts of the last turn with a token report.
The text SHALL be `<input> in / <output> out`, with the count format of the capability `prompt-turn`.
The item SHALL be absent until the agent reports the token use of a turn.

#### Scenario: Token use of the last turn
- **WHEN** `footer.items` has `tokens` and the last `session/prompt` response had `usage` with `inputTokens` 12345 and `outputTokens` 950
- **THEN** the `tokens` item shows `12.3k in / 950 out`

#### Scenario: Agent reports no token use
- **WHEN** `footer.items` has `tokens` and no response had `usage`
- **THEN** the footer shows no `tokens` item

### Requirement: Narrow screen
When the two sides do not fit in the row, `lott` SHALL remove items until they fit.
It SHALL remove one item at a time, from the end of the list.
`lott` SHALL NOT remove the `mode` item in this step.
If the row still does not fit, `lott` SHALL remove hint parts, one at a time, from the end.
If the `mode` item alone does not fit, `lott` SHALL cut it at its end with `…`.

#### Scenario: Items leave at 80 columns
- **WHEN** the screen has 80 columns, the hints are `Enter send  ? keys  / commands`, and the items are `Fake Agent`, `Plan`, `Opus`, `high`, `ctx 25%`, `$0.42` and `2 sessions`
- **THEN** the last row ends with `Fake Agent · Plan · Opus · high · ctx 25%` and one empty column
- **AND** the last row does not show `$0.42` or `2 sessions`

#### Scenario: Mode stays at 40 columns
- **WHEN** the screen has 40 columns with the same hints and items
- **THEN** the last row shows `Enter send  ? keys  / commands` and `Plan`
- **AND** the last row shows no other item

#### Scenario: Hints leave for a long mode name
- **WHEN** the screen has 40 columns, the hints are `Enter send  ? keys  / commands`, and the mode is `Bypass permissions`
- **THEN** the last row shows `Enter send  ? keys` and `Bypass permissions`

### Requirement: Footer message on a narrow screen
A footer message SHALL NOT be removed to make room.
When a footer message and the items do not fit, `lott` SHALL remove items by the same rule.
If the row still does not fit, `lott` SHALL cut the footer message at its end with `…`.

#### Scenario: Long message at 40 columns
- **WHEN** the screen has 40 columns, the mode is `Plan`, and the footer message is `The agent does not let you stop this subagent`
- **THEN** the last row shows the start of the message with `…` at its end, and `Plan`

### Requirement: Hints
With no footer message, the left side SHALL show the hints of one row of the hint table. That row SHALL be the first row whose state is true.
A hint SHALL be a key and a verb, with one space between them. Two spaces SHALL be between two hints.
The key SHALL have the role `user`, and the verb the role `text_dim`.

#### Scenario: Hint table
- **WHEN** the screen is in the state of a row of this table and of no row above it
- **THEN** the left side of the footer shows the hints of that row

| State | Hints |
| --- | --- |
| The user pressed `Ctrl+C` one time, and the time for the second `Ctrl+C` has not ended. | `Ctrl+C again to quit` |
| A dialog, an overlay or a popup is open. | The hints that the capability of that view gives, or none |
| A child view is open. | None |
| The visible session is busy. | `Enter queue`, the send-now hint of the capability `prompt-turn`, and `Esc interrupt` |
| The draft is not empty. | `Enter send  Ctrl+J new line` |
| The timeline of the visible session has an item. | `Enter send  F3 select`, then `Alt+T thoughts` when the timeline has a thought, then `? keys` |
| Each other state | `Enter send  ? keys  / commands` |

#### Scenario: Busy session
- **WHEN** a turn of the visible session runs and the v1 agent has no steering extension
- **THEN** the left side of the footer shows `Enter queue  Ctrl+X interrupt and send  Esc interrupt`

#### Scenario: Draft with text
- **WHEN** the visible session is idle and the draft is `fix`
- **THEN** the left side of the footer shows `Enter send  Ctrl+J new line`

#### Scenario: No session
- **WHEN** no session is visible and the draft is empty
- **THEN** the left side of the footer shows `Enter send  ? keys  / commands`

#### Scenario: Transcript with a thought
- **WHEN** the visible session is idle, the draft is empty and the timeline has a user message, a thought and an agent message
- **THEN** the left side of the footer shows `Enter send  F3 select  Alt+T thoughts  ? keys`

### Requirement: Keys in the hints
Each hint on each surface SHALL name the key in effect for its action, from the key map.
For an action with more than one key, the hint SHALL name the last key of its list that runs the action in the state of the view. The default lists end with the key that each terminal sends.
A hint of an action with no key SHALL NOT show. `lott` MUST NOT write a fixed key name in a hint.
The characters `?`, `/`, `@` and `!` of the hints are not keys of the key map.

#### Scenario: Changed key
- **WHEN** the configuration has `[keys.composer]` with `"prompt.newline" = ["alt+n"]` and the draft is `fix`
- **THEN** the left side of the footer shows `Enter send  Alt+N new line`

#### Scenario: Action with no key
- **WHEN** the configuration has `[keys.composer]` with `"prompt.newline" = []` and the draft is `fix`
- **THEN** the left side of the footer shows `Enter send`

#### Scenario: Last key of the list
- **WHEN** the configuration changes no key and the draft is `fix`
- **THEN** the hint shows `Ctrl+J` and does not show `Shift+Enter`

#### Scenario: Last key that runs the action
- **WHEN** the configuration changes no key and the focus of a form is on a text field
- **THEN** the hint of `form.next` shows `Tab`, because `Down` edits the text there

#### Scenario: Changed key of a confirmation
- **WHEN** the configuration has `[keys.confirm]` with `"confirm.yes" = ["f5"]` and `"confirm.no" = ["f6"]`, and the confirmation of `app.quit` is open
- **THEN** the left side of the footer shows `F5 quit  F6 stay`

### Requirement: Key names in the hints
Each text that names a key SHALL write each part of the key name with an upper case first letter, with `+` between the parts.
It SHALL write `pageup` as `PageUp` and `pagedown` as `PageDown`. A key that is one printable character SHALL show as that character: `a` as `a`, `shift+g` as `G`.
Two keys of a pair of actions, such as `view.previous_tool` and `view.next_tool`, SHALL show as one hint with one space between the two keys.
The help and the palette SHALL use these rules too.

#### Scenario: Key name table
- **WHEN** a hint names the key of a row of this table
- **THEN** the hint shows the text of that row

| Key name | Text |
| --- | --- |
| `enter` | `Enter` |
| `esc` | `Esc` |
| `ctrl+j` | `Ctrl+J` |
| `shift+tab` | `Shift+Tab` |
| `alt+up` | `Alt+Up` |
| `ctrl+pagedown` | `Ctrl+PageDown` |
| `f2` | `F2` |
| `a` | `a` |
| `shift+g` | `G` |
| `[` | `[` |

#### Scenario: Key in the status row
- **WHEN** the configuration has `[keys.global]` with `"app.interrupt" = ["esc", "ctrl+g"]` and the visible session is `running`
- **THEN** the footer shows `Ctrl+G interrupt`

#### Scenario: Same spelling in the help
- **WHEN** the configuration changes no key and the user opens the help
- **THEN** the help shows `Ctrl+P` for `app.palette`
- **AND** the help does not show `ctrl+p`

### Requirement: Footer message
A footer message SHALL replace the hints for 5 seconds, or until the next key of the user. The 5 seconds give the time to read one line.
That key SHALL keep its normal effect.
A new footer message SHALL replace the old one, and the 5 seconds SHALL start again.
A footer message SHALL be plain text on one line. `lott` SHALL write a space for each line break.

#### Scenario: Message goes after 5 seconds
- **WHEN** the footer shows the message `No session waits for you` and the user presses no key for 5 seconds
- **THEN** the left side of the footer shows the hints

#### Scenario: Message goes at the next key
- **WHEN** the footer shows the message `No session waits for you` and the user types `a`
- **THEN** the left side of the footer does not show the message
- **AND** the draft is `a`

#### Scenario: New message
- **WHEN** the footer shows the message `Clear the draft first` for 4 seconds and a second message `Highest thought level` arrives
- **THEN** the footer shows `Highest thought level` for 5 seconds

#### Scenario: Message with a line break
- **WHEN** an error text has the two lines `Error -32603: boom` and `see the log`
- **THEN** the footer message is `Error -32603: boom see the log` on one row

### Requirement: Session on screen
Each item SHALL take its values from the session on screen. That is the visible session, or the child session of an open child view.
When the session on screen changes, the footer SHALL show the values of the new session in the same draw.
With no session on screen, each item that needs a session SHALL be absent.

#### Scenario: Change of the visible session
- **WHEN** the session `s1` has the mode `Plan`, the session `s2` has the mode `Default`, `s1` is visible, and the user presses `Alt+.`
- **THEN** the `mode` item shows `Default`

#### Scenario: Child view
- **WHEN** the parent has the model `Opus` and `ctx 40%`, the child has the model `Haiku` and `ctx 10%`, and the child view opens
- **THEN** the footer shows `Haiku` and `ctx 10%`

#### Scenario: No session
- **WHEN** `footer.items` is `["agent", "mode", "model", "context"]`, the handshake succeeded and the first screen shows `Session failed`
- **THEN** the footer shows the agent name
- **AND** the footer shows no mode, no model and no context use

### Requirement: Pending value
The mode, model and thought level options can have a pending value (capability `session-config`).
The item of such an option SHALL show the pending value dim.
After the response, the item SHALL show the current value of the new list, not dim.
After an error, the item SHALL show the value from before, not dim.

#### Scenario: Mode change is pending
- **WHEN** the mode is `Default`, the user presses `Shift+Tab` for the next mode `Plan`, and the agent has not answered
- **THEN** the `mode` item shows `Plan` dim

#### Scenario: Agent answers
- **WHEN** the agent then answers with a list in which the mode is `Plan`
- **THEN** the `mode` item shows `Plan`, not dim

#### Scenario: Agent refuses
- **WHEN** the agent answers the pending set request with an error
- **THEN** the `mode` item shows `Default`, not dim

### Requirement: Long agent text
`lott` SHALL cut the agent name to 20 columns, at its end, with `…`.
`lott` SHALL cut these texts to 24 columns, at the end, with `…`: each value name, the session title, the directory name.
The limits stop one long name from taking the row of the other items.

#### Scenario: Long agent name
- **WHEN** the agent name is `Very Long Agent Name For Tests`
- **THEN** the `agent` item shows `Very Long Agent Nam…`

#### Scenario: Long model name
- **WHEN** the current model has the name `claude-opus-4-with-a-very-long-suffix`
- **THEN** the `model` item shows `claude-opus-4-with-a-ve…`

#### Scenario: Long mode name
- **WHEN** the current mode has a name of 30 characters `m`
- **THEN** the `mode` item shows 23 characters `m` and `…`

### Requirement: Values of one session only
The `context`, `cost` and `tokens` items SHALL show only the values that the agent reported for the session on screen.
`lott` SHALL NOT add the values of child sessions or of other live sessions.

#### Scenario: Parent with a child
- **WHEN** the visible session has `ctx 40%` and the cost 1.00 USD, and its child session has `ctx 10%` and the cost 0.25 USD
- **THEN** the footer shows `ctx 40%` and `$1.00`

#### Scenario: Two live sessions
- **WHEN** the visible session has the cost 1.00 USD and a second live session has the cost 2.00 USD
- **THEN** the footer shows `$1.00`

### Requirement: No footer in the screen reader mode
In the screen reader mode, `lott` SHALL draw no footer.
The capability `accessibility` gives the data of the footer and the footer messages in that mode.

#### Scenario: Screen reader mode
- **WHEN** the user runs `lott --screen-reader -- fake-agent` and the agent sends a `usage_update` with `used` 50000 and `size` 200000
- **THEN** the output has no line with `ctx 25%`
- **AND** the output has no line with `Enter send  ? keys  / commands`
