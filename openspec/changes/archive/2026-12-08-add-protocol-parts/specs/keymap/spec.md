## MODIFIED Requirements

### Requirement: Contexts
Each key SHALL go to the context of the view that has the focus.
The focus SHALL be on the view that opened last and is still open. With no open view, the focus SHALL be on the composer.
A dialog or a form that opens while an overlay is open SHALL get the focus only when that overlay closes.
When the context has no action for a key, the key SHALL go to the `global` context. The requirement `Keys in a popup` gives the one exception.

#### Scenario: Context table
- **WHEN** a view of this table has the focus
- **THEN** the keys go to the context of its row

| View | Context |
| --- | --- |
| A permission dialog | `dialog` |
| A confirmation: of quit, close, delete, archive, restart and logout, the consent dialog of a registry agent and the login command confirmation | `confirm` |
| A question form | `form` |
| The diff review | `review` |
| The transcript viewer, the plan view, the status view, the protocol log | `viewer` |
| The session list | `sessions` |
| The provider sheet | `providers` |
| A different overlay with a list: the palette, a picker, the queue, the help | `list` |
| The slash list or the mention list | `popup` |
| The composer | `composer` |

#### Scenario: Global key in an overlay
- **WHEN** the session list is open and the user presses `F12`
- **THEN** the protocol log opens

#### Scenario: Context key hides a global key
- **WHEN** the transcript viewer is open and the user presses `Ctrl+D`
- **THEN** the viewer scrolls down by half a page
- **AND** `lott` continues to run

#### Scenario: Viewer over a dialog
- **WHEN** a permission dialog is open and the user presses `F3` and then `j`
- **THEN** the item cursor of the viewer moves down
- **AND** the permission request has no answer

#### Scenario: Dialog that opens under an overlay
- **WHEN** the session list is open and a permission request arrives for the visible session
- **THEN** the keys still go to the session list
- **AND** the dialog gets the keys after the user closes the session list

### Requirement: Default keys of the session list
The `sessions` context SHALL have the keys of the `list` context and the default keys of the session list key table.

#### Scenario: Session list key table
- **WHEN** the configuration changes no key and the session list is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `sessions.scope` | `tab` | Change between this directory and all directories, and with the archive capability also to `Archived`. |
| `session.new` | `ctrl+n` | Make a new session. |
| `session.rename` | `ctrl+r` | Set the title of the selected session. |
| `session.fork` | `ctrl+f` | Fork the selected session. |
| `session.close` | `ctrl+w` | Close the selected live session. |
| `session.delete` | `delete`, `ctrl+d` | Delete the selected stored session. |
| `session.archive` | `ctrl+a` | Archive the selected session, or in the scope `Archived` put it back. |

## ADDED Requirements

### Requirement: Default keys of the provider sheet
The `providers` context SHALL have the keys of the actions `list.up` to `list.cancel` of the `list` context, and the default key of the table.
The sheet has no filter text, so that the key of `providers.disable` makes no character. `list.accept` SHALL have no effect in this context.
A key that the context does not bind SHALL go to the `global` context.

#### Scenario: Provider key table
- **WHEN** the configuration changes no key and the provider sheet is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `providers.disable` | `x` | Disable the selected provider until the agent restarts. |

#### Scenario: Letter x elsewhere
- **WHEN** the palette is open and the user types `x`
- **THEN** the filter text is `x`
- **AND** `lott` sends no `providers/disable`

### Requirement: Default keys of the viewer fork
The `viewer` context SHALL have the default key of `view.fork_here`.
`view.fork_here` SHALL be available only on an item with a forkable cursor, as `session-cursors` says.

#### Scenario: Key of the fork
- **WHEN** the configuration changes no key and the viewer is open on an item with a forkable cursor
- **THEN** the key `f` runs `view.fork_here`

#### Scenario: Letter f in the viewer search
- **WHEN** the viewer is open, the search input has the focus and the user types `f`
- **THEN** the search text is `f`
- **AND** `lott` sends no `session/fork`
