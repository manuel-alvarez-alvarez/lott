# accessibility Specification

## Purpose

The accessibility capability owns the switches that make the full screen UI usable for more users, and the screen reader mode: a second front end that prints labelled lines in order on the primary screen.

## Requirements

### Requirement: No animation
With `ui.animations = false`, `lott` MUST NOT draw a moving spinner.
A busy state SHALL then show a still mark: the `in progress` icon of the `icons` capability.
A cell SHALL then change only for these causes: a message of the agent, an input of the user, a new second of an elapsed time.
The end of a footer message SHALL be the one other cause.

#### Scenario: Busy turn without motion
- **WHEN** `ui.animations` is false, a turn runs, and the agent sends nothing for 3 seconds
- **THEN** the only cells that change in these 3 seconds are the cells of the elapsed time

#### Scenario: Busy turn with motion
- **WHEN** `ui.animations` is true, a turn runs, and the agent sends nothing for 3 seconds
- **THEN** the cell of the spinner changes

### Requirement: Elapsed time
Each elapsed time that `lott` shows SHALL be in whole seconds and SHALL change one time for each second.
This SHALL apply at each value of `ui.animations`.

#### Scenario: One update for each second
- **WHEN** a turn runs for 3 seconds
- **THEN** the elapsed time of the turn changes 3 times

### Requirement: ASCII symbols
With `ui.ascii = true`, each symbol that `lott` draws SHALL have its ASCII form. Each capability gives the ASCII form of its symbols.
Each character that `lott` adds to the screen SHALL then be from U+0020 to U+007E.
Agent text and the text of the user SHALL stay as they are.

#### Scenario: Shared ASCII forms
- **WHEN** `ui.ascii` is true and `lott` draws a symbol of this table
- **THEN** the screen shows the ASCII form of the row

| Symbol | ASCII form |
| --- | --- |
| The corners of a border | `+` |
| The horizontal line of a border | `-` |
| The vertical line of a border | `\|` |
| The line `─` of a rule | `-` |
| The bar `▌` of a selection or of a band | `\|` |
| The minus `−` of the diff counts | `-` |
| The focus mark `❯` | `>` |
| The ellipsis `…` | `...` |
| The separator `·` | `-` |
| The dash `—` | `-` |

#### Scenario: Screen with only ASCII
- **WHEN** `ui.ascii` is true, the user sends `hi`, and the agent answers `ok` with one tool call
- **THEN** each character of the screen is from U+0020 to U+007E

#### Scenario: Agent text stays
- **WHEN** `ui.ascii` is true and the agent sends the message `naïve → done`
- **THEN** the transcript shows `naïve → done`

#### Scenario: Permission band in ASCII
- **WHEN** `ui.ascii` is true and a permission request with a diff opens
- **THEN** each row of the band starts with `|` and the title row has `!` in column 1
- **AND** the composer rule is a row of `-`

### Requirement: Colour is never the only signal
Each state that a colour shows SHALL also have a mark, a word or a text style.
Each state of the signal table SHALL have the signal of its row. This SHALL apply at each value of `ui.colors` and in each theme.

#### Scenario: Signal table
- **WHEN** `ui.colors` is `none` and the screen shows a state of this table
- **THEN** the screen shows the signal of the row

| State | Signal without colour |
| --- | --- |
| The status of a tool call, of an Explored row or of a run row | The status icon of the `icons` capability |
| A row of a tool call that waits for the user | `waits for you` and the bar in column 0 |
| The running and the failed tool calls of a run row | The words `running` and `failed` |
| A request of the agent | The bar of the band and the icon of the request |
| The mark of a session | The session mark of the `sessions` table: `!`, `●`, `?`, `✗`, `•` or `○` |
| The state of a child session | The mark of the child state table of `subagents` |
| The status of a plan entry | The entry mark of the `plans` entry table: `□`, `▸`, `✓` or `⊘`, and the line through a cancelled entry |
| An added line of a diff | `+` in the sign column of the line |
| A removed line of a diff | `-` in the sign column of the line |
| The kind of a note | The mark of the kind in column 1: `·` information, `!` warning, `✗` error |
| The severity of a notice | The mark of the note kind of that severity in column 1 |
| The selected option of a permission band | The style reverse |
| The selected row of a list | `▌` in column 0 |
| The field of a form that has the focus | `❯` before the label |
| The button of a form that has the focus | The styles bold and underline |
| A required field of a form | ` *` after the label |
| A field of a form with a fault | The fault text under the field |
| A context use at the warning level | `!` after the number of the context item of the footer |
| A mode that is not the default mode | The name of the mode in the footer |
| The composer has the keys | The terminal cursor in the composer row |
| A link | The style underline |
| A search match | The style reverse |

#### Scenario: Failed tool call without colour
- **WHEN** `ui.colors` is `none`, one tool call completed and one tool call failed
- **THEN** the two tool rows have different status icons

#### Scenario: Selected row without colour
- **WHEN** `ui.colors` is `none` and a list is open with the second row selected
- **THEN** the second row has `▌` in column 0
- **AND** no other row has `▌` in column 0

### Requirement: Real cursor in a text input
The cursor of the terminal SHALL be visible on the caret of the text input that has the focus.
`lott` MUST NOT draw a caret only as a cell with a colour or a style.

#### Scenario: Caret in a form field
- **WHEN** a text field of a form has the focus and holds `ab` with the caret at the end
- **THEN** the cursor of the terminal is on the cell after `b`

### Requirement: Real cursor in a list
When a list or a dialog has the focus, the cursor of the terminal SHALL be visible on its selected row. It SHALL be on the first cell of that row.
When a list has a filter and no row, the cursor SHALL be at the end of the filter text.
`lott` SHALL hide the cursor only when no text input and no row has the focus.

#### Scenario: Cursor follows the selection
- **WHEN** the session list is open and the user presses `Down`
- **THEN** the cursor of the terminal is on the first cell of the newly selected row

