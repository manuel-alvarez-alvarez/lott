# app-shell Specification

## Purpose

The app shell controls the start, the screen and the exit of `lott`.

## Requirements

### Requirement: First screen
`lott` SHALL take the full terminal and draw the main screen when it starts.
While no session is visible, the transcript region SHALL show the start view.
The start view SHALL contain the name `lott` and the `lott` version.

#### Scenario: Start in a terminal
- **WHEN** the user starts `lott` in a terminal with a valid command line
- **THEN** `lott` switches to the alternate screen
- **AND** the screen contains `lott` and the `lott` version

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
The main screen SHALL have four regions in one column, from the top: the transcript, the live area, the composer and the footer.
The footer SHALL have one row. The composer SHALL have its border rows and one or more text rows.
The live area SHALL have zero to 8 rows. The transcript SHALL have all rows that the other regions leave, and one row or more.

#### Scenario: Idle session with an empty draft
- **WHEN** the terminal has 80 columns and 24 rows, the session is idle and the draft is empty
- **THEN** the footer is row 24
- **AND** the composer has rows 21 to 23
- **AND** the live area has no row
- **AND** the transcript has rows 1 to 20

#### Scenario: Narrow terminal
- **WHEN** the terminal has 40 columns and 10 rows
- **THEN** the screen shows the transcript, the composer and the footer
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
The start view SHALL show the name of the selected agent, when `lott` knows it, and the state of the connection that the `agent-connection` capability gives.
After the handshake, the start view SHALL show `Starting session` until the visible session is ready or the session setup fails.
The start view SHALL show each note that `lott` writes while no session is visible.

#### Scenario: Agent that does not answer the session request
- **WHEN** the agent `Fake Agent` completes the handshake and does not answer `session/new`
- **THEN** the screen shows `Connected`, `Fake Agent` and `Starting session`

#### Scenario: Configuration fault before a session
- **WHEN** the configuration file sets `ui.sparkle = true` and the agent does not answer `initialize`
- **THEN** the start view shows `unknown setting ui.sparkle`

### Requirement: Overlays
An overlay SHALL cover the transcript and the live area. The footer SHALL stay visible.
At most one overlay SHALL be open. When an action opens an overlay while a different overlay is open, the open overlay SHALL close first.
A popup SHALL show directly above the composer and SHALL cover at most 8 rows of the transcript.
A dialog SHALL replace the composer rows and SHALL take more rows from the transcript when it needs them.

#### Scenario: Second overlay
- **WHEN** the session list is open and the user presses `F3`
- **THEN** the transcript viewer is open
- **AND** the session list is closed

#### Scenario: Footer under an overlay
- **WHEN** the transcript viewer is open
- **THEN** the last row of the screen is the footer

### Requirement: Quit
The action `app.quit` SHALL end `lott` with status 0 after the steps of the `Terminal restore` requirement and of the `Agent shutdown` requirement of `agent-connection`.
When a live session is busy, has a queued prompt or runs a `!` command, `app.quit` SHALL first show the confirmation `Quit? Sessions that still work: N` with the count of those sessions.
In this confirmation of the context `confirm`, `confirm.yes` SHALL quit and `confirm.no` SHALL close it.

#### Scenario: Quit with no work
- **WHEN** no session is busy, no queue has a prompt and the user sends the draft `/quit`
- **THEN** `lott` exits with status 0

#### Scenario: Quit while a session works
- **WHEN** one session that is not visible is busy and the user runs `app.quit`
- **THEN** the screen shows `Quit? Sessions that still work: 1`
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
