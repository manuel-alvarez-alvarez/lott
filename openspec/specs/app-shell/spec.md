# app-shell Specification

## Purpose

The app shell controls the start, the screen and the exit of `lott`.

## Requirements

### Requirement: First screen
`lott` SHALL take the full terminal and draw the main screen when it starts.
While no session is visible, and while the timeline of the visible session has no item, the transcript region SHALL show the first screen.
The first screen SHALL contain the name `lott` and the `lott` version.
Above the first screen SHALL be one quarter of the transcript rows, rounded down, as empty rows.

#### Scenario: Start in a terminal
- **WHEN** the user starts `lott` in a terminal with a valid command line
- **THEN** `lott` switches to the alternate screen
- **AND** the screen contains `lott` and the `lott` version

#### Scenario: First screen at 80 by 24
- **WHEN** the screen has 80 columns and 24 rows, the agent `Claude Code` is connected and its new session has no item
- **THEN** rows 1 to 5 are empty
- **AND** row 6 shows the agent icon in column 1, and `lott`, the version and `Claude Code` from column 4

### Requirement: Terminal size change
`lott` SHALL draw the screen again for the new size when the terminal size changes.
Each region of the main screen SHALL stay inside the new size.

#### Scenario: Terminal shrinks
- **WHEN** the terminal size changes from 100x30 to 60x20
- **THEN** the composer and the footer are inside 60x20
- **AND** no row is wider than 60 columns

### Requirement: Quit key
The action `app.cancel_or_quit` SHALL do the first step of the cancel table that applies, and no other step.
A second `app.cancel_or_quit` within 2 seconds of the last step of the table SHALL run `app.quit`. After each other step, the next `app.cancel_or_quit` SHALL use the table again.
No key other than the keys of `app.cancel_or_quit`, `app.quit` and `edit.delete_forward_or_quit` SHALL quit `lott`.

#### Scenario: Cancel table
- **WHEN** the user presses `Ctrl+C`
- **THEN** `lott` does the step of the first row that applies

| Step | When it applies |
| --- | --- |
| Close the overlay that has the focus | An overlay is open. |
| Interrupt the `!` command and keep the draft | A `!` command of the visible session runs. |
| Clear the draft | The draft is not empty. |
| Leave shell mode | The composer is in shell mode. |
| Interrupt the turn | The visible session is busy. |
| Show `Ctrl+C again to quit` in the footer | Each other case. |

#### Scenario: User presses Ctrl+C
- **WHEN** the draft is empty, no session is busy and the user presses `Ctrl+C` two times within 2 seconds
- **THEN** `lott` exits with status 0

#### Scenario: One Ctrl+C
- **WHEN** the draft is empty, no session is busy and the user presses `Ctrl+C` one time
- **THEN** the footer shows `Ctrl+C again to quit`
- **AND** `lott` continues to run after 3 seconds

#### Scenario: Ctrl+C clears the draft
- **WHEN** no `!` command runs, the draft is `fix the test` and the user presses `Ctrl+C`
- **THEN** the draft is empty
- **AND** `lott` continues to run

#### Scenario: Ctrl+C interrupts a command before the draft
- **WHEN** the `!` command `sleep 60` of the visible session runs, the draft is `fix the test` and the user presses `Ctrl+C`
- **THEN** the command gets the interrupt that the `shell-commands` capability defines
- **AND** the draft is `fix the test`
- **AND** `lott` sends no `session/cancel`

#### Scenario: Ctrl+C interrupts the turn
- **WHEN** the draft is empty, no `!` command runs, the visible session is busy and the user presses `Ctrl+C`
- **THEN** `lott` sends `session/cancel` for the visible session
- **AND** `lott` continues to run

#### Scenario: Slow second Ctrl+C
- **WHEN** the user presses `Ctrl+C`, waits 3 seconds and presses `Ctrl+C` again
- **THEN** `lott` continues to run
- **AND** the footer shows `Ctrl+C again to quit`

#### Scenario: User presses q
- **WHEN** the user presses `q`
- **THEN** `lott` continues to run
- **AND** the draft is `q`

### Requirement: Terminal restore
`lott` SHALL restore the terminal before it exits.
The restored terminal has the primary screen, a visible cursor and the input mode from before the start.
This applies to the quit key, the signals `SIGINT`, `SIGTERM` and `SIGHUP`, and an internal crash.

#### Scenario: Restore after the quit key
- **WHEN** the user quits `lott` with `Ctrl+C`
- **THEN** the terminal has the primary screen, a visible cursor and the earlier input mode

#### Scenario: Restore after SIGINT
- **WHEN** another process sends `SIGINT` to `lott`
- **THEN** `lott` restores the terminal
- **AND** `lott` exits with status 130