#### Scenario: Filter with no row
- **WHEN** the command palette is open and the filter `zzzz` matches no row
- **THEN** the cursor of the terminal is on the cell after `zzzz`

### Requirement: Use at the smallest screen
Each action SHALL be reachable on a screen of 40 columns and 10 rows (reason: a terminal of 80 by 24 at a zoom of 200 % has 40 by 12).
At that size, each overlay and each dialog SHALL use each row above the footer. The footer SHALL show the hints of the view.
A text that is wider than the screen SHALL wrap or end with `…` (ASCII `...`). `lott` MUST NOT need a horizontal scroll.

#### Scenario: Palette at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and the user opens the command palette
- **THEN** the palette covers each row above the footer
- **AND** the user reaches each row with `Down` and runs it with `Enter`

#### Scenario: Permission dialog at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and a permission request with 4 options and a diff of 50 lines opens
- **THEN** the band covers each row above the footer
- **AND** the user reaches each option with `Down`
- **AND** the key `2` answers with the second option after the key guard

### Requirement: No time limit for the user
`lott` MUST NOT end, answer or close a dialog, a form or a picker because time passed.
`lott` MUST NOT need two keys in a fixed time, with the one exception of the second `Ctrl+C` that quits.

#### Scenario: Permission dialog waits
- **WHEN** a permission dialog is open for 60 minutes with no key
- **THEN** the dialog is open
- **AND** `lott` sent no answer to the agent

### Requirement: List of footer messages
`lott` SHALL keep the last 20 footer messages of the run (reason: 20 lines are one screen).
The view of `app.status` SHALL show them under the title `Messages`, the newest first, each with its time as `HH:MM:SS`.
With no message, the view SHALL show `No messages`.

#### Scenario: Message that the user missed
- **WHEN** the footer showed `Copied 3 lines (osc52)` at 14:05:09, the message went away, and the user runs `app.status`
- **THEN** the status view shows `14:05:09 Copied 3 lines (osc52)` under `Messages`

#### Scenario: More than 20 messages
- **WHEN** the footer showed 25 messages
- **THEN** the status view shows the last 20

### Requirement: Screen reader mode
With `ui.screen_reader = true` or the option `--screen-reader`, `lott` SHALL use the screen reader mode in place of the full screen UI.
The screen reader mode SHALL read the same state and SHALL run the same actions as the full screen UI.
The mode SHALL stay for the full run.

#### Scenario: Mode from the option
- **WHEN** the user runs `lott --screen-reader -- fake-agent`
- **THEN** the terminal does not change to the alternate screen
- **AND** the terminal shows the prompt line `> ` after the handshake

#### Scenario: Mode from the setting
- **WHEN** the configuration has `ui.screen_reader = true` and the user runs `lott -- fake-agent`
- **THEN** `lott` starts in the screen reader mode

### Requirement: Output of the screen reader mode
The screen reader mode SHALL write on the primary screen, whole lines in order, each one after the line before.
It MUST NOT use the alternate screen, cursor addressing, borders, colour, text styles, a spinner or the mouse.
The only line that changes in place SHALL be the input line.
`lott` MUST NOT wrap a line. A change of the terminal size SHALL print nothing and SHALL change no printed line.

#### Scenario: Lines in order
- **WHEN** the agent answers a prompt with a message of two paragraphs
- **THEN** the terminal receives the two paragraphs as lines, one after the other
- **AND** the terminal receives no `CSI` sequence that moves the cursor to a different row

#### Scenario: Resize
- **WHEN** the terminal changes from 100 to 60 columns
- **THEN** `lott` writes nothing

### Requirement: Escape sequences in the screen reader mode
In the screen reader mode, `lott` SHALL write no start probe, no title and no hyperlink. It SHALL write no progress report and no program status.
It MUST NOT turn on the extended keyboard protocol, the focus reports or the mouse.
It SHALL turn on bracketed paste, and SHALL turn it off at the exit, when `TERM` is not `dumb`.
With `TERM=dumb`, `lott` SHALL write no escape sequence at all.

#### Scenario: Dumb terminal
- **WHEN** `TERM` is `dumb`, the user runs `lott --screen-reader -- fake-agent`, sends one prompt and quits
- **THEN** the terminal receives no byte `0x1B`

#### Scenario: Usual terminal
- **WHEN** `TERM` is `xterm-256color` and the user runs `lott --screen-reader -- fake-agent`
- **THEN** the terminal receives `CSI ? 2004 h`
- **AND** the terminal receives no OSC sequence

### Requirement: Terminal for the screen reader mode
The screen reader mode SHALL work with `TERM=dumb`.
Standard input and standard output SHALL be a terminal in this mode also. The capability `app-shell` owns that check.

#### Scenario: Output on a pipe
- **WHEN** the user runs `lott --screen-reader -- fake-agent` with standard output on a pipe
- **THEN** `lott` exits with status 1
- **AND** no agent process starts

### Requirement: Labelled items
In the screen reader mode, each timeline item of the visible session SHALL print one time, when it is complete.
It SHALL have the label of the label table.
The table SHALL give the form of each kind: a label on its own line and then the content, or one line with the two.
One empty line SHALL follow each item.

#### Scenario: Label table
- **WHEN** an item of a kind of this table is complete
- **THEN** `lott` prints it with the label of the row

| Item | Label and form |
| --- | --- |
| User message | `You:` and then the text |
| Agent message | `Agent:` and then the paragraphs |
| Thought | `Thought:` and then the text |
| Tool call | The one line `Tool: <title> — <status>` |
| Subagent | The one line `Subagent <title>: <state>` |
| Note | The one line `Note: <text>`, with the word of a warning or error kind |
| Notice | The line `Notice (<severity>): <title>` and then the description |
| Shell command | The line `Shell: <command> — <state>` and then the output |
| Session message | The label of the message and `:`, and then the text |
| Compaction | The line of its status |

#### Scenario: Note line
- **WHEN** `lott` writes a note with the text `The agent changed the mode to plan`
- **THEN** the terminal shows the line `Note: The agent changed the mode to plan`

