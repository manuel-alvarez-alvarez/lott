## MODIFIED Requirements

### Requirement: Permission request
A permission request SHALL belong to the session that the agent names.
In v1 it SHALL also belong to the tool call of its `toolCall` field.
Before the request shows, `lott` SHALL apply the tool call data of the request to that tool call, as an update.
A request for an unknown tool call ID SHALL make the tool call.

#### Scenario: Request for an unknown tool call
- **WHEN** the agent sends `session/request_permission` with `toolCall` `{"toolCallId":"t9","title":"Write a.txt","kind":"edit"}` and sent no update for `t9` before
- **THEN** the transcript shows a tool row with `Write a.txt` that ends with `○ waits for you`
- **AND** the band shows `Write a.txt`

#### Scenario: Request changes the title
- **WHEN** the tool call `t1` has the title `Terminal` and the agent sends a request with `toolCall` `{"toolCallId":"t1","title":"rm -rf build"}`
- **THEN** the tool row of `t1` and the band show `rm -rf build`

### Requirement: Diff only in the band
While the band of a request shows the diff of a tool call, the transcript MUST NOT show the lines of that diff.
The tool row of that tool call SHALL show no diff until the request ends. After the request, the diff SHALL show under the tool row again.
The reason is that one diff in two places makes the user read it two times.

#### Scenario: Open run during a request
- **WHEN** a permission request for an `edit` tool call with a diff of 3 lines opens
- **THEN** the screen shows the 3 lines of the diff one time, in the band

#### Scenario: Diff after the answer
- **WHEN** the user answers a permission request of an `edit` tool call with a diff of 3 lines, with an option of kind `allow_once`
- **THEN** the 3 lines of the diff show under the tool row of the tool call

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
- **THEN** the full view shows `Input` and `command: rm -rf build`
