## MODIFIED Requirements

### Requirement: Permission request
A permission request SHALL belong to the session that the agent names.
In v1 it SHALL also belong to the tool call of its `toolCall` field.
Before the request shows, `lott` SHALL apply the tool call data of the request to that tool call, as an update.
A request for an unknown tool call ID SHALL make the tool call.

#### Scenario: Request for an unknown tool call
- **WHEN** the agent sends `session/request_permission` with `toolCall` `{"toolCallId":"t9","title":"Write a.txt","kind":"edit"}` and sent no update for `t9` before
- **THEN** the transcript shows a run row that ends with `○ waits for you`
- **AND** the band shows `Write a.txt`

#### Scenario: Request changes the title
- **WHEN** the tool call `t1` has the title `Terminal` and the agent sends a request with `toolCall` `{"toolCallId":"t1","title":"rm -rf build"}`
- **THEN** the tool row of `t1` and the band show `rm -rf build`

### Requirement: Permission dialog
A permission request SHALL show as a dialog when two conditions are true.
The conditions are: the main screen shows the session of the request or an ancestor of it, and no other dialog is open.
The dialog SHALL be a band of the `app-shell` capability, and SHALL take the keys in the context `dialog`.
In each other case the request SHALL wait.

#### Scenario: Request of the visible session
- **WHEN** the agent sends `session/request_permission` for the visible session and no dialog is open
- **THEN** the dialog shows as a band at the end of the transcript
- **AND** the composer row shows `Answer the request above`
- **AND** the keys go to the context `dialog`

#### Scenario: Request while a confirmation is open
- **WHEN** a confirmation dialog is open and the agent sends `session/request_permission` for the visible session
- **THEN** the confirmation stays open
- **AND** the permission dialog shows after the confirmation closes

### Requirement: Title line of the dialog
The title row of the band SHALL have the permission icon and the title `Permission · ` and the title of the request, in bold.
The title SHALL be that of the tool call, by the title rule of the capability `tool-calls`. For a v2 request the title SHALL be the `title` of the request.
The title SHALL wrap and MUST NOT be cut. The position fact `1 of N` SHALL be at the right edge of the first row of the title.

#### Scenario: Title of the tool call
- **WHEN** the agent sends a request for a tool call with the title `Write a.txt`
- **THEN** the title row of the band shows `Permission · Write a.txt`

#### Scenario: Long title
- **WHEN** the screen is 60 columns wide and the title of the tool call is a command of 200 characters
- **THEN** the band shows all 200 characters on 4 rows or more
- **AND** the title does not end with `…`

### Requirement: Subject of the request
Under the lead line the band SHALL show the subject of the request, after one empty row. The subject SHALL be the first of this list that the request has:

- Each diff of the tool call.
- The command of a v2 `command` subject, or the command of a display terminal of the tool call.
- The text content of the tool call.

With none of them the band SHALL show no subject.

#### Scenario: Edit with a diff
- **WHEN** the agent sends a request whose `toolCall` has a diff for `/work/a.rs` that changes `old` to `new`, and the session directory is `/work`
- **THEN** the band shows `a.rs`, `- old` and `+ new` under the lead line

#### Scenario: Diff and text
- **WHEN** the `toolCall` of a request has a diff and a text content item `Apply the patch`
- **THEN** the band shows the diff
- **AND** the band does not show `Apply the patch`

#### Scenario: Only text content
- **WHEN** the `toolCall` of a request has only the text content item `Delete 3 branches`
- **THEN** the band shows `Delete 3 branches` under the lead line

#### Scenario: No subject
- **WHEN** the `toolCall` of a request has only `toolCallId` and `title`
- **THEN** the option rows follow the lead line, after one empty row

### Requirement: Subject limit
The subject SHALL take no more rows than half of the screen height, rounded down.
When the subject has more lines, its last row SHALL be `… +N lines · <key> full request`. N SHALL be the number of lines that do not show.
The key SHALL be the key in effect for `permission.full_view`.

#### Scenario: Long diff
- **WHEN** the screen has 24 rows and the subject is a diff that shows as 50 lines
- **THEN** the subject takes 12 rows: 11 lines of the diff and `… +39 lines · Ctrl+F full request`

