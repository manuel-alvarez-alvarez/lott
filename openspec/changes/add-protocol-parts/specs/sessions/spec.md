## MODIFIED Requirements

### Requirement: Stored sessions from the agent
When the agent can list sessions, `lott` SHALL send `session/list` with no `cursor` each time the session list opens.
The list SHALL open in the scope this directory. The request SHALL then have the directory of the run as `cwd`.
The action `sessions.scope` SHALL change the scope as `Cycle of the scopes` says.
In the scope all directories, the request SHALL have no `cwd`.
After a change of the scope, `lott` SHALL drop the stored rows and send `session/list` with no `cursor`.

#### Scenario: List of this directory
- **WHEN** the user runs `lott` in `/work/app` and presses `F2`
- **THEN** `lott` sends `session/list` with the `cwd` `/work/app` and no `cursor`

#### Scenario: Change to all directories
- **WHEN** the session list is open in the scope this directory and the user presses `Tab`
- **THEN** `lott` sends `session/list` with no `cwd` and no `cursor`
- **AND** the stored rows of the first scope do not show

#### Scenario: Change back
- **WHEN** the scope is all directories, the agent has no archive capability, and the user presses `Tab`
- **THEN** `lott` sends `session/list` with the `cwd` of the run

### Requirement: Header of the session list
The title rule of the session list SHALL show the header: the title `Sessions`, and the scope `this directory` or `all directories` as its fact.
In the scope `Archived`, the title SHALL be `Archived sessions` and the fact SHALL be `archived`.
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
| Archive of a live session | `Archive session` |

## ADDED Requirements

### Requirement: Cycle of the scopes
When the agent has the archive capability, `sessions.scope` SHALL change the scope in the order this directory, all directories, `Archived`, and then this directory.
Without the capability, the scope `Archived` SHALL NOT exist, and `sessions.scope` SHALL change only between this directory and all directories.

#### Scenario: Full cycle
- **WHEN** the agent has the archive capability and the user presses `Tab` three times in the scope this directory
- **THEN** the scopes are all directories, `Archived` and this directory, in this order

### Requirement: Archive a session
The action `session.archive` SHALL work on the selected row of the session list, with the default key `ctrl+a`.
It SHALL be available only with the archive capability. In the scope `Archived`, `Put a session back` applies.
`lott` SHALL send `session/archive` with the `sessionId` of the row. On a result or on the error `-32002`, the row SHALL leave the list and the local index.
On each other error, the row SHALL stay and the footer message SHALL be the error text.

#### Scenario: Archive a stored row
- **WHEN** the agent has the archive capability and the user presses `Ctrl+A` on the stored row of `s9`
- **THEN** `lott` sends `session/archive` with the `sessionId` `s9`
- **AND** after the result, the list has no row for `s9`

#### Scenario: Archive fails
- **WHEN** the agent answers `session/archive` for `s9` with the error code -32603 and the message `boom`
- **THEN** the row of `s9` stays
- **AND** the footer shows `Error -32603: boom`

### Requirement: Archive of a live session
A live row SHALL first open a confirmation with the title `Archive session`. The text SHALL be `Archive this session? It still works.` for a busy session, and `Archive this session? It is closed first.` if not.
After the result, the session SHALL leave the live set by `View after a session leaves`. `lott` SHALL send no `session/close`.

#### Scenario: Archive a live row
- **WHEN** the idle session `s1` is live and the user presses `Ctrl+A` on its row
- **THEN** a confirmation shows `Archive this session? It is closed first.`
- **AND** `lott` sends nothing before the answer

#### Scenario: Live row confirmed
- **WHEN** the confirmation for `s1` shows and the user presses `y`
- **THEN** `lott` sends `session/archive` with the `sessionId` `s1`
- **AND** after the result, `s1` is not a live session

#### Scenario: User answers no
- **WHEN** the confirmation for `s1` shows and the user presses `Esc`
- **THEN** `lott` sends no `session/archive`
- **AND** `s1` is a live session

### Requirement: Archived scope
In the scope `Archived`, `lott` SHALL send `session/list` with `"archived": "only"`, no `cwd` and no `cursor`. Next pages SHALL keep the `archived` value. The other scopes SHALL send no key `archived`.
The scope SHALL show only the sessions of the responses, with no live row, and each row SHALL show its directory as in the scope all directories.

#### Scenario: Open the scope
- **WHEN** the agent has the archive capability, the scope is all directories and the user presses `Tab`
- **THEN** `lott` sends `session/list` with `"archived": "only"`, no `cwd` and no `cursor`
- **AND** the title rule shows `Archived sessions` and `archived`

#### Scenario: Live session in the scope
- **WHEN** the session `s1` is live and the scope is `Archived` with the response `s9`
- **THEN** the list shows the row of `s9` and no row of `s1`
- **AND** the row of `s9` shows its directory

#### Scenario: Other scopes
- **WHEN** the user opens the session list
- **THEN** the `session/list` request has no key `archived`

#### Scenario: Cycle back
- **WHEN** the scope is `Archived` and the user presses `Tab`
- **THEN** `lott` sends `session/list` with the `cwd` of the run and no key `archived`

### Requirement: Put a session back
In the scope `Archived`, `session.archive` SHALL put the selected session back. It SHALL send `session/unarchive` with the `sessionId` and ask for no confirmation.
On a result or on the error `-32002`, the row SHALL leave the list. On each other error, the row SHALL stay and the footer message SHALL be the error text.

#### Scenario: Put a session back
- **WHEN** the scope is `Archived` and the user presses `Ctrl+A` on the row of `s9`
- **THEN** `lott` sends `session/unarchive` with the `sessionId` `s9`
- **AND** after the result, the list has no row for `s9`
- **AND** a confirmation did not show

### Requirement: Open an archived session
`list.accept` on an archived row SHALL send `session/unarchive` with the `sessionId`. After the result, `lott` SHALL open the session by the rule of `Open a stored session`. The checks of that rule and of `Live session limit` SHALL run before `session/unarchive`.
When `session/unarchive` fails, `lott` SHALL send no open request, the row SHALL stay and the footer message SHALL be the error text.
`lott` MUST NOT send `session/load` or `session/resume` for a session before it puts it back.

#### Scenario: Enter on an archived row
- **WHEN** the scope is `Archived`, the agent can open with history, and the user presses `Enter` on the row of `s9` with the `cwd` `/work/other`
- **THEN** `lott` sends `session/unarchive` with the `sessionId` `s9`
- **AND** after the result, `lott` sends `session/load` with the `sessionId` `s9` and the `cwd` `/work/other`

#### Scenario: Put back fails
- **WHEN** the agent answers `session/unarchive` for `s9` with the error code -32603 and the message `boom`
- **THEN** `lott` sends no `session/load` and no `session/resume`
- **AND** the footer shows `Error -32603: boom`

### Requirement: Archive without the capability
When the agent has no archive capability, `lott` MUST NOT send `session/archive`, `session/unarchive` or the key `archived`.
`session.archive` SHALL send nothing. The footer message SHALL be `The agent cannot archive a session`.

#### Scenario: Tab without the capability
- **WHEN** the agent has no archive capability and the scope is all directories and the user presses `Tab`
- **THEN** the scope is this directory
- **AND** no request has the key `archived`

#### Scenario: Archive key without the capability
- **WHEN** the agent has no archive capability and the user presses `Ctrl+A` on a stored row
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot archive a session`