### Requirement: Prompt of the user in the output
A prompt that goes from the input line directly to the agent MUST NOT print as a `You:` item.
A queued prompt SHALL print as a `You:` item at the time `lott` sends it. A user message that the agent replays SHALL also print as a `You:` item.
When a prompt goes to the queue, `lott` SHALL print `Queued. <n> in the queue.`.

#### Scenario: Direct prompt
- **WHEN** the session is idle and the user types `fix the test` and presses `Enter`
- **THEN** the terminal shows `> fix the test` one time
- **AND** the terminal does not show `You:`

#### Scenario: Queued prompt
- **WHEN** a turn runs, the user sends `then run it`, and the turn ends with `end_turn`
- **THEN** the terminal shows `Queued. 1 in the queue.` at the `Enter`
- **AND** the terminal shows `You:` and `then run it` when `lott` sends the prompt

### Requirement: Agent message by paragraphs
The screen reader mode SHALL print an agent message one paragraph at a time.
A paragraph SHALL print when its end arrives: an empty line, the start of a code block, or the end of the message.
The label `Agent:` SHALL print one time, before the first paragraph of the message.
`lott` MUST NOT print a part of a paragraph.

#### Scenario: Chunks of one paragraph
- **WHEN** the agent sends the chunks `The test `, `fails.` and then a chunk with an empty line and `I fix it`
- **THEN** the terminal shows `Agent:` and the line `The test fails.` after the third chunk
- **AND** the terminal does not show `I fix it` before the end of the message or the next empty line

#### Scenario: End of the turn
- **WHEN** the turn ends and the last paragraph `I fix it` has no empty line after it
- **THEN** the terminal shows `I fix it` before the status line of the turn end

### Requirement: Markdown as plain text
The screen reader mode SHALL print Markdown as plain text, with the forms of the plain text table.
`lott` SHALL remove the marks of emphasis, of headings and of inline code, and SHALL keep their text.

#### Scenario: Plain text table
- **WHEN** an agent message has an element of this table
- **THEN** `lott` prints it in the form of the row

| Element | Printed form |
| --- | --- |
| A heading `## Result` | `Result` on its own line |
| `**bold**`, `*italic*` and inline code | The text without the marks |
| A code block | The line `code:`, the lines of the code without change, and the line `end code` |
| A list item | `- ` and the text. A numbered item keeps its number. |
| A link `[docs](https://example.com)` | `docs (https://example.com)` |
| A table row | The cells with ` \| ` between them |
| A block quote | `Quote: ` and the text |

#### Scenario: Code block
- **WHEN** the agent sends a code block with the language `rust` and the one line `let a = 1;`
- **THEN** the terminal shows the three lines `code:`, `let a = 1;` and `end code`

### Requirement: Tool calls in the screen reader mode
A tool call SHALL print one line, when it gets a final status or the local status `stopped`: `Tool: <title> — <status>`.
`<status>` SHALL be `completed`, `failed`, `stopped` or `cancelled`.
A failed tool call SHALL also print its output, under the 40 line limit of this capability.
A tool call that is open MUST NOT print. A later update that changes a printed status SHALL print the line again with the new status.

#### Scenario: Tool call status table
- **WHEN** the tool call `Read a.rs` gets the status of a row of this table
- **THEN** the terminal shows the line of that row

| Status | Line |
| --- | --- |
| `completed` | `Tool: Read a.rs — completed` |
| `failed` | `Tool: Read a.rs — failed` |
| `cancelled` | `Tool: Read a.rs — cancelled` |
| `stopped` | `Tool: Read a.rs — stopped` |
| `pending`, `in progress` or `paused` | No line |

#### Scenario: Update after stopped
- **WHEN** the terminal shows `Tool: Read a.rs — stopped` and the agent then sends `tool_call_update` with the status `completed`
- **THEN** the terminal shows `Tool: Read a.rs — completed`

#### Scenario: Completed tool call
- **WHEN** the agent sends a tool call with the title `Read src/main.rs`, then the status `in_progress`, then the status `completed`
- **THEN** the terminal shows the one line `Tool: Read src/main.rs — completed`

#### Scenario: Failed tool call
- **WHEN** a tool call with the title `cargo test` fails with the output `error: 2 tests failed`
- **THEN** the terminal shows `Tool: cargo test — failed` and then `error: 2 tests failed`

### Requirement: Long output in the screen reader mode
The screen reader mode SHALL print 40 lines at most of each of these: a diff, the output of a failed tool call, the output of a shell command.
The 40 lines are the diff limit of the full screen UI.
After a cut, `lott` SHALL print `<n> more lines. /full prints all.`.
The command `/full` SHALL print all lines of the last output that `lott` cut. With no such output it SHALL print `Nothing to print.`.

#### Scenario: Output of 100 lines
- **WHEN** a failed tool call has an output of 100 lines
- **THEN** the terminal shows its first 40 lines and `60 more lines. /full prints all.`

#### Scenario: Full output
- **WHEN** `lott` cut an output of 100 lines and the user sends `/full`
- **THEN** the terminal shows all 100 lines

### Requirement: Thoughts in the screen reader mode
The screen reader mode SHALL print a thought only while `transcript.thoughts` is `shown`.
A thought SHALL print when it is complete, with the label `Thought:`.

#### Scenario: Thoughts folded
- **WHEN** `transcript.thoughts` is `folded` and the agent sends a thought and then a message
- **THEN** the terminal does not show `Thought:`
- **AND** the terminal shows `Agent:`

#### Scenario: Thoughts shown
- **WHEN** `transcript.thoughts` is `shown` and the agent sends the thought `Look at the test first` and then a message
- **THEN** the terminal shows `Thought:` and `Look at the test first` before `Agent:`

### Requirement: Notes in the screen reader mode
A note SHALL print as one line: the word of its kind and then its text.
The words SHALL be `Note:` for information, `Note (warning):` for warning and `Note (error):` for error.