#### Scenario: Changed key
- **WHEN** the configuration binds `permission.full_view` to `ctrl+e` in the context `dialog` and the subject is cut
- **THEN** the last row of the subject ends with `Ctrl+E full request`

### Requirement: Option rows
Under the subject, after one empty row, the band SHALL show one row for each option, in the order of the agent.
A row SHALL show from column 4 the key of the option, two spaces and the name of the option. The key SHALL be the letter key of the option when it has one, and its digit if not. An option after the ninth with no letter SHALL show no key.
The key SHALL have the role `attention`. The name SHALL be the text that the agent sent. It SHALL wrap and MUST NOT be cut.

#### Scenario: Three options
- **WHEN** the agent sends a request with the options `Yes` of kind `allow_once`, `Yes, and don't ask again for npm commands` of kind `allow_always` and `No` of kind `reject_once`
- **THEN** the band shows the rows `y  Yes`, `a  Yes, and don't ask again for npm commands` and `n  No`, in this order
- **AND** the row `y  Yes` is the selected row

#### Scenario: Order of the agent
- **WHEN** the agent sends the options `Reject`, `Allow always` and `Allow`, in this order, each of the unknown kind `_custom`
- **THEN** the rows show `1  Reject`, `2  Allow always` and `3  Allow`

### Requirement: Hint row
While the band of a request has the keys, the footer SHALL show its hints: `<key> answer`, `<key> full request` and `<key> interrupt`, for `list.accept`, `permission.full_view` and `app.interrupt`.
The title row SHALL show `1 of N`. N SHALL count the open request, and each permission request and question that waits for this view.
A footer with hints that do not fit SHALL drop hints by the rule of the capability `status-line`.

#### Scenario: One request
- **WHEN** the configuration changes no key, one permission request is open and no request waits
- **THEN** the footer shows `Enter answer  Ctrl+F full request  Esc interrupt`
- **AND** the title row of the band ends with `1 of 1`

#### Scenario: Three requests
- **WHEN** the agent sends three permission requests for the visible session
- **THEN** the title row of the first band ends with `1 of 3`

### Requirement: Letter keys
Each of the actions `permission.allow_once`, `permission.allow_always`, `permission.reject_once` and `permission.reject_always` SHALL answer with the option of its kind.
The action SHALL work only when exactly one option has that kind.
When two or more options have the kind, the key SHALL have no effect and their rows SHALL show their digit in place of a letter.
An option of an unknown kind SHALL have no letter. The letter of a row SHALL be the key in effect for its action.

#### Scenario: One option for each kind
- **WHEN** a dialog shows `Yes` of kind `allow_once` and `No` of kind `reject_once`, and the user presses `n` after the key guard
- **THEN** `lott` answers with the option `No`

#### Scenario: Three options of one kind
- **WHEN** a dialog shows `Yes, manually approve edits` of kind `allow_once`, three options of kind `allow_always` and `No, keep planning` of kind `reject_once`
- **THEN** the rows 1 and 5 show `y` and `n`, and the rows 2 to 4 show `2`, `3` and `4`
- **AND** the key `a` sends no response

#### Scenario: Unknown kind
- **WHEN** a v2 request has the option `Allow for this session` of kind `allow_session`
- **THEN** its row shows its digit and no letter
- **AND** the digit of its row answers with it

#### Scenario: Changed letter key
- **WHEN** the configuration binds `permission.allow_once` to `o` in the context `dialog`, and a request has the option `Yes` of kind `allow_once`
- **THEN** the row shows `o  Yes`

### Requirement: Full view
The action `permission.full_view` SHALL show the request on all rows above the footer: the title row, the whole subject and the full detail of the tool call.
The option rows SHALL stay at the bottom of the band.
The same action, and `app.interrupt`, SHALL go back to the band. The footer SHALL then show the hint `<key> back` for `app.interrupt`, by the key rule of `status-line`.
A change to or from the full view MUST NOT start the key guard again.

#### Scenario: Open the full view
- **WHEN** the subject of a dialog is a diff of 50 lines on a screen of 24 rows, and the user presses `Ctrl+F`
- **THEN** the diff shows above the option rows with no `… +39 lines` row
- **AND** the footer shows `Esc back`

#### Scenario: Changed key of the way back
- **WHEN** the configuration has `[keys.global]` with `"app.interrupt" = ["ctrl+q"]` and the full view shows
- **THEN** the footer shows `Ctrl+Q back`
- **AND** `Ctrl+Q` shows the band again