#### Scenario: Restore after SIGTERM
- **WHEN** `lott` receives `SIGTERM`
- **THEN** `lott` restores the terminal
- **AND** `lott` exits with status 143

#### Scenario: Restore after SIGHUP
- **WHEN** `lott` receives `SIGHUP`
- **THEN** `lott` restores the terminal
- **AND** `lott` exits with status 129

#### Scenario: Restore after a crash
- **WHEN** an internal error crashes `lott`
- **THEN** `lott` restores the terminal
- **AND** `lott` writes the error message to standard error after the restore
- **AND** the exit status is not 0

### Requirement: Terminal necessary
With a valid command line, `lott` SHALL refuse to start when standard input or standard output is not a terminal.
It SHALL write an error message to standard error and exit with status 1.

#### Scenario: Output goes to a pipe
- **WHEN** the user starts `lott` with a valid command line and standard output on a pipe
- **THEN** `lott` writes an error message to standard error
- **AND** `lott` exits with status 1

### Requirement: Main screen regions
The main screen SHALL have five regions in one column, from the top: the transcript, the live area, the composer, the footer rule and the footer.
The footer SHALL have one row. The footer rule SHALL have one row. The composer SHALL have one rule row and one or more text rows.
The live area SHALL have zero to 8 rows. The transcript SHALL have all rows that the other regions leave, and one row or more.

#### Scenario: Idle session with an empty draft
- **WHEN** the terminal has 80 columns and 24 rows, the session is idle and the draft is empty
- **THEN** the footer is row 24
- **AND** the footer rule is row 23
- **AND** the composer has rows 21 and 22, with its rule in row 21
- **AND** the live area has no row
- **AND** the transcript has rows 1 to 20

#### Scenario: Narrow terminal
- **WHEN** the terminal has 40 columns and 10 rows
- **THEN** the screen shows the transcript, the composer, the footer rule and the footer
- **AND** no row is wider than 40 columns

### Requirement: Live area rows
The live area SHALL show its rows in this order: the status row, the subagent row, the background work row, the plan rows, the queue rows.
A row SHALL show only when its capability has something to show.
When the rows need more than 8 rows, or leave the transcript less than one row, `lott` SHALL remove rows in this order until they fit: plan rows after the first, queue rows after the first, the background work row, the subagent row, the first plan row, the first queue row.

#### Scenario: Order of the rows
- **WHEN** the session is busy, has a plan and has one queued prompt
- **THEN** the status row is above the plan row
- **AND** the plan row is above the queue row

#### Scenario: Short terminal
- **WHEN** the terminal has 10 rows, the session is busy, the plan has 6 open rows and the queue has 3 prompts
- **THEN** the live area shows the status row
- **AND** the transcript has one row or more

### Requirement: Start view
The first screen SHALL show the name of the selected agent, when `lott` knows it, and the state of the connection that the `agent-connection` capability gives.
After the handshake, the first screen SHALL show `Starting session` until the visible session is ready or the session setup fails.
The first screen SHALL show each note that `lott` writes while no session is visible, by the requirement `Marks of notes on each surface`.

#### Scenario: Agent that does not answer the session request
- **WHEN** the agent `Fake Agent` completes the handshake and does not answer `session/new`
- **THEN** the screen shows `Connected`, `Fake Agent` and `Starting session`

#### Scenario: Configuration fault before a session
- **WHEN** the configuration file sets `ui.sparkle = true` and the agent does not answer `initialize`
- **THEN** the first screen shows `! unknown setting ui.sparkle`
- **AND** the first screen does not show `Warning:`

### Requirement: Overlays
Each overlay SHALL be a sheet, with the place, the title and the fact of the overlay table.
A sheet above the composer SHALL cover the rows above the composer rule. A full sheet SHALL also cover the composer. The footer rule and the footer SHALL stay visible.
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

### Requirement: Quit
The action `app.quit` SHALL end `lott` with status 0 after the steps of the `Terminal restore` requirement and of the `Agent shutdown` requirement of `agent-connection`.
When a live session is busy, has a queued prompt or runs a `!` command, `app.quit` SHALL first show a confirmation band with the title `Quit` and the text `Sessions that still work: N`, with the count of those sessions.
In this confirmation of the context `confirm`, `confirm.yes` SHALL quit and `confirm.no` SHALL close it.

#### Scenario: Quit with no work
- **WHEN** no session is busy, no queue has a prompt and the user sends the draft `/quit`
- **THEN** `lott` exits with status 0