#### Scenario: Note kind table
- **WHEN** `lott` writes a note with the text `Port 8080 is busy` and a kind of this table
- **THEN** the terminal shows the line of that row

| Kind | Line |
| --- | --- |
| information | `Note: Port 8080 is busy` |
| warning | `Note (warning): Port 8080 is busy` |
| error | `Note (error): Port 8080 is busy` |

### Requirement: Notices in the screen reader mode
A notice SHALL print the line `Notice (<severity>): <title>`, and then its description as plain text.
`<severity>` SHALL be `info`, `warning` or `error`. An unknown severity SHALL print as `info`.
A notice with no description SHALL print only the first line.

#### Scenario: Notice severity table
- **WHEN** the agent sends `notice` with the `title` `Rate limit`, the `description` `Slow down` and a `severity` of this table
- **THEN** the terminal shows the first line of that row and then `Slow down`

| `severity` | First line |
| --- | --- |
| `info` | `Notice (info): Rate limit` |
| `warning` | `Notice (warning): Rate limit` |
| `error` | `Notice (error): Rate limit` |
| `debug` (unknown) | `Notice (info): Rate limit` |

#### Scenario: Notice with no description
- **WHEN** the agent sends `notice` with the `severity` `info`, the `title` `Synced` and no `description`
- **THEN** the terminal shows the one line `Notice (info): Synced`

### Requirement: Session messages in the screen reader mode
A Session message SHALL print one line with its label and `:`, and then its text as plain text.
The label SHALL be the label of the capability `subagents`. When `senderSessionId` is missing, the sender part SHALL be `From another session`.
The message SHALL print when the turn of the session ends or when the next item starts.

#### Scenario: Session message line table
- **WHEN** a `session_message` with the text `Find the parser` in the timeline of `c1` has the fields of a row, and `s1` has the title `Port race`
- **THEN** the terminal shows the first line of that row and then `Find the parser`

| `senderSessionId` | `recipientSessionId` | First line |
| --- | --- | --- |
| `s1` | `c1` | `From Port race:` |
| `c1` | `s1` | `To Port race:` |
| `s1` | `0123456789abcdef` | `From Port race · To 01234567:` |
| not given | not given | `From another session:` |
| not given | `s1` | `From another session · To Port race:` |
| `c1` | not given | `Session message:` |

### Requirement: Compaction in the screen reader mode
A Compaction item SHALL print the line `Compacting context` when it starts.
When it gets the status `completed`, `failed` or `cancelled`, it SHALL print the line of that status. A completed compaction with a summary SHALL then print `Summary:` and the summary as plain text.
An unknown status SHALL count as in progress and SHALL print no second `Compacting context`.

#### Scenario: Compaction line table
- **WHEN** the compaction `c1` that printed `Compacting context` gets the status of a row of this table
- **THEN** the terminal shows the lines of that row

| Status | Lines |
| --- | --- |
| `completed` with the `summary` `Kept the plan` | `Context compacted`, `Summary:` and `Kept the plan` |
| `completed` with no summary | `Context compacted` |
| `failed` with the `error` `too large` | `Compaction failed: too large` |
| `failed` with no `error` | `Compaction failed` |
| `cancelled` | `Compaction cancelled` |
| `archived` (unknown) | No line |

### Requirement: Shell commands in the screen reader mode
A Shell command item SHALL print when the command ends: the line `Shell: <command> — <state>`, and then the output under the 40 line limit of this capability.
`<state>` SHALL be the end state of the item that the `shell-commands` capability gives. An exit status of 0 SHALL print as `exit 0`.

#### Scenario: Shell state table
- **WHEN** a `!` command ends in a case of this table
- **THEN** the terminal shows the first line of that row

| Command and case | First line |
| --- | --- |
| `ls` with exit status 0 | `Shell: ls — exit 0` |
| `false` with exit status 1 | `Shell: false — exit 1` |
| `sleep 60` that the signal `SIGINT` ended | `Shell: sleep 60 — signal SIGINT` |
| `ls` when the shell program did not start | `Shell: ls — Could not start: <system error>` |

### Requirement: Plan in the screen reader mode
When a turn ends, `lott` SHALL print each plan of the visible session that changed during the turn: the line `Plan:` and then its lines.
An items plan SHALL print one line for each entry: the ASCII mark of the `plans` entry table, a space and the text.
A Markdown plan SHALL print its content as plain text. A plan of an unknown kind SHALL print the one line `Plan of type <type> is not shown`.
`lott` MUST NOT print the plan at a different time, with the exception of the command `/plan`.

#### Scenario: Entry line table
- **WHEN** a printed items plan has the entry `Step` with a status of this table
- **THEN** the terminal shows the line of that row

| Status | Line |
| --- | --- |
| `pending` | `[ ] Step` |
| `in_progress` | `[>] Step` |
| `completed` | `[x] Step` |
| `cancelled` | `[-] Step` |
| `blocked` (unknown) | `[ ] Step` |

#### Scenario: Markdown plan
- **WHEN** a turn ends and a Markdown plan with the content `## Steps` and `1. **Read** the code` changed in it
- **THEN** the terminal shows `Plan:`, `Steps` and `1. Read the code`

#### Scenario: Plan of an unknown kind
- **WHEN** a turn ends and a v2 plan with the `type` `kanban` changed in it
- **THEN** the terminal shows `Plan:` and `Plan of type kanban is not shown`

#### Scenario: Plan at the end of the turn
- **WHEN** the agent sends a plan with `Read the code` completed, `Fix the bug` in progress and `Run the tests` pending, changes it two times, and the turn ends
- **THEN** the terminal shows `Plan:` one time, at the end of the turn
- **AND** the next lines are `[x] Read the code`, `[>] Fix the bug` and `[ ] Run the tests`

#### Scenario: Plan did not change
- **WHEN** a turn ends and no plan changed in it
- **THEN** the terminal does not show `Plan:`

