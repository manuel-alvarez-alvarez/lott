## MODIFIED Requirements

### Requirement: Action registry
Each thing that the user can do SHALL be one action with a stable ID of the form `<area>.<verb>`.
Each action SHALL have a description of one line.
One registry SHALL hold all actions. The palette, the slash list, the key map and the help SHALL read that registry.
An action SHALL be available or not available. An action that is not available SHALL have a reason of one line.

#### Scenario: Help shows a changed key
- **WHEN** the configuration binds `app.palette` to `ctrl+k` and the user opens the help
- **THEN** the help shows `Ctrl+K` for `app.palette`
- **AND** the help does not show `Ctrl+P` for `app.palette`

#### Scenario: Action that is not available
- **WHEN** the agent cannot fork sessions and the user runs `session.fork`
- **THEN** no request goes to the agent
- **AND** the footer shows `The agent cannot fork a session`

### Requirement: Command palette
The action `app.palette` SHALL open a sheet above the composer that lists each action of the client command table, in the groups of the group table.
Each row SHALL show three columns: the description as inline Markdown, the slash name, and the key of the action by the key rule of `status-line`. The palette MUST NOT show the action ID. `Enter` SHALL close it and run the selected action. `Esc` SHALL close it.
The palette MUST NOT change the draft.

#### Scenario: Run an action from the palette
- **WHEN** the user opens the palette, selects `session.new` and presses `Enter`
- **THEN** `lott` runs `session.new`
- **AND** the palette is closed

#### Scenario: Palette keeps the draft
- **WHEN** the draft is `fix the test` and the user opens and closes the palette
- **THEN** the draft is `fix the test`

#### Scenario: Row of the palette
- **WHEN** the configuration changes no key and the palette shows the row of `session.new`
- **THEN** the row shows `Make a new session and show it`, `/new` and `Ctrl+N`
- **AND** the row does not show `session.new`

#### Scenario: Markdown in a description
- **WHEN** the palette shows the row of `app.quit`
- **THEN** the row shows `Quit lott`, with `lott` in the style of inline code, and no backtick

### Requirement: Palette filter
Text that the user types in the palette SHALL filter the rows.
The filter SHALL match each word of the text in the description, in the slash name or in the action ID, with no difference between upper and lower case.
A row of an action that is not available SHALL show the reason in place of its key, and `Enter` on it SHALL run nothing.
A group with no row that matches SHALL show no heading.

#### Scenario: Filter by words
- **WHEN** the user opens the palette and types `new s`
- **THEN** the palette shows the row of `session.new`
- **AND** the palette does not show the row of `app.quit`

#### Scenario: Row that is not available
- **WHEN** the agent cannot fork sessions and the user presses `Enter` on the row of `session.fork`
- **THEN** the palette stays open
- **AND** the row shows `The agent cannot fork a session`

#### Scenario: Filter by the action ID
- **WHEN** the user opens the palette and types `session.list`
- **THEN** the palette shows the row of `session.list` under the heading `Sessions`

### Requirement: Help
The action `app.help` SHALL open a sheet above the composer with the title `Keys`. It SHALL show the keys of the context that had the keys, and then the keys of the `global` context, in the groups of the group table.
The character `?` in an empty draft SHALL run `app.help`, and MUST NOT go into the draft.
Each row SHALL show the keys in effect, in one column, and the description of one action. An action with no key SHALL NOT have a row. `Esc` SHALL close the help.

#### Scenario: Question mark in an empty draft
- **WHEN** the draft is empty and the user types `?`
- **THEN** the help opens
- **AND** the draft is empty

#### Scenario: Question mark in a draft with text
- **WHEN** the draft is `why` and the user types `?`
- **THEN** the draft is `why?`

#### Scenario: Two columns of groups
- **WHEN** the screen has 80 columns and the user opens the help from the composer
- **THEN** the help shows the groups in two columns, side by side
- **AND** the descriptions of the rows of one group start in the same column

#### Scenario: One column on a narrow screen
- **WHEN** the screen has 40 columns and the user opens the help
- **THEN** the help shows the groups in one column

## ADDED Requirements

### Requirement: Groups of the palette and the help
The palette and the help SHALL show their rows under the headings of the group table, in the order of the table.
The group of an action SHALL be the group of the area of its ID. In the help, the groups of the context that had the keys SHALL come first.
The help SHALL show the groups in two columns when the sheet is 80 columns wide or more, and in one column if not.

#### Scenario: Group table
- **WHEN** the palette or the help shows an action of an area of this table
- **THEN** the row of the action is under the heading of its row

| Heading | Areas |
| --- | --- |
| `Prompt` | `prompt`, `edit`, `queue`, `mention`, `popup` |
| `Transcript` | `transcript`, `view`, `plan`, `diff`, `review` |
| `Sessions` | `session`, `sessions`, `subagent` |
| `Dialogs and lists` | `list`, `confirm`, `permission`, `form` |
| `App` | `app`, `config`, `theme`, `agent` |
