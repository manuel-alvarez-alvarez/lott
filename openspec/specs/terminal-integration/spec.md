# terminal-integration Specification

## Purpose

The terminal integration capability makes `lott` work with the features of the terminal: the start probes, the keyboard protocol, the mouse, the clipboard, notifications, the title, progress reports, hyperlinks and the suspend action.

## Requirements

### Requirement: Form of the sequences
In this capability, `ESC` is the byte `0x1B` and `BEL` is the byte `0x07`. `CSI` is `ESC [`, `OSC` is `ESC ]` and `ST` is `ESC \`.
`lott` SHALL end each OSC sequence that it writes with `ST`.
`lott` SHALL accept `ST` and `BEL` as the end of an OSC sequence from the terminal.

#### Scenario: End of a written sequence
- **WHEN** `lott` sets the title of the terminal
- **THEN** the sequence that the terminal receives ends with `ESC \`

#### Scenario: Answer that ends with a bell
- **WHEN** the terminal answers the background probe with `OSC 11 ; rgb:ffff/ffff/ffff BEL`
- **THEN** `lott` reads the background colour white

### Requirement: Start probes
Directly after `lott` takes the terminal, it SHALL write each probe of the probe table, in that order.
The last probe SHALL be the device attributes query. Its answer SHALL end the probes.
A probe without an answer at that time SHALL have the default of its row.
`lott` MUST NOT write the program status query when `terminal.program_status` is false.

#### Scenario: Probe table
- **WHEN** `lott` takes the terminal
- **THEN** the terminal receives the query of each row, in this order
- **AND** a row without an answer has its default

| Probe | Query | Answer that shows support | Default |
| --- | --- | --- | --- |
| Extended keyboard protocol | `CSI ? u` | `CSI ? <flags> u` | Not found |
| Synchronized output | `CSI ? 2026 $ p` | `CSI ? 2026 ; <n> $ y` with `<n>` 1, 2 or 3 | Not found |
| Background colour | `OSC 11 ; ? ST` | `OSC 11 ; rgb:<r>/<g>/<b> ST` | No colour |
| Program status | `OSC 7501 ; ? ST` | An OSC sequence that starts with `7501 ; ?` | Not found |
| Device attributes | `CSI c` | `CSI ? <attributes> c` | None |

#### Scenario: Terminal answers only the last probe
- **WHEN** the terminal answers only the device attributes query, after 5 ms
- **THEN** the probes end at that time
- **AND** each other probe has its default

#### Scenario: Synchronized output is not known
- **WHEN** the terminal answers `CSI ? 2026 ; 0 $ y`
- **THEN** synchronized output is not found

### Requirement: Time limit of the probes
The probes SHALL end 100 ms after `lott` wrote them, also when no answer arrived.
`lott` SHALL draw the first screen when the probes end, and MUST NOT wait longer for the terminal.
`lott` SHALL probe one time for each run.

#### Scenario: Terminal that does not answer
- **WHEN** the terminal answers no probe
- **THEN** `lott` draws the first screen 100 ms after it took the terminal, or sooner
- **AND** each probe has its default

### Requirement: Late answers to the probes
`lott` SHALL drop an answer to a probe that arrives after the probes ended.
An answer to a probe MUST NOT reach a text input as text and MUST NOT run an action. This SHALL apply at each time.

#### Scenario: Late background answer
- **WHEN** the terminal answers the background probe 300 ms after the probes ended
- **THEN** the draft is empty
- **AND** the background does not change

### Requirement: Extended keyboard protocol
When the probe found the extended keyboard protocol, `lott` SHALL turn on its flag 1 with `CSI > 1 u`.
`lott` SHALL then tell these keys apart: `shift+enter` and `ctrl+enter` from `enter`, `ctrl+i` from `tab`, and `ctrl+m` from `enter`.
`lott` SHALL turn the flag off with `CSI < u` at each exit and at a suspend.

#### Scenario: Shift and Enter with the protocol
- **WHEN** the terminal has the protocol and sends `CSI 13 ; 2 u`
- **THEN** `lott` runs the action of `shift+enter`
- **AND** no prompt goes to the agent

#### Scenario: Protocol off at the exit
- **WHEN** the terminal has the protocol and the user quits `lott`
- **THEN** the terminal receives `CSI < u` before `lott` exits

### Requirement: Terminal without the extended keyboard protocol
When the probe did not find the protocol, `lott` MUST NOT write `CSI > 1 u`.
`lott` SHALL then read the byte `0x0D` as `enter` and the byte `0x09` as `tab`. This SHALL apply with each modifier that the terminal does not report.
The fallback keys of the capability `keymap` SHALL then give the actions of the keys that the terminal cannot report.

#### Scenario: Shift and Enter without the protocol
- **WHEN** the terminal does not have the protocol and sends the byte `0x0D` for `Shift+Enter`
- **THEN** `lott` runs the action of `enter`

#### Scenario: No flags without support
- **WHEN** the terminal does not answer the keyboard probe
- **THEN** the terminal never receives `CSI > 1 u`

### Requirement: Paste and focus modes
While `lott` owns the screen, bracketed paste SHALL be on (`CSI ? 2004 h`) and focus reporting SHALL be on (`CSI ? 1004 h`).
`lott` SHALL give the text between the paste marks to the text input that has the focus, as one paste.
A key or an escape sequence inside the paste marks MUST NOT run an action.
A focus report MUST NOT reach a text input as text.

#### Scenario: Paste with a line break
- **WHEN** the terminal sends `CSI 200 ~`, the text `a` and a line break and `b`, and `CSI 201 ~`
- **THEN** the draft has the two lines `a` and `b`
- **AND** no prompt goes to the agent

#### Scenario: Focus report
- **WHEN** the terminal sends `CSI O` and then `CSI I`
- **THEN** the draft is empty

### Requirement: Synchronized output
When the probe found synchronized output, `lott` SHALL write `CSI ? 2026 h` before each frame and `CSI ? 2026 l` after it.
When the probe did not find it, `lott` MUST NOT write these sequences.

#### Scenario: Frame with support
- **WHEN** the terminal has synchronized output and the agent sends a message chunk
- **THEN** the terminal receives `CSI ? 2026 h`, the changed cells and `CSI ? 2026 l`, in this order

#### Scenario: Frame without support
- **WHEN** the terminal did not answer the probe and the agent sends a message chunk
- **THEN** the terminal receives no sequence with `2026`

### Requirement: Changed cells only
Each frame SHALL write only the cells that changed since the frame before.
`lott` SHALL write all cells only for these causes: the first frame, `app.redraw`, a change of the terminal size, a change of the theme.
It SHALL also write all cells each time it takes the terminal again.

#### Scenario: One footer change
- **WHEN** only the text of the footer changes
- **THEN** the terminal receives no cell of the transcript

#### Scenario: Redraw action
- **WHEN** the user presses `Ctrl+L`
- **THEN** the terminal receives each cell of the screen

### Requirement: Cursor
The cursor of the terminal SHALL show at the caret of the text input that has the focus.
When a list has the focus, the capability `accessibility` owns the place of the cursor.
`lott` SHALL hide the cursor when no text input and no list has the focus.
The capability `vim-mode` owns the shape of the cursor. Without the vim mode, `lott` MUST NOT change the shape.

#### Scenario: Cursor in the composer
- **WHEN** the draft is `abc` with the caret after `b`
- **THEN** the cursor of the terminal is visible on the cell of `c`

#### Scenario: Cursor in a viewer
- **WHEN** the transcript viewer is open with no search input
- **THEN** the cursor of the terminal is hidden

### Requirement: Suspend
The action `app.suspend` SHALL restore the terminal as for an exit, and SHALL then stop `lott` with the signal `SIGTSTP`.
At the signal `SIGCONT`, `lott` SHALL take the terminal again and SHALL draw the full screen. It SHALL turn on each feature that was on.
`lott` SHALL use the results of the start probes again and MUST NOT probe again.
The draft, the queue and each open dialog SHALL be the same as before the suspend.

#### Scenario: Suspend and resume
- **WHEN** the draft is `fix the test`, the user presses `Ctrl+Z`, and the shell later sends `SIGCONT`
- **THEN** the terminal has the primary screen and a visible cursor while `lott` is stopped
- **AND** after `SIGCONT` the screen shows the draft `fix the test`

#### Scenario: Mouse after a resume
- **WHEN** `ui.mouse` is `on` and `lott` continues after a suspend
- **THEN** the terminal receives the mouse sequences of `ui.mouse = "on"` again

### Requirement: Agent during a suspend
`lott` MUST NOT stop, signal or disconnect the agent process at a suspend.
After `SIGCONT`, `lott` SHALL read each message that the agent wrote during the stop. It SHALL read them in order and SHALL lose none.

#### Scenario: Agent writes while lott is stopped
- **WHEN** `lott` is stopped and the agent sends three message chunks `a`, `b` and `c`
- **THEN** the agent process runs
- **AND** after `SIGCONT` the transcript shows `abc`

### Requirement: Mouse setting
With `ui.mouse = "on"`, `lott` SHALL ask the terminal for button, drag and wheel events: `CSI ? 1002 h` and `CSI ? 1006 h`.
With `wheel`, `lott` SHALL ask for button and wheel events: `CSI ? 1000 h` and `CSI ? 1006 h`. It SHALL ignore each event that is not a wheel event.
With `off`, `lott` MUST NOT ask for mouse events. The terminal then selects text itself.
A mouse event MUST NOT reach a text input as text.

#### Scenario: Mouse off
- **WHEN** `ui.mouse` is `off`
- **THEN** the terminal receives no sequence with `1000`, `1002`, `1003` or `1006`

#### Scenario: Click with the wheel setting
- **WHEN** `ui.mouse` is `wheel` and the user clicks a tool call row
- **THEN** the tool call does not open
- **AND** the draft does not change

### Requirement: Mouse wheel
One step of the wheel SHALL scroll the view under the pointer by 3 rows (reason: it is the common step of terminals and editors).
The views that scroll SHALL be the transcript, a list, a viewer, a dialog and the composer.
A wheel step over a different region, or over a view that is at its end, SHALL have no effect.

#### Scenario: Wheel over the transcript
- **WHEN** the transcript has 100 rows, the view is at the end, and the user turns the wheel up one step over the transcript
- **THEN** the transcript scrolls up by 3 rows

#### Scenario: Wheel over the footer
- **WHEN** the user turns the wheel over the footer
- **THEN** no view scrolls

### Requirement: Mouse click
With `ui.mouse = "on"`, a click of the left button SHALL have the effect of the click table.
A click on a different place and a click of a different button SHALL have no effect.
The key guard of a dialog SHALL also apply to a click.

#### Scenario: Click table
- **WHEN** the user clicks a target of this table with the left button
- **THEN** `lott` does the effect of the row

| Target | Effect |
| --- | --- |
| An option of a dialog | Select the option and answer with it. |
| A row of a list | Select the row and accept it. |
| A tool row, a run row, a child row or a thought row of the transcript | Open the item, or fold it when it is open. |
| A cell of the composer | Move the caret to that cell, or to the end of its line. |
| The mark `↓ N new` of the transcript | Scroll to the end and follow. |

#### Scenario: Click during the key guard
- **WHEN** a permission dialog opened 100 ms before and the user clicks its first option
- **THEN** `lott` sends no answer to the agent

#### Scenario: Click on plain text
- **WHEN** the user clicks an agent message of the transcript
- **THEN** nothing changes

#### Scenario: Click on a run row
- **WHEN** `ui.mouse` is `on` and the user clicks a folded run row two times, with a second between the clicks
- **THEN** the run row is opened after the first click and folded after the second

#### Scenario: Click on a tool row
- **WHEN** `ui.mouse` is `on`, the detail is compact, and the user clicks the tool row of a completed `execute` call with the output lines `l1` to `l3` two times, with a second between the clicks
- **THEN** `l1` to `l3` show under the tool row after the first click
- **AND** no output line shows after the second click

### Requirement: Mouse selection
With `ui.mouse = "on"`, a drag with the left button SHALL select cells of the transcript or of a viewer. The selection SHALL go from the start cell to the pointer.
The selection SHALL show with the roles `selection_background` and `selection_text`. It SHALL stay inside the rows that the view shows.
At the release, `lott` SHALL write the selected text to the clipboard. The next key SHALL clear the selection.

#### Scenario: Drag over two rows
- **WHEN** the user drags from a cell of one transcript row to a cell of the next row and releases the button
- **THEN** the clipboard has the text of the selected cells of the two rows
- **AND** the footer shows `Copied 2 lines` and then ` (` with the clipboard path

#### Scenario: Key after a selection
- **WHEN** a selection shows and the user presses `Down`
- **THEN** no cell shows as selected

### Requirement: Text of a mouse selection
The copied text SHALL have only content: no border, no status mark, no line number, no fold mark and no scroll mark.
A line that `lott` wrapped SHALL be one line in the copied text. `lott` SHALL remove the spaces at the end of each line.

#### Scenario: Wrapped line
- **WHEN** an agent message of one line shows on two screen rows and the user selects the two rows
- **THEN** the clipboard has one line

#### Scenario: Diff with line numbers
- **WHEN** the user selects three rows of a diff that shows line numbers
- **THEN** the clipboard has three lines without the line numbers

### Requirement: Selection with the terminal
While `ui.mouse` is not `off`, the help SHALL show the line `Hold Shift to select text with the terminal`.
`lott` SHALL NOT handle a mouse event that the terminal keeps for its own selection.

#### Scenario: Hint in the help
- **WHEN** `ui.mouse` is `on` and the user opens the help
- **THEN** the help shows `Hold Shift to select text with the terminal`

#### Scenario: No hint with the mouse off
- **WHEN** `ui.mouse` is `off` and the user opens the help
- **THEN** the help does not show `Hold Shift`

### Requirement: Clipboard path
Each copy action of `lott` SHALL write the clipboard on the path that `terminal.clipboard` selects.
`native` SHALL use a clipboard program. `osc52` SHALL use the OSC 52 sequence.
`auto` SHALL use `osc52` when the variable `SSH_CONNECTION` or `SSH_TTY` is set, or when no clipboard program exists. If not, `auto` SHALL use `native`.

#### Scenario: Automatic path over SSH
- **WHEN** `terminal.clipboard` is `auto`, `SSH_TTY` is `/dev/pts/3`, `pbcopy` is in `PATH`, and the user runs `transcript.copy_last`
- **THEN** the terminal receives an OSC 52 sequence
- **AND** `pbcopy` does not start

#### Scenario: Automatic path on a local system
- **WHEN** `terminal.clipboard` is `auto`, no SSH variable is set, and `wl-copy` is in `PATH`
- **THEN** a copy action starts `wl-copy`
- **AND** the terminal receives no OSC 52 sequence

### Requirement: Clipboard program
The clipboard program SHALL be the first of these that is in `PATH`: `pbcopy`, `wl-copy`, `xclip -selection clipboard`, `xsel --clipboard --input`.
`lott` SHALL write the text to the standard input of the program.
With `native` and no such program, a footer message SHALL show `No clipboard program found`.
When the program exits with a status other than 0, a footer message SHALL show `Could not copy: <program> failed`.

#### Scenario: Second program of the list
- **WHEN** `terminal.clipboard` is `native`, `pbcopy` is not in `PATH`, and `wl-copy` and `xclip` are in `PATH`
- **THEN** a copy action starts `wl-copy` with the text on its standard input

#### Scenario: No program
- **WHEN** `terminal.clipboard` is `native` and none of the four programs is in `PATH`
- **THEN** the footer shows `No clipboard program found`

### Requirement: Terminal clipboard
On the path `osc52`, `lott` SHALL write `OSC 52 ; c ; <text in base64> ST`.
When the text has more than 100 000 bytes (reason: terminals cut long OSC sequences), `lott` MUST NOT write the sequence.
A footer message SHALL then show `Too large for the terminal clipboard · use /export`.

#### Scenario: Short text
- **WHEN** the path is `osc52` and the user copies the text `hi`
- **THEN** the terminal receives `OSC 52 ; c ; aGk= ST`

#### Scenario: Text over the limit
- **WHEN** the path is `osc52` and the user copies a text of 100 001 bytes
- **THEN** the terminal receives no OSC 52 sequence
- **AND** the footer shows `Too large for the terminal clipboard · use /export`

### Requirement: Message after a copy
The capability that owns a copy action SHALL own its copy text, such as `Copied 3 lines` or `Copied the URL`.
After each successful clipboard write, `lott` SHALL add ` (<path>)` to the end of that text, and SHALL show the result as a footer message.
`<path>` SHALL be `osc52` or the name of the clipboard program.
The copy text of a mouse selection SHALL be `Copied <n> lines`, or `Copied 1 line` for one line.

#### Scenario: Three lines with the terminal clipboard
- **WHEN** the path is `osc52` and the user selects three lines with the mouse
- **THEN** the footer shows `Copied 3 lines (osc52)`

#### Scenario: One line with a program
- **WHEN** the clipboard program is `pbcopy` and the user selects one line with the mouse
- **THEN** the footer shows `Copied 1 line (pbcopy)`

#### Scenario: Copy text of a different capability
- **WHEN** the clipboard program is `pbcopy` and the user copies the status with `view.copy_item` in the status view
- **THEN** the footer shows `Copied the status (pbcopy)`

#### Scenario: Failed write
- **WHEN** the clipboard program `pbcopy` exits with the status 1 after a copy
- **THEN** the footer shows `Could not copy: pbcopy failed`
- **AND** the footer does not show `Copied`

### Requirement: No text from the clipboard
`lott` MUST NOT read text from the clipboard, and MUST NOT write an OSC 52 query.
Text SHALL come into `lott` only as keys and as a bracketed paste.
The capability `prompt-attachments` owns the read of an image from the clipboard.

#### Scenario: No clipboard query
- **WHEN** the user works in `lott` and pastes a text with the terminal
- **THEN** the terminal receives no sequence `OSC 52 ; c ; ? ST`

### Requirement: Notification events
`lott` SHALL have the three notification events of the event table.
`lott` SHALL send a notification for an event only when `notifications.events` has it.
A turn that the user interrupted SHALL send no notification.
A turn that ends with an error SHALL send `error` and MUST NOT send `turn_end`.

#### Scenario: Event table
- **WHEN** a cause of this table occurs and `notifications.events` has the event of the row
- **THEN** `lott` sends one notification with the message of the row

| Event | Cause | Message |
| --- | --- | --- |
| `turn_end` | A turn of a live session ends without an error | `<session title>: done` |
| `needs_you` | A permission request or a question of a live session opens | `<session title>: needs you` |
| `error` | A turn of a live session ends with an error | `<session title>: error` |
| `error` | The agent process exits while `lott` runs | `<agent name>: exited` |

#### Scenario: Event that is off
- **WHEN** `notifications.events` is `["needs_you"]` and a turn ends
- **THEN** `lott` sends no notification

#### Scenario: Interrupt by the user
- **WHEN** the user interrupts a turn with `Esc` and the turn ends
- **THEN** `lott` sends no notification

### Requirement: Time of a notification
With `notifications.when = "always"`, `lott` SHALL send each notification.
With `unfocused`, `lott` SHALL send a notification only when the last focus report was a loss of the focus.
A terminal that sent no focus report SHALL count as focused.

#### Scenario: Terminal lost the focus
- **WHEN** `notifications.when` is `unfocused`, the terminal sent `CSI O`, and a turn ends
- **THEN** `lott` sends one notification

#### Scenario: Terminal has the focus
- **WHEN** `notifications.when` is `unfocused`, the terminal sent `CSI O` and then `CSI I`, and a turn ends
- **THEN** `lott` sends no notification

#### Scenario: Terminal without focus reports
- **WHEN** `notifications.when` is `unfocused`, the terminal sent no focus report, and a turn ends
- **THEN** `lott` sends no notification

### Requirement: Notification methods
`notifications.method` SHALL select the form of each notification, as the method table shows.
With `off`, `lott` SHALL send no notification.

#### Scenario: Method table
- **WHEN** `lott` sends a notification with the message `Port race: done`
- **THEN** the terminal receives the bytes of the row of the method in effect

| Method | Bytes |
| --- | --- |
| `osc9` | `OSC 9 ; Port race: done ST` |
| `osc777` | `OSC 777 ; notify ; lott ; Port race: done ST` |
| `bell` | `BEL` |
| `off` | None |

### Requirement: Automatic notification method
With `notifications.method = "auto"`, `lott` SHALL select the method from the variable `TERM_PROGRAM`.
`iTerm.app` and `ghostty` SHALL give `osc9`. `WezTerm` SHALL give `osc777`.
Each other value, and no value, SHALL give `bell`.

#### Scenario: Automatic method table
- **WHEN** `notifications.method` is `auto` and `TERM_PROGRAM` has the value of a row
- **THEN** the method is the method of the row

| `TERM_PROGRAM` | Method |
| --- | --- |
| `iTerm.app` | `osc9` |
| `ghostty` | `osc9` |
| `WezTerm` | `osc777` |
| `Apple_Terminal` | `bell` |
| `tmux` | `bell` |
| not set | `bell` |

### Requirement: Notification text
The capability `content-safety` owns the safe form of the session title and of the agent name in a message.
`lott` SHALL cut the message to 100 characters (reason: terminals show one short line).
`lott` SHALL replace each `;` of the message with a space (reason: a `;` starts a new field of an OSC sequence).

#### Scenario: Long title
- **WHEN** the session title has 300 characters and a turn ends with the method `osc9`
- **THEN** the message that the terminal receives has 100 characters

#### Scenario: Title with a field separator
- **WHEN** the session title is `4;3` and a turn ends with the method `osc9`
- **THEN** the terminal receives `OSC 9 ; 4 3: done ST`

#### Scenario: Title with an escape character
- **WHEN** the session title contains the byte `0x1B` and a turn ends
- **THEN** the message that the terminal receives does not contain the byte `0x1B`

### Requirement: Terminal title
With `terminal.title` true, `lott` SHALL save the title with `CSI 22 ; 2 t` when it takes the terminal.
`lott` SHALL then set its title with `OSC 2 ; <title> ST`, and SHALL set it again at each change of the title text.
`lott` SHALL restore the title with `CSI 23 ; 2 t` at each exit and at a suspend.
With `terminal.title` false, `lott` MUST NOT write these sequences.

#### Scenario: Title at the start
- **WHEN** `lott` takes the terminal and no session is visible
- **THEN** the terminal receives `CSI 22 ; 2 t` and then `OSC 2 ; lott ST`

#### Scenario: Title at the exit
- **WHEN** the user quits `lott`
- **THEN** the terminal receives `CSI 23 ; 2 t`

#### Scenario: Title off
- **WHEN** `terminal.title` is false
- **THEN** the terminal receives no `OSC 2` sequence and no `CSI 22 ; 2 t`

### Requirement: Text of the terminal title
The title text SHALL be `<mark> <session title> · lott`, with the separator `·` (ASCII `-`).
`<mark>` SHALL be the session mark of the visible session. With no visible session, the title text SHALL be `lott`.
`lott` SHALL cut the session title to 100 characters, as in a notification.
The capability `content-safety` owns the safe form of the session title.

#### Scenario: Title follows the session
- **WHEN** the visible session has the title `Port race` and its turn starts
- **THEN** the terminal receives `OSC 2 ;`, the session mark of a running session, and ` Port race · lott ST`

#### Scenario: Title follows the visible session
- **WHEN** the user changes the visible session from `Port race` to `Docs`
- **THEN** the terminal receives an `OSC 2` sequence that contains `Docs · lott`

#### Scenario: Escape character in a title
- **WHEN** the session title contains the byte `0x1B`
- **THEN** the title sequence has the one `ESC` of its `OSC` and the one `ESC` of its `ST`, and no other

### Requirement: Progress report
With `terminal.progress` true, `lott` SHALL write `OSC 9 ; 4 ; 3 ST` when the first live session gets the activity `running`.
While one live session or more is `running`, `lott` SHALL write it again each 10 seconds (reason: iTerm2 hides the bar after 15 seconds without a report).
When no live session is `running`, and at each exit and suspend, `lott` SHALL write `OSC 9 ; 4 ; 0 ST`.
With `terminal.progress` false, `lott` MUST NOT write these sequences.

#### Scenario: Turn of 25 seconds
- **WHEN** one turn runs for 25 seconds and then ends
- **THEN** the terminal receives `OSC 9 ; 4 ; 3 ST` three times
- **AND** the terminal then receives `OSC 9 ; 4 ; 0 ST`

#### Scenario: Two sessions
- **WHEN** two live sessions are `running` and one of them becomes `idle`
- **THEN** the terminal does not receive `OSC 9 ; 4 ; 0 ST`

#### Scenario: Progress off
- **WHEN** `terminal.progress` is false and a turn runs
- **THEN** the terminal receives no sequence that starts with `OSC 9 ; 4`

### Requirement: Program status
When `terminal.program_status` is true and the probe found the program status protocol, `lott` SHALL report its state with `OSC 7501 ; <pairs> ST`.
The state SHALL be the first row of the program status table that applies. `lott` SHALL write a report at each change of the state.
Each report SHALL have `app=lott` as its last pair, with `:` between the pairs.
At each exit and at a suspend, `lott` SHALL write `OSC 7501 ; state=clear:app=lott ST`.

#### Scenario: Program status table
- **WHEN** the state of `lott` changes to the first row of this table that applies
- **THEN** the terminal receives `OSC 7501 ; `, the pairs of the row, `:app=lott` and `ST`

| When | Pairs |
| --- | --- |
| A permission request of a live session waits for the user | `state=blocked:kind=permission` |
| A question of a live session waits for the user | `state=blocked:kind=question` |
| A login waits for the user | `state=blocked:kind=auth` |
| A live session is `running` | `state=working` |
| Each other case | `state=idle` |

#### Scenario: Blocked wins over working
- **WHEN** one live session is `running` and a permission request opens in a second live session
- **THEN** the terminal receives `OSC 7501 ; state=blocked:kind=permission:app=lott ST`

#### Scenario: Clear at the exit
- **WHEN** the terminal has the protocol and the user quits `lott`
- **THEN** the terminal receives `OSC 7501 ; state=clear:app=lott ST`

### Requirement: No program status without support
`lott` MUST NOT write a program status report when the probe did not find the protocol.
The same SHALL apply when `terminal.program_status` is false.

#### Scenario: Terminal without the protocol
- **WHEN** the terminal does not answer the program status probe and a turn runs
- **THEN** the terminal receives no report that starts with `OSC 7501 ; state=`

#### Scenario: Setting is off
- **WHEN** `terminal.program_status` is false
- **THEN** the terminal receives no sequence that starts with `OSC 7501`

### Requirement: Hyperlinks
With `ui.hyperlinks = "on"`, `lott` SHALL write each link that the capability `content-safety` permits as an OSC 8 hyperlink.
The form SHALL be `OSC 8 ; id=<id> ; <address> ST`, the text, and `OSC 8 ; ; ST`.
With `off`, `lott` MUST NOT write an OSC 8 sequence.
With `auto`, hyperlinks SHALL be on when the terminal answered one or more of the start probes. If not, they SHALL be off.

#### Scenario: Link in an agent message
- **WHEN** hyperlinks are on and an agent message has the link text `docs` to `https://example.com/docs`
- **THEN** the terminal receives an OSC 8 sequence with `https://example.com/docs` before `docs`
- **AND** the terminal receives `OSC 8 ; ; ST` after `docs`

#### Scenario: Automatic value with a silent terminal
- **WHEN** `ui.hyperlinks` is `auto` and the terminal answers no probe
- **THEN** the terminal receives no OSC 8 sequence

#### Scenario: Automatic value with an answer
- **WHEN** `ui.hyperlinks` is `auto` and the terminal answers only the device attributes query
- **THEN** `lott` writes links as OSC 8 hyperlinks

### Requirement: Hyperlink on more than one row
When the text of a link wraps, `lott` SHALL write the hyperlink on each row with the same `id`.
Two different links SHALL have different `id` values.

#### Scenario: Wrapped link
- **WHEN** hyperlinks are on and the text of one link shows on two rows
- **THEN** the two rows have OSC 8 sequences with the same `id` and the same address

### Requirement: Screen that is too small
On a terminal with fewer than 40 columns or fewer than 10 rows, the screen SHALL show only one centred line: `Terminal too small`.
`lott` SHALL then ignore each key, each paste and each mouse event. The one exception SHALL be the keys of `app.cancel_or_quit`.
The state SHALL stay. When the terminal is large again, the full screen SHALL return with the same draft and the same open views.

#### Scenario: Shrink and grow
- **WHEN** the draft is `abc`, the terminal changes to 30 columns and 8 rows, the user types `x`, and the terminal changes to 80 columns and 24 rows
- **THEN** the screen of 30 columns shows only `Terminal too small`
- **AND** the draft is `abc` on the screen of 80 columns

#### Scenario: Quit on a small screen
- **WHEN** the screen shows `Terminal too small`, the draft is empty, no turn runs, and the user presses `Ctrl+C` two times in 2 seconds
- **THEN** `lott` exits with status 0

#### Scenario: Smallest screen
- **WHEN** the terminal has 40 columns and 10 rows
- **THEN** the screen shows the composer and the footer
- **AND** the screen does not show `Terminal too small`

### Requirement: Terminal that cannot show the screen
`lott` SHALL refuse to start the full screen UI when `TERM` is `dumb`, is empty or is not set. This rule SHALL NOT apply to the screen reader mode.
`lott` SHALL write `This terminal cannot show lott. Use --screen-reader.` to standard error and exit with status 1.
This check SHALL be a part of the terminal check: `lott` MUST NOT change the terminal and MUST NOT start an agent process.

#### Scenario: Dumb terminal
- **WHEN** `TERM` is `dumb` and the user runs `lott -- fake-agent` in a terminal
- **THEN** standard error contains `This terminal cannot show lott. Use --screen-reader.`
- **AND** `lott` exits with status 1
- **AND** no agent process starts

#### Scenario: Dumb terminal with the screen reader mode
- **WHEN** `TERM` is `dumb` and the user runs `lott --screen-reader -- fake-agent` in a terminal
- **THEN** `lott` starts in the screen reader mode

### Requirement: Sequences inside tmux
When the variable `TMUX` is set and not empty, `lott` SHALL wrap four kinds of sequences for passthrough: OSC 52, OSC 9, OSC 777 and OSC 7501.
The wrapped form SHALL be `ESC P tmux ;`, the sequence with each `ESC` written two times, and `ESC \`.
`lott` MUST NOT wrap a different sequence.

#### Scenario: Notification inside tmux
- **WHEN** `TMUX` is set, the method is `osc9`, and `lott` sends the message `a: done`
- **THEN** the terminal receives `ESC P tmux ; ESC ESC ] 9 ; a: done ESC ESC \ ESC \`

#### Scenario: Title inside tmux
- **WHEN** `TMUX` is set and `lott` sets the title
- **THEN** the terminal receives the `OSC 2` sequence without a wrap

### Requirement: Input decoding
`lott` SHALL drop each escape sequence from the terminal that it does not know, as a whole.
No byte of such a sequence SHALL reach a text input as text or run an action.
Without the extended keyboard protocol, `ESC` SHALL be the key `esc` only when no byte follows in 50 ms.
The reason for 50 ms: a sequence arrives as one group of bytes, and a longer wait makes `Esc` slow.

#### Scenario: Unknown sequence
- **WHEN** the terminal sends `CSI 1 ; 2 ; 3 ; 4 ~` and `lott` does not know this sequence
- **THEN** the draft is empty
- **AND** no action runs

#### Scenario: Escape key alone
- **WHEN** the protocol is off, a turn runs, and the terminal sends the byte `ESC` and then nothing for 50 ms
- **THEN** `lott` runs the action of `esc`

#### Scenario: Split arrow key
- **WHEN** the protocol is off and the terminal sends `ESC` and, 10 ms later, `[ A`
- **THEN** `lott` reads the key `up`
- **AND** `lott` does not run the action of `esc`

### Requirement: Restore of each terminal feature
The requirement `Terminal restore` of the capability `app-shell` SHALL also undo each change of the restore table.
This SHALL apply to each exit, to each signal and crash that `app-shell` names, and to a suspend.
`lott` MUST NOT undo a change that it did not make in this run.

#### Scenario: Restore table
- **WHEN** `lott` made the changes of this table and then exits or suspends
- **THEN** the terminal receives the sequence of each row before `lott` exits or stops

| Change | Sequence at the restore |
| --- | --- |
| Extended keyboard flag | `CSI < u` |
| Bracketed paste | `CSI ? 2004 l` |
| Focus reporting | `CSI ? 1004 l` |
| Palette notifications | `CSI ? 2031 l` |
| Mouse events | `CSI ? 1006 l` and `CSI ? 1002 l` or `CSI ? 1000 l` |
| Synchronized output of an open frame | `CSI ? 2026 l` |
| Cursor shape of the vim mode | `CSI 0 SP q` |
| Hidden cursor | `CSI ? 25 h` |
| Title | `CSI 23 ; 2 t` |
| Progress report | `OSC 9 ; 4 ; 0 ST` |
| Program status | `OSC 7501 ; state=clear:app=lott ST` |

#### Scenario: Restore after a crash
- **WHEN** `ui.mouse` is `on` and an internal error crashes `lott`
- **THEN** the terminal receives `CSI ? 1002 l`, `CSI ? 1006 l`, `CSI ? 2004 l`, `CSI ? 1004 l` and `CSI ? 2031 l`

#### Scenario: Nothing to undo
- **WHEN** `ui.mouse` is `off`, `terminal.title` is false, and the user quits `lott`
- **THEN** the terminal receives no mouse sequence and no title sequence

### Requirement: Terminal for a different program
When `lott` gives the terminal to a different program, it SHALL first restore the terminal as for a suspend.
The programs are the external editor and the program of a terminal login. The capabilities `composer` and `authentication` own them.
When that program exits, `lott` SHALL take the terminal again as after `SIGCONT`.

#### Scenario: External editor
- **WHEN** `ui.mouse` is `on` and the user runs `prompt.editor`
- **THEN** the terminal receives `CSI ? 1002 l` and `CSI ? 2004 l` before the editor starts
- **AND** the terminal receives `CSI ? 1002 h` and `CSI ? 2004 h` after the editor exits

### Requirement: Palette notifications
When `lott` takes the terminal, it SHALL set mode 2031 with `CSI ? 2031 h`. The mode asks the terminal for a report each time its colour palette changes.
A terminal that does not know mode 2031 sends no report. `lott` SHALL then behave as before this requirement: the background stays the one that `lott` found at the start.
`lott` MUST NOT query the palette with `OSC 4` or `OSC 10`.

#### Scenario: Mode set at the start
- **WHEN** `lott` takes the terminal
- **THEN** the terminal receives `CSI ? 2031 h`

#### Scenario: Mode reset when the terminal goes back
- **WHEN** `lott` set mode 2031 and the user runs `prompt.editor`
- **THEN** the terminal receives `CSI ? 2031 l` before the editor starts
- **AND** the terminal receives `CSI ? 2031 h` after the editor exits

#### Scenario: Terminal without mode 2031
- **WHEN** the terminal sends no palette report, `ui.background` is `auto` and the probes found the background `dark`
- **THEN** the background stays `dark` for the whole run

#### Scenario: Mode set inside tmux
- **WHEN** `TMUX` is set and `lott` sets mode 2031
- **THEN** the terminal receives `CSI ? 2031 h` without a passthrough wrap

### Requirement: Palette reports
`lott` SHALL read `CSI ? 997 ; 1 n` as a report of a dark palette and `CSI ? 997 ; 2 n` as a report of a light palette.
The requirement `Live background change` of the capability `themes` owns the use of a report. `lott` MUST NOT use the colour of the palette as the canvas.
A palette report MUST NOT reach a text input as text and MUST NOT run an action. This SHALL apply at each time.

#### Scenario: Dark report
- **WHEN** the terminal sends `CSI ? 997 ; 1 n`
- **THEN** `lott` reads a dark palette
- **AND** the draft is empty

#### Scenario: Light report
- **WHEN** the terminal sends `CSI ? 997 ; 2 n`
- **THEN** `lott` reads a light palette
- **AND** the draft is empty

### Requirement: Burst of events
An event waits when `lott` read it and did not apply it.
`lott` SHALL apply all events that wait, in the order of arrival, and then draw one frame for them.
The state and the effects of a burst SHALL be the same as for the same events with a frame between each two.

#### Scenario: Wheel steps in one write
- **WHEN** the terminal has synchronized output, the timeline has 500 rows and the terminal sends 40 wheel up steps over the transcript in one write
- **THEN** the screen shows the transcript 120 rows above the end
- **AND** `lott` writes 4 frames or fewer for the 40 steps

#### Scenario: Click after a wheel step in one write
- **WHEN** `ui.mouse` is `on` and one write has a wheel up step and then a click on the cell where a run row shows after that step
- **THEN** the run row opens

#### Scenario: Key after wheel steps in one write
- **WHEN** one write has 5 wheel up steps over the transcript and then the key `x`
- **THEN** the screen shows the transcript 15 rows above the end
- **AND** the draft is `x`

### Requirement: Wheel steps in a burst
Each wheel step of a burst SHALL scroll by 3 rows, with the clamp at each end applied to that step.
`lott` MUST NOT keep the part of a step that goes past an end.

#### Scenario: Steps past the top
- **WHEN** one write has 100 wheel up steps over a transcript of 60 rows of timeline and a view of 20 rows, and then one wheel down step
- **THEN** the view starts 3 rows below the first row of the timeline

#### Scenario: Change of direction
- **WHEN** the view is at the end of a timeline of 500 rows and one write has 10 wheel up steps and then 4 wheel down steps
- **THEN** the view is 18 rows above the end

#### Scenario: Steps past the end
- **WHEN** the view is 6 rows above the end and one write has 10 wheel down steps
- **THEN** the view is at the end and follows

### Requirement: Frame pacing
A wheel step MUST NOT make `lott` start a frame sooner than 16 ms after the start of the frame before (reason: one frame of a 60 Hz screen).
When 16 ms passed since that start, `lott` MUST NOT wait for more events before it draws.
While events continue to arrive, `lott` SHALL draw a frame at least each 50 ms (reason: a longer time shows as a stop).

#### Scenario: One step after a quiet time
- **WHEN** no frame started for 1 second and the terminal sends one wheel up step and nothing more
- **THEN** the screen shows the transcript 3 rows above the end

#### Scenario: Steps with short times between them
- **WHEN** the terminal has synchronized output, the timeline has 500 rows and the terminal sends 100 wheel up steps, one each 2 ms
- **THEN** `lott` writes no more frames than one for each 16 ms of that time, and one more

#### Scenario: Steps with no pause
- **WHEN** the terminal continues to send wheel up steps with no pause on a long timeline
- **THEN** `lott` writes a frame while the steps still arrive