#### Scenario: Esc in the full view
- **WHEN** the full view shows and the user presses `Esc`
- **THEN** the dialog shows
- **AND** `lott` sends no `session/cancel`

#### Scenario: Raw input in the full view
- **WHEN** the tool call of the request has `rawInput` `{"command":"rm -rf build"}` and the user opens the full view
- **THEN** the full view shows `Input` and `"command": "rm -rf build"`

### Requirement: Views over a dialog
While a dialog is open, the actions of the `global` context SHALL work: the transcript scroll, the viewer, the session list and the palette.
While an overlay is open, the dialog SHALL be set aside: the overlay has the keys, and the composer row shows `A request waits. Close this view to answer.`.
This SHALL apply also to a request that arrives while an overlay is open.
When the overlay closes, the dialog SHALL show and get the keys, with a new key guard.

#### Scenario: Viewer over a dialog
- **WHEN** a dialog shows `Yes` with the letter `y`, the user presses `F3` and then `y`
- **THEN** the viewer copies its item
- **AND** `lott` sends no response to the request
- **AND** the composer rows show `A request waits. Close this view to answer.`

#### Scenario: Back to the dialog
- **WHEN** a dialog is set aside under the viewer, and the user closes the viewer with `q` and presses `1` after 100 ms
- **THEN** the dialog shows
- **AND** `lott` sends no response

#### Scenario: Session list over a dialog
- **WHEN** a dialog is open and the user presses `F2`
- **THEN** the session list opens and takes the keys

#### Scenario: Request that arrives under an overlay
- **WHEN** the session list is open, a request arrives for the visible session, and the user closes the list and presses `1` after 100 ms
- **THEN** the composer rows show `A request waits. Close this view to answer.` while the list is open
- **AND** the dialog shows after the list closes
- **AND** `lott` sends no response

### Requirement: Dialog on a small screen
On a short screen the subject SHALL give up its rows first, down to the one row `… +N lines · <key> full request`.
The title row and the option rows SHALL always show, and the footer SHALL show the hints.
When the option rows still do not fit, the option list SHALL scroll. The selected option SHALL always be in view.

#### Scenario: Smallest screen with a diff
- **WHEN** the screen has 40 columns and 10 rows, and the agent sends a request with 3 options and a diff that shows as 30 lines
- **THEN** the band shows the title row, a row that starts with `… +30 lines` and the 3 option rows
- **AND** the footer shows the hints of the band

#### Scenario: More options than rows
- **WHEN** the screen has 10 rows, a dialog has 12 options and the user presses `Down` 11 times
- **THEN** the row of option 12 is in view and is the selected row

### Requirement: Answer
When the user answers, `lott` SHALL send the response with the outcome `selected` and the ID of the option.
`lott` SHALL close the band and SHALL record the outcome on the tool call of the request, when it has one.
The next request that waits for this view SHALL show. With no such request, the composer SHALL show again.

#### Scenario: Answer on the wire
- **WHEN** the agent sends a request with the JSON-RPC ID 7 and the option `Yes` with `optionId` `allow-once`, and the user presses `1` after the key guard
- **THEN** `lott` sends the response for ID 7 with the result `{"outcome":{"outcome":"selected","optionId":"allow-once"}}`
- **AND** the dialog closes

#### Scenario: Next request
- **WHEN** two requests wait and the user answers the first
- **THEN** the band of the second request shows with `1 of 1` on its title row

### Requirement: Withdrawn request
A request SHALL end with no answer from the user in three cases: the agent sends `$/cancel_request` for it, the turn of its session ends, or its session closes.
An open band of that request SHALL close, and the footer SHALL show `The agent withdrew the request`.
A request that waited SHALL leave the queue with no message.
The capabilities `acp-v1` and `acp-v2` own the response on the wire.

#### Scenario: Agent cancels the request
- **WHEN** the dialog of the request with the JSON-RPC ID 7 is open and the agent sends `$/cancel_request` with `requestId` 7
- **THEN** the dialog closes
- **AND** the footer shows `The agent withdrew the request`

#### Scenario: Turn ends with an open request
- **WHEN** a dialog is open in v1 and the agent answers `session/prompt` with `stopReason` `end_turn`
- **THEN** the dialog closes
- **AND** the footer shows `The agent withdrew the request`