### Requirement: Subagents in the screen reader mode
For each child session of the visible session, `lott` SHALL print the line `Subagent <title>: <state>` at each change of its mark.
`<state>` SHALL be the name of the mark of the child state table of the capability `subagents`, in lower case.
`lott` MUST NOT print the items of a child session in the output of its parent.

#### Scenario: Subagent state table
- **WHEN** the child `Explore` gets the state of a row of this table
- **THEN** the terminal shows the line of that row

| State | Line |
| --- | --- |
| `running` | `Subagent Explore: working` |
| `requires_action` | `Subagent Explore: needs the user` |
| `idle` with the stop reason `error` | `Subagent Explore: failed` |
| `idle` with a different stop reason or with none | `Subagent Explore: idle` |
| `unknown`, `null` or not given | `Subagent Explore: state unknown` |

#### Scenario: Subagent starts and ends
- **WHEN** a subagent with the title `Search the docs` starts and later completes
- **THEN** the terminal shows two lines that start with `Subagent Search the docs: `
- **AND** the terminal shows no message of the child session

### Requirement: Status lines
The screen reader mode SHALL print `Working.` when a turn of the visible session starts.
When the turn ends with `end_turn`, it SHALL print `Done in <time>.`. For each other end, it SHALL print the stop note of the capability `prompt-turn`.
`<time>` SHALL be in words: `<s> seconds` under one minute, and `<m> minutes <s> seconds` from one minute. One unit SHALL have no `s`.
When a request for the user opens in the visible session, `lott` SHALL print `Waiting for you.`.

#### Scenario: Short turn
- **WHEN** a turn of the visible session starts and ends with `end_turn` after 42 seconds
- **THEN** the terminal shows `Working.` at the start
- **AND** the terminal shows `Done in 42 seconds.` at the end

#### Scenario: Long turn
- **WHEN** a turn ends with `end_turn` after 185 seconds
- **THEN** the terminal shows `Done in 3 minutes 5 seconds.`

#### Scenario: Turn that the user interrupted
- **WHEN** the user interrupts a turn and the turn ends with `cancelled`
- **THEN** the terminal shows the stop note as a `Note:` line
- **AND** the terminal does not show `Done in`

### Requirement: Progress in the screen reader mode
A state of progress SHALL print one line at its start, one line at its end, and nothing between them.
This SHALL apply to `Connecting` and to the download of an agent. It SHALL apply to each other state that has a spinner or a counter in the full screen UI.
The fixed texts of the start view and of a failure screen SHALL print as lines, in the same order.

#### Scenario: Connection
- **WHEN** the user runs `lott --screen-reader -- fake-agent` and the agent `Fake Agent` answers `initialize` after 5 seconds
- **THEN** the terminal shows the line `Connecting` one time
- **AND** the terminal then shows a line with `Connected` and `Fake Agent`

#### Scenario: Start failure
- **WHEN** the user runs `lott --screen-reader -- no-such-program`
- **THEN** the terminal shows lines with `Agent failed to start`, `no-such-program` and the system error

### Requirement: Input line
The screen reader mode SHALL read the input on one line with the prompt `> `.
The line SHALL have these keys: a character inserts, `Backspace` deletes, `Left`, `Right`, `Home` and `End` move, `Up` and `Down` read the prompt history, `Enter` sends.
The vim mode, the popups, the chips and the suggestions SHALL be off. The key map of the full screen UI SHALL be off.
A footer message of the full screen UI SHALL print as one line.

#### Scenario: Send a prompt
- **WHEN** the user types `fix the test` and presses `Enter`
- **THEN** `lott` sends `session/prompt` with one text block `fix the test`

#### Scenario: History
- **WHEN** the user sent `fix the test` before, the input line is empty, and the user presses `Up`
- **THEN** the input line shows `> fix the test`

#### Scenario: Key of the full screen key map
- **WHEN** the user presses `Ctrl+P`
- **THEN** no palette opens and nothing prints

