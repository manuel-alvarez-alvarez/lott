## ADDED Requirements

### Requirement: Column of the dialog hints
The hints of a band, of a dialog and of the status row of the viewer SHALL start in column 1, the column of the hints of the footer.
The reason is that the hints stay in one place when a dialog opens or closes.

#### Scenario: Hints of the quit band
- **WHEN** the configuration changes no key and the confirmation of `app.quit` shows
- **THEN** the last row of the screen starts with ` Enter quit  Esc stay`
- **AND** column 0 of the last row is empty

#### Scenario: Hints of a permission band
- **WHEN** the configuration changes no key and one permission request is open
- **THEN** the last row of the screen starts with ` Enter answer`

## MODIFIED Requirements

### Requirement: Gutter and text column
Columns SHALL count from 0. Columns 0 to 2 of the transcript, the live area, the composer and each sheet SHALL be the gutter.
Column 0 SHALL hold only a bar or the plane of a user message. Column 1 SHALL hold the icon of the row. Text SHALL start in column 4 and end in the column before the last.
`lott` SHALL write nothing in the last column (reason: some terminals wrap or hide a glyph there), except the plane and the half rows of a user message.

#### Scenario: Text column at 80 columns
- **WHEN** the screen has 80 columns and the agent sends a message of 200 characters with no line break
- **THEN** each row of the message has its text in columns 4 to 78
- **AND** column 79 of each row is empty

#### Scenario: Gutter of a user message
- **WHEN** the user sends the prompt `hi`
- **THEN** the row of the message has the user icon in column 1 and `hi` from column 4

#### Scenario: Plane in the last column
- **WHEN** the screen has 80 columns and the user sends the prompt `hi`
- **THEN** column 79 of the row of the message holds a space with the background of `user_background`
- **AND** column 79 of the half row above it holds `▄`

### Requirement: Facts at the right edge
A fact of a row, such as a time, a duration, a status or a count, SHALL end in the column before the last column.
At least 2 columns SHALL be between the text and the fact.
When the text and the fact do not fit, the text SHALL end with `…` (ASCII `...`). The fact SHALL stay.

#### Scenario: Time of a user message
- **WHEN** the screen has 80 columns and the user sends the prompt `fix the failing parser test` at 14:02
- **THEN** the row of the message ends with `14:02` in columns 74 to 78

#### Scenario: Long text and a fact
- **WHEN** the screen has 40 columns and a tool row has a title of 100 characters and the fact `✓ 4.3s`
- **THEN** the row shows the start of the title with `…`, and `✓ 4.3s` in columns 33 to 38

### Requirement: Look of the live area
Each row of the live area SHALL use the gutter and the text column.
The status row SHALL have the spinner in column 1 in the role `accent`. The sending row and the queue rows SHALL have the user icon in column 1 in the role `text_dim`.
The row `Queue paused` SHALL have no icon, with the role `warning`.
The plan row, the subagent row and the background work row SHALL have no icon, a label in the role `text` and the rest in the role `text_dim`.

#### Scenario: Live area of a busy turn
- **WHEN** the visible session is `running` for 8 seconds with no open tool call, and has the plan row `Plan 2/4 ▸ Run the tests`
- **THEN** the status row has the spinner in column 1 and `Working · 8s` from column 4
- **AND** in the plan row, `Plan` has the role `text` and `2/4 ▸ Run the tests` has the role `text_dim`

#### Scenario: Paused queue in the live area
- **WHEN** the queue of the visible session is paused and has the prompt `a`
- **THEN** the row `Queue paused` has an empty gutter and the role `warning`
- **AND** the queue row `a` has the user icon in column 1

### Requirement: Transcript under a band
While a band shows, the transcript SHALL show its end above the band.
The band SHALL take the rows that it needs from the transcript. On a screen of 40 columns and 10 rows, it SHALL use each row above the footer.
The keys SHALL go to the dialog. The scroll actions of the transcript SHALL still work, and SHALL move only the rows above the band.