#### Scenario: Quit while a session works
- **WHEN** one session that is not visible is busy and the user runs `app.quit`
- **THEN** the screen shows the title `Quit` and `Sessions that still work: 1`
- **AND** the footer shows `Enter quit  Esc stay`
- **AND** `lott` continues to run until the user presses `y` or `Enter`

#### Scenario: Stay
- **WHEN** the confirmation of `app.quit` is open and the user presses `Esc`
- **THEN** the confirmation closes
- **AND** the busy session continues its turn

### Requirement: Lines after the exit
After the terminal restore of an exit with status 0, `lott` SHALL write to standard output the lines that the `sessions` and `transcript` capabilities define for the exit.
`lott` SHALL write nothing else to standard output at the exit.

#### Scenario: No session with a prompt
- **WHEN** the user quits before a prompt was sent
- **THEN** standard output gets no line after the terminal restore

### Requirement: Redraw
The action `app.redraw` SHALL clear the terminal and draw each cell of the screen again.
`app.redraw` MUST NOT change the draft, the scroll position or the state of a session.

#### Scenario: Redraw after stray output
- **WHEN** a different program wrote text on the terminal and the user presses `Ctrl+L`
- **THEN** the screen shows only what `lott` draws
- **AND** the draft is the same as before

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

### Requirement: Sheets
The first row of a sheet SHALL be its title rule: `── `, the title in bold, a space, `─` up to the fact, a space, the fact and ` ──`.
With no fact, `─` SHALL follow `── <title> ` up to the last column. The rule SHALL fill the row from column 0 to the last column, with the role `border`. The fact SHALL have the role `text_dim`.
A sheet SHALL have no other border. Its rows SHALL use the gutter and the text column.
A heading of a group of rows SHALL be in bold with the role `accent`.

#### Scenario: Title rule of the palette
- **WHEN** the screen has 80 columns, the palette lists 54 actions and the filter `ses` matches 9 of them
- **THEN** the title rule starts with `── Commands ` and ends with ` 9 of 54 ──`
- **AND** the title rule is 80 columns wide

#### Scenario: Title rule with no fact
- **WHEN** the screen has 80 columns and the status view opens
- **THEN** the title rule is `── Status ` and then `─` in each column up to column 79

#### Scenario: Title rule in ASCII
- **WHEN** `ui.ascii` is true and the palette opens
- **THEN** the title rule starts with `-- Commands `

### Requirement: Filter of a sheet in the composer row
While a sheet above the composer with a filter text is open, the composer row SHALL show the filter text after the user icon, when the filter text is not empty.
With an empty filter text, the composer row SHALL show the draft, dim. The draft SHALL not change.
The terminal cursor SHALL be on the selected row of the sheet, or at the end of the filter text when no row matches.

#### Scenario: Filter text in the composer row
- **WHEN** the draft is `fix`, the user opens the palette and types `ses`
- **THEN** the composer row shows `ses`
- **AND** after the user closes the palette, the composer row shows `fix`

### Requirement: Selected row
The selected row of a list SHALL have the selection bar `▌` (ASCII `|`) in column 0 with the role `accent`.
Its cells from column 1 to the column before the last SHALL have the roles `selection_background` and `selection_text`.
The bar SHALL be the mark of the selection at each colour depth. No other row of the same list SHALL have a bar in column 0.

#### Scenario: Selected row of the palette
- **WHEN** the palette is open and the user presses `Down` one time
- **THEN** the second row has `▌` in column 0
- **AND** no other row of the palette has `▌` in column 0

### Requirement: Columns of a list
The rows of a list SHALL show their parts in aligned columns.
A column SHALL be as wide as its widest cell in the rows of the list. At least 2 spaces SHALL be between two columns.
The last column of a list SHALL be a fact at the right edge.
When the columns do not fit, the first column SHALL end with `…` (ASCII `...`).

#### Scenario: Columns of the palette
- **WHEN** the palette shows the rows of `session.new` and `session.list`
- **THEN** the slash names of the two rows start in the same column
- **AND** the keys of the two rows end in the same column

### Requirement: Dialog bands
A dialog SHALL show as a band at the end of the transcript region, under the last item, with one empty row before it.
Each row of the band SHALL have the bar `▌` (ASCII `|`) in column 0. The first row SHALL be the title row: the icon in column 1, the title in bold from column 4, and the position fact at the right edge.
The last row of a band SHALL be empty.

#### Scenario: Band of a permission request
- **WHEN** the screen has 80 columns, a permission request with the title `Edit src/parser.rs` opens, and no other request waits
- **THEN** a band row has `▌` in column 0, the permission icon in column 1 and `Permission · Edit src/parser.rs` from column 4
- **AND** that row ends with `1 of 1`