### Requirement: Input of more than one line
`Enter` on a line that ends with `\` MUST NOT send. `lott` SHALL replace the `\` with a line break and SHALL continue the input on a new line.
The prompt of that line SHALL be `more> `.
A line break in a paste SHALL also add a line break and continue the input, and MUST NOT send.

#### Scenario: Two lines
- **WHEN** the user types `first\`, presses `Enter`, types `second` and presses `Enter`
- **THEN** the second input line has the prompt `more> `
- **AND** `lott` sends one prompt with the two lines `first` and `second`

#### Scenario: Paste of two lines
- **WHEN** the user pastes the two lines `a` and `b`
- **THEN** `lott` sends nothing
- **AND** the input has the two lines `a` and `b`

### Requirement: Output during input
While the input line has text, `lott` SHALL hold each new output line (reason: a screen reader cannot follow output that mixes with typed text).
`lott` SHALL print the held lines, in order, as soon as the input line is empty: after the user sends, or after the user clears the line.
The bell of this capability MUST NOT wait.

#### Scenario: Agent writes while the user types
- **WHEN** the user typed `also` and the agent completes a paragraph
- **THEN** the terminal does not show the paragraph
- **AND** the terminal shows the paragraph after the user presses `Enter`

#### Scenario: Request while the user types
- **WHEN** the user typed `also` and a permission request opens
- **THEN** the bell rings at once
- **AND** the request prints after the input line is empty

### Requirement: Mentions and shell commands in the input
At the submit, each word `@<path>` that names an existing file SHALL become a mention of that file. A word that names no file SHALL stay text.
An input that starts with `!` SHALL run the rest as a shell command of the capability `shell-commands`.
When the command ends, `lott` SHALL print the `Shell:` item with its output, under the 40 line limit.

#### Scenario: Mention of a file
- **WHEN** the file `src/main.rs` exists and the user sends `explain @src/main.rs and @nothing`
- **THEN** the prompt has a mention of `src/main.rs`
- **AND** the prompt has the text `@nothing`

#### Scenario: Shell command
- **WHEN** the user sends `!echo hi`
- **THEN** no prompt goes to the agent
- **AND** the terminal shows `Shell: echo hi — exit 0` and then `hi`

### Requirement: Actions as slash commands
In the screen reader mode, each action of the client command table SHALL run from the input line.
An action with a slash name SHALL run with that name. Each action SHALL also run with `/<action ID>`.
The text after the name SHALL be the argument. For `/prompt.send_now`, the argument SHALL be the prompt.
An action of the table of actions without effect SHALL print `Not available in the screen reader mode.`.

#### Scenario: Action without a slash name
- **WHEN** two live sessions exist and the user sends `/session.next`
- **THEN** the next live session becomes the visible session

#### Scenario: Actions without effect
- **WHEN** the user sends `/` and the ID of an action of this table
- **THEN** the terminal shows `Not available in the screen reader mode.`

| Action | Reason |
| --- | --- |
| `app.redraw`, `app.palette` | The mode has no screen to draw and no palette. |
| `theme.pick` | The mode has no colour. |
| `transcript.detail_toggle`, `transcript.scroll_up`, `transcript.scroll_down`, `transcript.top`, `transcript.bottom` | The mode has no transcript view. |
| `plan.toggle` | The mode has no live area. |
| `prompt.submit`, `prompt.newline` | `Enter` and `\` do this. |
| `prompt.stash`, `prompt.history_search`, `prompt.accept_suggestion`, `prompt.expand_paste`, `prompt.paste_image` | The mode has no popup, no chip and no suggestion. |

#### Scenario: Send now
- **WHEN** a turn runs and the user sends `/prompt.send_now stop and read the log`
- **THEN** `lott` runs `prompt.send_now` with the prompt `stop and read the log`

### Requirement: Help and agent commands in the screen reader mode
The command `/help` SHALL print one line for each action that has an effect in this mode: the command and the description.
It SHALL also print the lines for `/commands`, `/full`, `/decline` and `/cancel`.
The command `/commands` SHALL print one line for each agent command of the visible session: `/<name>` and the description. With none, it SHALL print `The agent has no commands.`.
An agent command SHALL go to the agent as a prompt, as in the full screen UI.

#### Scenario: Help list
- **WHEN** the user sends `/help`
- **THEN** the terminal shows a line that starts with `/sessions` and a line that starts with `/session.next`
- **AND** the terminal shows no line for `app.palette`

#### Scenario: Agent commands
- **WHEN** the agent offers the command `web` with the description `Search the web` and the user sends `/commands`
- **THEN** the terminal shows `/web Search the web`

### Requirement: Views as printed text
In this mode, each command of the printed view table SHALL print the data of its view as lines.
The footer, the live area and the viewers MUST NOT exist in this mode.

#### Scenario: Printed view table
- **WHEN** the user sends a command of this table
- **THEN** `lott` prints the text of the row

| Command | Printed text |
| --- | --- |
| `/status` | The status lines of this capability, and the list of footer messages |
| `/transcript` | Each item of the visible session again, with its label |
| `/find <text>` | Each line of the transcript that contains the text, or `No match.` |
| `/plan` | The plan lines, or `No plan.` |
| `/diff` | Each file change of the session as a path line and plain `+` and `-` lines, or `No changes.` |
| `/queue` | The queued prompts as a menu, or `The queue is empty.` |
| `/log` | The path of the log file, or `No log file. Start lott with --log <file>.` |

### Requirement: Status command
The command `/status` SHALL print one line for each row of the status line table, in that order.
When `lott` does not have the data of a line, the line SHALL be its label and `not reported`.

#### Scenario: Status line table
- **WHEN** the user sends `/status`
- **THEN** the terminal shows each line of this table

| Line | Example |
| --- | --- |
| `Agent: <agent name>` | `Agent: Fake Agent` |
| `Session: <session title>` | `Session: Port race` |
| `Mode: <name>` | `Mode: plan` |
| `Model: <name>` | `Model: not reported` |
| `Thought level: <name>` | `Thought level: high` |
| `Context: <used> of <size> tokens (<n> %)` | `Context: 52000 of 200000 tokens (26 %)` |
| `Cost: <amount> <currency>` | `Cost: 0.42 USD` |
| `Queue: <n> prompts` | `Queue: 0 prompts` |
| `Plan: <done> of <total> entries completed` | `Plan: 1 of 3 entries completed` |

#### Scenario: Agent that reports nothing
- **WHEN** the agent reported no config option, no use data and no plan, and the user sends `/status`
- **THEN** the terminal shows `Mode: not reported`, `Model: not reported`, `Context: not reported`, `Cost: not reported` and `Plan: not reported`

### Requirement: Menus
In the screen reader mode, each picker, list and dialog SHALL print as a menu: its text lines, then one line `<n>. <text>` for each choice, with numbers from 1.
The last line SHALL be `Select with a number, then Enter. 0 cancels.`. The prompt of a menu SHALL be `Number: `.
A number of the menu SHALL select that choice. `0` SHALL close the menu with the effect of `Esc` in the full screen UI.
For a different number, `lott` SHALL print `Enter a number from 0 to <n>.` and SHALL wait.

#### Scenario: Mode picker
- **WHEN** the session has the modes `default` and `plan` and the user sends `/mode`
- **THEN** the terminal shows `1. default`, `2. plan` and `Select with a number, then Enter. 0 cancels.`
- **AND** the answer `2` asks the agent for the mode `plan`

#### Scenario: Number that is not in the menu
- **WHEN** a menu has 2 choices and the user answers `7`
- **THEN** the terminal shows `Enter a number from 0 to 2.`
- **AND** the menu stays open

#### Scenario: Cancel a menu
- **WHEN** the mode menu shows and the user answers `0`
- **THEN** `lott` sends no request to the agent

### Requirement: Long menus and row actions
A menu SHALL print 20 choices at a time (reason: a longer list is hard to follow by ear). With more choices, it SHALL print `<n> more. Press Enter for more.`, and an empty answer SHALL print the next 20.
An answer that is no number and no slash command SHALL filter the choices. `lott` SHALL then print the menu again.
When a row of a list has two actions or more, its selection SHALL print a second menu with these actions.

#### Scenario: Session list of 45 rows
- **WHEN** the session list has 45 rows and the user sends `/sessions`
- **THEN** the terminal shows the choices 1 to 20 and `25 more. Press Enter for more.`
- **AND** an empty answer shows the choices 21 to 40

#### Scenario: Filter a menu
- **WHEN** the session menu shows and the user answers `port`
- **THEN** the terminal shows a new menu with only the sessions that contain `port`

#### Scenario: Actions of a queued prompt
- **WHEN** the queue has two prompts, the user sends `/queue` and answers `2`
- **THEN** the terminal shows a menu with the actions of the queue for the second prompt

### Requirement: Permission requests in the screen reader mode
A permission request of the visible session SHALL print its title, then its subject, then its options as a menu.
The options SHALL have the names and the order of the agent.
A diff SHALL print as a path line and plain `+` and `-` lines, under the 40 line limit.
With more than one open request, `lott` SHALL show one request at a time, with `Request <i> of <n>` before the title.
The answer `0` SHALL interrupt the turn, and the request SHALL get the outcome `cancelled`.

#### Scenario: Request with a diff
- **WHEN** the agent sends `session/request_permission` with the title `Edit src/main.rs`, a diff of 3 lines, and the options `Allow` and `Reject`
- **THEN** the terminal shows `Edit src/main.rs`, the 3 diff lines, `1. Allow` and `2. Reject`
- **AND** the terminal shows `Waiting for you.`

#### Scenario: Long diff
- **WHEN** the diff of a request has 100 lines
- **THEN** the terminal shows 40 diff lines and `60 more lines. /full prints all.`

#### Scenario: Cancel a request
- **WHEN** a permission menu shows and the user answers `0`
- **THEN** `lott` sends `session/cancel`
- **AND** `lott` answers the request with the outcome `cancelled`

### Requirement: Input while a request waits
While a menu of a request waits, a number SHALL answer it and a slash command SHALL run as usual.
`lott` MUST NOT send or queue a different text as a prompt at that time.

#### Scenario: Text in place of a number
- **WHEN** a permission menu with 2 options waits and the user sends `yes`
- **THEN** no prompt goes to the agent and no prompt goes to the queue
- **AND** the request stays open

#### Scenario: Slash command during a request
- **WHEN** a permission menu waits and the user sends `/status`
- **THEN** the terminal shows the status lines
- **AND** the request stays open

### Requirement: Forms in the screen reader mode
A form SHALL ask one field at a time, with the prompt `Answer: `.
For each field, `lott` SHALL print the label, the description and the choices with numbers. It SHALL print `(required)` for a required field and `Default: <value>` for a default.
An empty answer SHALL keep the default.
After the last field, `lott` SHALL send the answers.

#### Scenario: Two fields
- **WHEN** the agent asks a form with the required text field `Name` and the choice field `Colour` with `red` and `blue` and the default `blue`
- **THEN** the terminal shows `Name`, `(required)` and the prompt `Answer: `
- **AND** after the answer `Ada`, the terminal shows `Colour`, `Default: blue`, `1. red` and `2. blue`
- **AND** after an empty answer, `lott` sends the form with `Ada` and `blue`

### Requirement: Form answer that is not valid
For an empty answer to a required field without a default, `lott` SHALL print `This field is required.` and SHALL ask again.
For a number that is not a choice of the field, `lott` SHALL print `Enter a number from 1 to <n>.` and SHALL ask again.
For each other answer that the field does not permit, `lott` SHALL print the cause and SHALL ask again. The capability `elicitation` owns the cause texts.
`lott` MUST NOT send a form with an answer that is not valid.

#### Scenario: Required field with an empty answer
- **WHEN** the form asks the required field `Name` with no default and the user gives an empty answer
- **THEN** the terminal shows `This field is required.`
- **AND** the form asks `Name` again

#### Scenario: Number that is not a choice
- **WHEN** the form asks the field `Colour` with the choices `1. red` and `2. blue`, and the user answers `5`
- **THEN** the terminal shows `Enter a number from 1 to 2.`
- **AND** `lott` sends no answer to the agent

### Requirement: End of a form
While a form asks a field, the command `/decline` SHALL end the form with the answer that declines it.
The command `/cancel` SHALL end the form with the answer that cancels it.
Outside a form, the two commands SHALL print `No form is open.`.
A field with more than one possible choice SHALL take the numbers with spaces between them.

#### Scenario: Decline a form
- **WHEN** a form asks its second field and the user sends `/decline`
- **THEN** `lott` answers the request of the agent with the action `decline`
- **AND** the form asks no more fields

#### Scenario: Cancel command without a form
- **WHEN** no form is open and the user sends `/cancel`
- **THEN** the terminal shows `No form is open.`

#### Scenario: Two choices
- **WHEN** a field permits more than one of the choices `1. a`, `2. b` and `3. c`, and the user answers `1 3`
- **THEN** the value of the field is `a` and `c`

### Requirement: Bell
In the screen reader mode, `lott` SHALL write one `BEL` each time it starts to wait for the user.
The causes SHALL be a permission request, a question and a login.
`lott` SHALL write one `BEL` when a turn ends, and one when the agent exits.
`lott` MUST NOT write a second `BEL` for the same cause.

#### Scenario: Bell for a request
- **WHEN** a permission request opens
- **THEN** the terminal receives one byte `0x07`

#### Scenario: Bell when the agent exits
- **WHEN** the agent process exits while `lott` runs
- **THEN** the terminal receives one byte `0x07`

### Requirement: Bell settings
`notifications.events` SHALL select the bells of the screen reader mode, with the events of the capability `terminal-integration`.
`needs_you` SHALL be the bell for the user. `turn_end` and `error` SHALL be the bells for the end of a turn and for the exit of the agent.
With `notifications.method = "off"`, no bell SHALL ring. Each other method SHALL give the bell.
`notifications.when` SHALL have no effect in this mode (reason: the mode has no focus reports).

#### Scenario: Bell at the end of a turn
- **WHEN** `notifications.method` is `osc9` and a turn ends with `end_turn`
- **THEN** the terminal receives one byte `0x07`
- **AND** the terminal receives no OSC sequence

#### Scenario: Bell is off
- **WHEN** `notifications.events` is `["needs_you"]` and a turn ends
- **THEN** the terminal receives no byte `0x07`

### Requirement: Sessions in the screen reader mode
The command `/sessions` SHALL print the session list as a menu. A number SHALL make that session the visible session.
`lott` MUST NOT print the items of a live session that is not the visible session.
When such a session gets a request for the user, `lott` SHALL print `Session <title> needs you.`. When its turn ends, `lott` SHALL print `Session <title> is done.`.

#### Scenario: Other session ends a turn
- **WHEN** the live session `Port race` is not the visible session and its turn ends
- **THEN** the terminal shows `Session Port race is done.`
- **AND** the terminal shows no agent message of `Port race`

#### Scenario: Other session needs the user
- **WHEN** a permission request opens in the live session `Port race`, which is not the visible session
- **THEN** the terminal shows `Session Port race needs you.`
- **AND** the terminal shows no menu for that request

### Requirement: Change of the visible session
When a session becomes the visible session, `lott` SHALL print `Session <title>.`.
`lott` SHALL then print each item that it did not print before, from the last user message of the timeline.
For the items before that message that it did not print, `lott` SHALL print the one line `<n> earlier items. /transcript prints all.`.
`lott` SHALL then print each request of that session that waits for the user.

#### Scenario: Switch to a session with a request
- **WHEN** the session `Port race` has an open permission request and the user selects it in the session menu
- **THEN** the terminal shows `Session Port race.`
- **AND** the terminal then shows the menu of the request

#### Scenario: Stored session with a long history
- **WHEN** the user opens a stored session whose replay has 30 items, and its last user message is item 28
- **THEN** the terminal shows `27 earlier items. /transcript prints all.`
- **AND** the terminal shows the items 28 to 30 with their labels

### Requirement: Interrupt and quit in the screen reader mode
`Ctrl+C` SHALL use the layers of the capability `app-shell`.
While a `!` command runs, it SHALL interrupt the command and keep the line. Else, with text in the input line, it SHALL clear the line. With an empty line and a busy turn, it SHALL interrupt the turn.
In each other case it SHALL print `Press Ctrl+C again to quit.`, and a second `Ctrl+C` in 2 seconds SHALL quit `lott`.
The keys of `edit.delete_forward_or_quit` on an empty input line SHALL quit `lott`.

#### Scenario: Clear the line
- **WHEN** the input line has `abc`, no `!` command runs, a turn runs, and the user presses `Ctrl+C`
- **THEN** the input line is empty
- **AND** `lott` sends no `session/cancel`

#### Scenario: Interrupt a command before the line
- **WHEN** the `!` command `sleep 60` runs, the input line has `abc`, and the user presses `Ctrl+C`
- **THEN** the process group of the command gets `SIGINT`
- **AND** the input line is `abc`

#### Scenario: Interrupt a turn
- **WHEN** the input line is empty, no `!` command runs, a turn runs, and the user presses `Ctrl+C`
- **THEN** `lott` sends `session/cancel`
- **AND** `lott` continues to run

#### Scenario: Quit with two keys
- **WHEN** the input line is empty, no turn runs, and the user presses `Ctrl+C` two times in 2 seconds
- **THEN** the terminal shows `Press Ctrl+C again to quit.` after the first key
- **AND** `lott` exits with status 0 after the second key

### Requirement: Same behaviour in the two front ends
Each rule that is not about the screen SHALL be the same in the two front ends: the screen reader mode and the full screen UI.
This includes the protocol behaviour, the queue, the sessions and the permission rules.
For one state and one user action, the two front ends SHALL send the same messages to the agent.

#### Scenario: Same permission answer
- **WHEN** the agent sends `session/request_permission` with the options `allow-1` of the kind `allow_once` and `reject-1` of the kind `reject_once`
- **THEN** the answer `1` in the screen reader mode sends the outcome `selected` with `optionId` `allow-1`
- **AND** the key `1` in the full screen UI sends the same response

#### Scenario: Same queue rule
- **WHEN** a turn runs in the screen reader mode, the user sends `next`, and the turn ends with an error
- **THEN** `lott` does not send the queued prompt

### Requirement: Wording of the screen reader mode
The screen reader mode SHALL keep its own texts: its labels, its status lines, its menus and its prompts.
It MUST NOT print a text that only the look of the full screen UI has: the welcome text and the hint row of the first screen, the words of an Explored row or of a run row, the lead line of a band, a hint of the footer and the text of the composer row.
It SHALL print each tool call as its own line, and no Explored row and no run row, at each detail level.

#### Scenario: Start in the screen reader mode
- **WHEN** the user runs `lott --screen-reader -- fake-agent` and the agent `Fake Agent` answers `initialize`
- **THEN** the terminal shows a line with `Connected` and `Fake Agent`
- **AND** the terminal shows no line with `Write a request.`

#### Scenario: Run in the screen reader mode
- **WHEN** the agent sends two completed tool calls `Read a.rs` and `Read b.rs` in the screen reader mode
- **THEN** the terminal shows `Tool: Read a.rs — completed` and `Tool: Read b.rs — completed`
- **AND** the terminal shows no line with `Explored`

#### Scenario: Quiet detail in the screen reader mode
- **WHEN** `transcript.detail` is `quiet` and the agent sends two completed edits `Edit a.rs` and `Edit b.rs` in the screen reader mode
- **THEN** the terminal shows `Tool: Edit a.rs — completed` and `Tool: Edit b.rs — completed`
- **AND** the terminal shows no line with `Edited 2 files`