#### Scenario: Waiting row above the band
- **WHEN** the agent asks for the permission of the last tool call of the timeline, of kind `execute`
- **THEN** the tool row of that tool call is the last row of the transcript above the band

### Requirement: Overlays
Each overlay SHALL be a sheet, with the place, the title and the fact of the overlay table.
A sheet above the composer SHALL cover the rows above the composer rule. A full sheet SHALL also cover the composer. The footer SHALL stay visible.
At most one overlay SHALL be open. When an action opens an overlay while a different overlay is open, the open overlay SHALL close first.
A popup SHALL show directly above the composer rule and SHALL cover at most 8 rows of the transcript.

#### Scenario: Second overlay
- **WHEN** the session list is open and the user presses `F3`
- **THEN** the transcript viewer is open
- **AND** the session list is closed

#### Scenario: Footer under an overlay
- **WHEN** the transcript viewer is open
- **THEN** the last row of the screen is the footer

#### Scenario: Overlay table
- **WHEN** the overlay of a row of this table opens on a screen of 80 columns and 24 rows
- **THEN** it shows in the place of its row, with the title and the fact of its row on its title rule

| Overlay | Place | Title | Fact |
| --- | --- | --- | --- |
| Command palette | Above the composer | `Commands` | The count of the list |
| Help | Above the composer | `Keys` | The key of `app.help`, `or` and `?` |
| Session list | Above the composer | The header of the `sessions` capability | The scope of the list |
| Subagent list | Above the composer | `Subagents` | The count of the list |
| Theme picker | Above the composer | `Theme` | The count of the list |
| Agent picker | Above the composer | `Agents` | The count of the list |
| Config list | Above the composer | `Options` | The count of the list |
| Value picker | Above the composer | The name of the option | The count of the list |
| Queue | Above the composer | `Queue` | The count of the list |
| History search | Above the composer | `History` | The count of the list |
| Login view | Above the composer | `Log in to <agent name>` | None |
| Status view | Full | `Status` | None |
| Protocol log | Full | `Protocol log` | The section in view: `Messages` or `Agent error output` |
| Plan view | Full | `Plan` | None |
| Diff review | Full | `Changes that the agent reported` | `<N> files`, or `1 file` |
| Transcript viewer | Full | `Transcript` | `item <n> of <total>` |

### Requirement: Content of the first screen
The first screen SHALL show these rows, from column 4, with one empty row between two parts:

- The title row: `lott <version>`, the agent name when `lott` knows it, and the working directory, with `  ·  ` between them. The agent icon SHALL be in column 1.
- The welcome text of the first screen table.
- The hint row of the first screen table, with three spaces between two hints.
- The state rows of the requirement `Start view`.

#### Scenario: First screen table
- **WHEN** the configuration changes no key, the home directory is `/home/ana`, the run starts in `/home/ana/work/app`, and the session of the agent `Claude Code` has a mode option and no item
- **THEN** the first screen shows each row of this table, in this order

| Part | Row |
| --- | --- |
| Title row | `lott <version>  ·  Claude Code  ·  ~/work/app` |
| Welcome text | `Write a request. The conversation comes first; select an item with F3 to see all its detail.` |
| Hint row | `? keys   Ctrl+P commands   @ files   ! shell   Shift+Tab mode` |

#### Scenario: Changed key on the first screen
- **WHEN** the configuration binds `transcript.view` to `f9` and `app.palette` to `ctrl+k` in the context `global`
- **THEN** the welcome text has `select an item with F9`
- **AND** the hint row shows `Ctrl+K commands`

#### Scenario: First screen with shell commands turned off
- **WHEN** `shell.enabled` is false and the session has no mode option
- **THEN** the hint row is `? keys   Ctrl+P commands   @ files`

## REMOVED Requirements

### Requirement: Fade in
**Reason**: The user removed the fade-in from the look. No spec has a fade or a shimmer.
**Migration**: Delete the tests of this requirement. Items show their final colours at once.