#### Scenario: Band of a confirmation
- **WHEN** the user runs `session.close` on a busy session
- **THEN** a band with the title `Close session` and the text `Close this session? It still works.` shows
- **AND** its bar has the role `border_focus`

### Requirement: Colours of a band
The band of a permission request and of a question SHALL have the bar and the icon in the role `attention`, on `attention_background`. Amber is then the colour of a request only.
The band of each other dialog SHALL have the bar in the role `border_focus`, on `canvas_background`, and SHALL have no icon.

#### Scenario: Colours of a request band
- **WHEN** a custom theme sets `attention = "#ffb02e"` and `attention_background = "#201a10"`, and a question of the agent opens
- **THEN** the bar of the band has the colour `#ffb02e`
- **AND** the cells of the band have the background `#201a10`

### Requirement: Transcript under a band
While a band shows, the transcript SHALL show its end above the band.
The band SHALL take the rows that it needs from the transcript. On a screen of 40 columns and 10 rows, it SHALL use each row above the footer.
The keys SHALL go to the dialog. The scroll actions of the transcript SHALL still work, and SHALL move only the rows above the band.

#### Scenario: Waiting row above the band
- **WHEN** the agent asks for the permission of the last tool call of the timeline, of kind `execute`
- **THEN** the tool row of that tool call is the last row of the transcript above the band

### Requirement: Marks of notes on each surface
Each note that a surface shows outside the transcript SHALL have the mark of its kind from the `Notes` requirement of `transcript`, in column 1, and its text from column 4.
This SHALL apply to the first screen, the agent picker and each sheet.
`lott` MUST NOT write `Warning:` or `Error:` before the text of a note.

#### Scenario: Warning note in the agent picker
- **WHEN** the agent picker shows the warning note `registry index is 3 days old`
- **THEN** the picker shows `!` in column 1 and `registry index is 3 days old` from column 4
- **AND** the picker does not show `Warning:`

### Requirement: Hints of a sheet
While a sheet has the keys, the footer SHALL show its hints by the rule of `status-line`.
A sheet of the contexts `list` and `sessions` SHALL show `<key> run` in the palette and `<key> select` elsewhere for `list.accept`, `<keys> move` for `list.up` and `list.down`, and `<key> close` for `list.cancel`.
A sheet of the context `viewer` SHALL show `<key> close` for `view.close`. The help SHALL show `<keys> scroll` in place of `move`.
`diff-review` gives the hints of the context `review`.

#### Scenario: Hints of the palette
- **WHEN** the configuration changes no key and the palette is open
- **THEN** the footer shows `Enter run  Up Down move  Esc close`

#### Scenario: Hints of the status view
- **WHEN** the configuration changes no key and the status view is open
- **THEN** the footer shows `Esc close`

### Requirement: Popups
A popup SHALL have no title rule. Its rows SHALL use the gutter and the text column, the rule `Selected row` and the rule `Columns of a list`.
The composer rule SHALL stay visible under a popup.

#### Scenario: Slash list
- **WHEN** the draft is `/` and the agent `Fake Agent` offers the command `web`
- **THEN** the popup shows `/web`, its description and `Fake Agent` in three aligned columns
- **AND** the selected row has `▌` in column 0

### Requirement: Titles of the dialogs
Each dialog SHALL have a title on the title row of its band. The title table gives the title and the hints of each dialog that no other capability names.
The hints SHALL show in the footer, by the key rule of `status-line`. A confirmation uses the keys of `confirm.yes` and `confirm.no`.

#### Scenario: Title table
- **WHEN** the configuration changes no key and the dialog of a row of this table shows
- **THEN** the band has the title of the row and the footer shows the hints of the row

| Dialog | Title | Hints |
| --- | --- | --- |
| The confirmation of a restart of the agent | `Restart` | `Enter restart  Esc keep the agent` |
| The confirmation of a logout | `Log out` | `Enter yes  Esc no` |
| The rename input of `sessions` | `Rename session` | `Enter save  Esc cancel` |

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

### Requirement: Footer rule
The footer rule SHALL be `─` in each column from column 0 to the last column, with no label.
It SHALL have the role of the composer rule, by the requirement `Border colour` of `composer`.
The footer rule SHALL show also while a dialog or a child view row replaces the composer.

#### Scenario: Footer rule of an idle session
- **WHEN** the terminal has 80 columns and 24 rows and the composer has the keys
- **THEN** row 23 is `─` in each of the 80 columns
- **AND** row 23 has the role `border_focus`

#### Scenario: Footer rule in shell mode
- **WHEN** the composer is in shell mode
- **THEN** the footer rule has the role `shell`

#### Scenario: Footer rule under a dialog
- **WHEN** a permission dialog is open
- **THEN** the row above the footer is the footer rule
