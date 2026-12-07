## MODIFIED Requirements

### Requirement: Row of the session list
A row SHALL show the title and the relative time of the last activity, at the right edge. A live row SHALL also show the session mark in column 1.
In the scope all directories, the row SHALL also show the directory of the session after the title, with `~` for the home directory.
The relative time SHALL be `now` under 1 minute, `<n>m` under 1 hour and `<n>h` under 24 hours. After that it SHALL be `<n>d`.
`lott` SHALL round each number down. A session with no time shows no time.

#### Scenario: Relative time table
- **WHEN** the last activity of a session has the age of a row of this table
- **THEN** the row of the session shows the text of that row

| Age | Text |
| --- | --- |
| 30 seconds | `now` |
| 2 minutes and 59 seconds | `2m` |
| 3 hours and 10 minutes | `3h` |
| 5 days and 2 hours | `5d` |
| 400 days | `400d` |

#### Scenario: Directory in the scope all directories
- **WHEN** the home directory is `/home/ana`, the scope is all directories, and a stored session has the `cwd` `/home/ana/src/lib`
- **THEN** the row of that session shows `~/src/lib`

#### Scenario: Stored session with no time
- **WHEN** `session/list` returns the session `s7` with no `updatedAt`
- **THEN** the row of `s7` shows its title and no time

#### Scenario: Columns of the rows
- **WHEN** the session list shows two live sessions with titles of 10 and 30 characters
- **THEN** the session marks of the two rows are in column 1
- **AND** the times of the two rows end in the same column

### Requirement: Header of the session list
The title rule of the session list SHALL show the header: the title `Sessions`, and the scope `this directory` or `all directories` as its fact.
When the stored rows come from the local index, the title SHALL be `Sessions known to lott` in place of `Sessions`.
`list.accept` on the rows `Loading` and `No sessions` SHALL have no effect.

#### Scenario: Header with an agent list
- **WHEN** the agent can list sessions and the user opens the session list
- **THEN** the title rule shows `Sessions` and `this directory`

#### Scenario: Enter on the loading row
- **WHEN** the last row shows `Loading`, the user selects it and presses `Enter`
- **THEN** `lott` sends no request
- **AND** the session list stays open

#### Scenario: Header with the local index
- **WHEN** the agent cannot list sessions and the user opens the session list and presses `Tab`
- **THEN** the title rule shows `Sessions known to lott` and `all directories`

### Requirement: Confirmation dialog
A confirmation of this capability SHALL be a band of the `app-shell` capability, with a title of the title table and its text.
It SHALL take the keys in the context `confirm` of the `keymap` capability: `confirm.yes` answers yes, and `confirm.no` answers no.
The footer SHALL show the hints `<key> yes` and `<key> no`, by the key rule of `status-line`. It SHALL have no key guard, as the requirement `Views with a key guard` of `keymap` says.

#### Scenario: Yes with a letter
- **WHEN** the confirmation `Close this session? It still works.` shows and the user presses `y`
- **THEN** the close continues

#### Scenario: Enter
- **WHEN** the confirmation `Delete this session for ever?` shows for the session `s9` and the user presses `Enter`
- **THEN** `lott` sends `session/delete` with the `sessionId` `s9`

#### Scenario: Escape
- **WHEN** the confirmation `Close this session? It still works.` shows and the user presses `Esc`
- **THEN** the confirmation closes
- **AND** `lott` sends no `session/cancel` and no `session/close`

#### Scenario: Title table
- **WHEN** the configuration changes no key and the confirmation of a row of this table shows
- **THEN** the band has the title of the row
- **AND** the footer shows `Enter yes  Esc no`

| Confirmation | Title |
| --- | --- |
| Close of a session | `Close session` |
| Delete of a stored session | `Delete session` |