#### Scenario: Request that waited
- **WHEN** the title row of the band shows `1 of 2` and the agent sends `$/cancel_request` for the request that waits
- **THEN** the title row shows `1 of 1`
- **AND** the footer does not show `The agent withdrew the request`

### Requirement: Locations in the dialog
When the subject is not a diff, the band SHALL show each location of the tool call above the subject, after the lead line and one empty row.
Each location SHALL be one line, by the location rule of the capability `tool-calls`.
These lines SHALL count as lines of the subject.

#### Scenario: Delete with a location
- **WHEN** the session directory is `/work` and the `toolCall` of a request has the title `Delete file`, no content and the location `/work/src/old.rs`
- **THEN** the band shows `src/old.rs` under the lead line

### Requirement: Subjects of a v2 request
A v2 request SHALL show its `description` as Markdown, on the rows after the lead line, or after the title row when it has no lead line.
A `tool_call` subject SHALL be applied and shown as the `toolCall` of a v1 request.
A `command` subject SHALL show the lines `$ <command>` and `in <cwd>`.
A request with no subject, or with a subject of an unknown type, SHALL show only the title row and the description.

#### Scenario: Command subject
- **WHEN** a v2 agent sends a request with `title` `Run a command`, `description` `Needs **network**` and a `command` subject with `command` `npm install` and `cwd` `/work`
- **THEN** the band shows `Permission · Run a command`, the lead line, `Needs network` with `network` in bold, `$ npm install` and `in /work`, in this order

#### Scenario: No subject
- **WHEN** a v2 agent sends a request with `title` `Use the network` and no `subject`
- **THEN** the band shows `Permission · Use the network` and then the option rows
- **AND** the band shows no lead line

#### Scenario: Unknown subject
- **WHEN** a v2 agent sends a request with `title` `Open a port` and a subject of the type `network`
- **THEN** the band shows `Permission · Open a port` and then the option rows

#### Scenario: Tool call subject
- **WHEN** a v2 agent sends a request with a `tool_call` subject whose `toolCall` has `toolCallId` `t3` and a diff
- **THEN** the timeline has the tool call `t3`
- **AND** the band shows the diff

## ADDED Requirements

### Requirement: Lead line of the dialog
Under the title row the band SHALL show the lead line: the agent name, ` asks to ` and the phrase of the kind of the tool call, and a full stop.
A v2 request with a `command` subject SHALL use the phrase of `execute`. A v2 request with no `tool_call` subject and no `command` subject SHALL have no lead line.
The order of the band SHALL be: the title row, the lead line, the description of a v2 request, the locations, the subject and the option rows.

#### Scenario: Lead line table
- **WHEN** the agent `Claude Code` asks for the permission of a tool call of a kind of this table
- **THEN** the lead line is the line of its row

| Kind | Lead line |
| --- | --- |
| `edit` | `Claude Code asks to change a file.` |
| `delete` | `Claude Code asks to delete a file.` |
| `move` | `Claude Code asks to move a file.` |
| `read` | `Claude Code asks to read a file.` |
| `search` | `Claude Code asks to search the files.` |
| `execute` | `Claude Code asks to run a command.` |
| `fetch` | `Claude Code asks to fetch a page.` |
| Each other kind | `Claude Code asks to use a tool.` |

### Requirement: Selected option
The row of the selected option SHALL have the plane `selection_background` from column 3 to the column before the last, with the name in bold.
At the colour depth `none`, the plane SHALL draw as the style reverse, by the rule `No colour` of `themes`.

#### Scenario: Selected option without colour
- **WHEN** `ui.colors` is `none`, a band shows the options `Yes` and `No`, and the user presses `Down`
- **THEN** the row of `No` has the style reverse
- **AND** the row of `Yes` does not have it

### Requirement: Diff only in the band
While the band of a request shows the diff of a tool call, the transcript MUST NOT show the lines of that diff.
When the run of that tool call is open, its tool row SHALL show no diff until the request ends.
The reason is that one diff in two places makes the user read it two times.

#### Scenario: Open run during a request
- **WHEN** the user opened the run of a tool call, and a permission request for that tool call with a diff of 3 lines opens
- **THEN** the screen shows the 3 lines of the diff one time, in the band
