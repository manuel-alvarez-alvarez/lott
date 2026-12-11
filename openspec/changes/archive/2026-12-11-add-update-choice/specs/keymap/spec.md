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
| A confirmation: of quit, close, delete, archive, restart and logout, the update choice dialog and the consent dialog of a registry agent, and the login command confirmation | `confirm` |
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

### Requirement: Views with a key guard
The key guard SHALL apply to a permission dialog, a question form, the update choice dialog and the consent dialog of a registry agent, and the login command confirmation. They start a program or come from the agent.
The guard SHALL last 400 ms after the view shows, and SHALL start again each time the view shows.
The key guard MUST NOT apply to each other confirmation, because the user opens it with a key.

#### Scenario: Guard of the consent dialog
- **WHEN** the consent dialog shows and the user presses `Enter` after 100 ms
- **THEN** no download starts
- **AND** the consent dialog stays open

#### Scenario: No guard for a confirmation that the user opens
- **WHEN** the user runs `session.delete` on a stored row and presses `y` 50 ms after the confirmation shows
- **THEN** `lott` sends `session/delete`

#### Scenario: Guard of the update choice dialog
- **WHEN** the update choice dialog shows and the user presses `Enter` after 100 ms
- **THEN** the update choice dialog stays open
- **AND** no consent dialog shows
