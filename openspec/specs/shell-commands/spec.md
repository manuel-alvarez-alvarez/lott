# shell-commands Specification

## Purpose

The shell-commands capability lets the user run a local command with `!`. It owns the shell mode of the composer, the process, the Shell command item and the attached output.

## Requirements

### Requirement: Shell setting
`lott` SHALL offer `!` commands only when `shell.enabled` is true.
With `shell.enabled` false, a typed `!` SHALL be a typed character at each place. `lott` MUST NOT then start a shell command.

#### Scenario: Shell commands turned off
- **WHEN** `shell.enabled` is false, the draft is empty, and the user types `!ls` and presses `Enter`
- **THEN** `lott` sends `session/prompt` with the text `!ls`
- **AND** no local process starts

### Requirement: Start of shell mode
With `shell.enabled` true, a typed `!` in an empty draft SHALL start shell mode.
The `!` MUST NOT go into the draft.
While shell mode is on, the composer SHALL show the label `shell`, as the `composer` capability says.

#### Scenario: Exclamation mark in an empty draft
- **WHEN** the draft is empty and the user types `!` and then `ls`
- **THEN** the draft is `ls`
- **AND** the top border of the composer shows `shell`

#### Scenario: Exclamation mark in a draft with text
- **WHEN** the draft is `wow` and the user types `!`
- **THEN** the draft is `wow!`
- **AND** the top border of the composer does not show `shell`

### Requirement: Where shell mode can start
Shell mode SHALL need a visible session. It SHALL NOT need a connected agent.
With no visible session, a typed `!` in an empty draft SHALL only show the footer message `There is no session`.
A child view has no composer, so a child view SHALL start no shell command.

#### Scenario: No visible session
- **WHEN** no session is visible, the draft is empty and the user types `!`
- **THEN** the footer shows `There is no session`
- **AND** the draft is empty

#### Scenario: Agent exited
- **WHEN** the agent process exited, a session is visible, and the user types `!echo hi` and presses `Enter`
- **THEN** the timeline has a Shell command item `$ echo hi`
- **AND** the item shows the output `hi`

#### Scenario: Child view
- **WHEN** the screen shows a child view and the user types `!ls`
- **THEN** no local process starts

### Requirement: Leave shell mode
`edit.delete_back` in an empty draft SHALL end shell mode.
`app.interrupt` in the composer SHALL end shell mode before each other effect, and SHALL keep the text of the draft.
The start of a command SHALL end shell mode.
For `app.cancel_or_quit`, a draft in shell mode SHALL count as not empty. The clear SHALL also end shell mode.

#### Scenario: Backspace in an empty shell draft
- **WHEN** the composer is in shell mode with an empty draft and the user presses `Backspace`
- **THEN** the top border of the composer does not show `shell`

#### Scenario: Esc keeps the text
- **WHEN** the composer is in shell mode with the draft `ls`, the agent works, and the user presses `Esc`
- **THEN** shell mode is off and the draft is `ls`
- **AND** `lott` sends no `session/cancel`

#### Scenario: Ctrl+C in an empty shell draft
- **WHEN** the composer is in shell mode with an empty draft, no command runs and the user presses `Ctrl+C`
- **THEN** the top border of the composer does not show `shell`
- **AND** the footer does not show `Ctrl+C again to quit`

#### Scenario: Mode after a command starts
- **WHEN** the user types `!ls`, presses `Enter` and then types `hello`
- **THEN** the draft is `hello`
- **AND** the top border of the composer does not show `shell`

### Requirement: Run the draft as a command
In shell mode, `prompt.submit` and `prompt.send_now` SHALL run the text of the draft as a shell command.
They MUST NOT send the draft to the agent or put it in the queue.
The composer SHALL then clear. A paste chip of the draft SHALL go into the command as its text.
A draft that is empty or only white space SHALL start nothing, and shell mode SHALL stay on.

#### Scenario: Run a command
- **WHEN** the user types `!echo hi` and presses `Enter`
- **THEN** a local process runs the command `echo hi`
- **AND** no `session/prompt` goes to the agent
- **AND** the composer is empty

#### Scenario: Empty command
- **WHEN** the composer is in shell mode with an empty draft and the user presses `Enter`
- **THEN** no local process starts
- **AND** the top border of the composer shows `shell`

### Requirement: Composer features in shell mode
In shell mode, `/`, `@` and `?` SHALL be typed characters. No slash popup, no mention popup and no help SHALL open from them.
The placeholder SHALL be `Run a shell command`, and no prompt suggestion SHALL show.
A paste SHALL insert only text or a paste chip. It MUST NOT make a mention chip or an image chip.
`prompt.paste_image` SHALL NOT be available, with the reason `No images in shell mode`.

#### Scenario: Slash in shell mode
- **WHEN** the composer is in shell mode with an empty draft and the user types `/usr/bin/true`
- **THEN** the draft is `/usr/bin/true`
- **AND** no slash popup shows

#### Scenario: At sign in shell mode
- **WHEN** the composer is in shell mode and the user types `git show @`
- **THEN** no mention popup shows

#### Scenario: Dropped file in shell mode
- **WHEN** the composer is in shell mode and the terminal sends a paste with the text `/work/app/src/main.rs` of an existing file
- **THEN** the draft is the text `/work/app/src/main.rs`

#### Scenario: Suggestion in shell mode
- **WHEN** the session has the suggestion `Run the tests` and the user types `!`
- **THEN** the composer shows `Run a shell command` as dim text

### Requirement: Shell history
Each command that starts SHALL be a history entry of the kind `shell` in `history.jsonl`.
A shell draft that `app.cancel_or_quit` clears SHALL also be such an entry.
In shell mode, the history steps and the history search SHALL use only the entries of the kind `shell`.
Outside shell mode they SHALL use no entry of the kind `shell`.

#### Scenario: Entry of a command
- **WHEN** the user runs the command `make test` with `!`
- **THEN** the last line of `history.jsonl` has `"kind": "shell"` and `"text": "make test"`

#### Scenario: Up in shell mode
- **WHEN** the user sent the prompt `fix it` and then ran `!make test`, and now types `!` and presses `Up`
- **THEN** the draft is `make test`

#### Scenario: Up outside shell mode
- **WHEN** the user sent the prompt `fix it` and then ran `!make test`, and now presses `Up` in an empty composer
- **THEN** the draft is `fix it`

### Requirement: Shell mode in the stash
The stash SHALL keep the shell mode of a draft.
A draft that comes back from the stash SHALL have the shell mode that it had.

#### Scenario: Stash a shell draft
- **WHEN** the composer is in shell mode with the draft `make test`, and the user presses `Ctrl+S` two times
- **THEN** shell mode is off and the composer is empty after the first key
- **AND** the draft is `make test` in shell mode after the second key

### Requirement: Shell program
`lott` SHALL run a command as `<shell> -c <text>`, with no change to the text.
The shell SHALL be the value of `SHELL`. When `SHELL` is not set or is empty, the shell SHALL be `/bin/sh`.
The process SHALL have the directory of the run as its working directory, and the environment of `lott`.
`lott` SHALL set no time limit on a command.

#### Scenario: Shell of the user
- **WHEN** `SHELL` is `/bin/zsh` and the user runs `!echo "a b" | wc -w`
- **THEN** the program `/bin/zsh` starts with the two arguments `-c` and `echo "a b" | wc -w`

#### Scenario: No shell variable
- **WHEN** `SHELL` is not set and the user runs `!true`
- **THEN** the program `/bin/sh` starts

#### Scenario: Working directory
- **WHEN** `lott` runs in `/work/app` and the user runs `!pwd`
- **THEN** the output of the item is `/work/app`

### Requirement: Streams and process group
The standard input of the process SHALL be `/dev/null`.
The standard output and the standard error of the process SHALL go to one pipe. The output then keeps its order.
The process SHALL be the leader of a new process group.
No standard stream of the process SHALL be the terminal.

#### Scenario: Command that reads its input
- **WHEN** the user runs `!cat`
- **THEN** the command ends at once with the mark `✓`

#### Scenario: Output and error output
- **WHEN** the user runs `!echo out; echo err >&2; echo end`
- **THEN** the item shows the lines `out`, `err` and `end` in this order

#### Scenario: Command that tests for a terminal
- **WHEN** the user runs `!test -t 1`
- **THEN** the item shows `exit 1`

### Requirement: One command for each session
Each session SHALL run at most one shell command at a time.
A submit in shell mode while a command of the session runs SHALL start nothing.
The footer SHALL then show `A command still runs`, and the draft and shell mode SHALL stay.

#### Scenario: Second command
- **WHEN** the command `sleep 60` runs, and the user types `!ls` and presses `Enter`
- **THEN** the footer shows `A command still runs`
- **AND** the draft is `ls` in shell mode

### Requirement: Commands and the agent
A shell command SHALL NOT depend on the activity of the session.
`lott` SHALL start a command while the agent works. `lott` SHALL send a prompt while a command runs.
A command of a session that is not visible SHALL continue, and its item SHALL continue to update.

#### Scenario: Command during a turn
- **WHEN** the agent works and the user runs `!echo hi`
- **THEN** the item shows the output `hi`
- **AND** the turn of the agent continues

#### Scenario: Prompt during a command
- **WHEN** the command `sleep 60` runs and the user sends the prompt `hello`
- **THEN** `lott` sends `session/prompt` with the text `hello`
- **AND** the command continues to run

### Requirement: Shell command item
At the start of a command, `lott` SHALL add a Shell command item to the timeline of the session.
The first row SHALL show `$ ` and the command, with the colour role `user`. The state of the command SHALL follow.
In compact detail a command of more than one line SHALL show its first line and `…` (ASCII `...`). Full detail SHALL show all its lines.

#### Scenario: Item of a new command
- **WHEN** the user runs `!sleep 60`
- **THEN** the timeline has a new item at its end with the row `$ sleep 60` and a spinner

#### Scenario: Command of two lines
- **WHEN** the user runs a command with the two lines `echo a` and `echo b` in compact detail
- **THEN** the first row of the item shows `$ echo a…`

### Requirement: State of a command
The state of a Shell command item SHALL be the state of the command state table.
A state MUST NOT need colour to be read.

#### Scenario: Command state table
- **WHEN** a command is in a case of this table
- **THEN** the first row of its item shows the state of that row

| Case | State |
| --- | --- |
| The command runs. | A spinner |
| The command ended with exit status 0. | `✓` (ASCII `+`) |
| The command ended with an exit status N that is not 0. | `exit N` |
| A signal ended the command. | `signal <NAME>`, for example `signal SIGKILL` |
| The shell program did not start. | `Could not start: <system error>` |

#### Scenario: Failed command
- **WHEN** the user runs `!false`
- **THEN** the item shows `$ false` and `exit 1`

#### Scenario: Unknown command
- **WHEN** the user runs `!no-such-command-x`
- **THEN** the item shows `exit 127`
- **AND** the output of the item has the error text of the shell

### Requirement: Shell program that does not start
When the shell program cannot start, the item SHALL show `Could not start: <system error>` and no spinner.
Such a command SHALL make no shell chip.

#### Scenario: Shell that does not exist
- **WHEN** `SHELL` is `/no/such/shell` and the user runs `!ls`
- **THEN** the item shows `$ ls` and `Could not start:` with the system error
- **AND** the composer shows no shell chip

### Requirement: Duration of a command
`lott` SHALL measure the time from the start of the process to its end.
A time of 1 second or more SHALL show after the state, in the duration form of the `tool-calls` capability.
A shorter time SHALL NOT show.

#### Scenario: Slow command
- **WHEN** the user runs `!sleep 2` and the command ends
- **THEN** the item shows `✓` and a duration of 2 seconds

#### Scenario: Fast command
- **WHEN** the user runs `!true` and the command ends in less than 1 second
- **THEN** the item shows `✓` and no duration

### Requirement: Output of a command
The item SHALL show the output while the command runs.
In compact detail the item SHALL show the last `shell.output_lines` lines. For N earlier lines it SHALL show `… +N lines` above them.
`transcript.tool_output_lines` SHALL NOT change the output of a command.
In full detail the item SHALL show all kept output.
A command that ended with no output SHALL show `(no output)`.
The `accessibility` capability owns the output in the screen reader mode.

#### Scenario: Live output
- **WHEN** the user runs `!echo one; sleep 5; echo two`
- **THEN** the item shows `one` and a spinner before the command ends

#### Scenario: Long output in compact detail
- **WHEN** `shell.output_lines` is 5 and a command writes the 12 lines `l1` to `l12`
- **THEN** the item shows `… +7 lines` and then `l8` to `l12`
- **AND** the item does not show `l7`

#### Scenario: Long output in full detail
- **WHEN** the detail is compact, a command wrote the 12 lines `l1` to `l12` and the user runs `transcript.detail_toggle`
- **THEN** the item shows `l1` to `l12`

#### Scenario: Silent command
- **WHEN** the user runs `!true`
- **THEN** the item shows `(no output)`

#### Scenario: Setting for the output of a command
- **WHEN** `shell.output_lines` is 3 and a command writes the 12 lines `l1` to `l12`
- **THEN** the item shows `… +9 lines` and then `l10` to `l12`

#### Scenario: Setting of the tool calls at zero
- **WHEN** `transcript.tool_output_lines` is 0, `shell.output_lines` is 5 and a command that ended writes the 12 lines `l1` to `l12`
- **THEN** the item shows `… +7 lines` and then `l8` to `l12`

### Requirement: Safe output
The output of a command SHALL show by the rules of the `content-safety` capability for command output.
Colours SHALL stay, and each other control sequence SHALL have no effect on the terminal.
`lott` SHALL show each byte sequence that is not valid UTF-8 as U+FFFD.

#### Scenario: Colour in the output
- **WHEN** the user runs a command that writes `ok` in green with an SGR sequence
- **THEN** the item shows `ok` in green

#### Scenario: Title sequence in the output
- **WHEN** the user runs a command that writes an OSC 0 sequence with the title `pwned`
- **THEN** the terminal does not receive that sequence

### Requirement: Kept output
`lott` SHALL keep the last 1 MiB of the output of each command. This limit bounds the memory of `lott`.
`lott` SHALL drop the earlier bytes. The output of the item SHALL then start with the line `… earlier output dropped`.

#### Scenario: Output of 3 MiB
- **WHEN** a command writes 3 MiB of lines and the item shows full detail
- **THEN** the first line of the output is `… earlier output dropped`
- **AND** the item shows the last line that the command wrote

### Requirement: Interrupt of a command
`app.interrupt` SHALL send `SIGINT` to the process group of the running command of the visible session.
This applies while no popup, overlay or dialog is open.
`app.cancel_or_quit` SHALL do the same at its step for the `!` command. The `app-shell` capability owns the order of its steps.
That key SHALL then have no other effect: `lott` MUST NOT interrupt the turn of the agent with the same key.

#### Scenario: Esc stops a command
- **WHEN** the command `sleep 60` runs, the agent works and the user presses `Esc`
- **THEN** the process group of the command gets `SIGINT`
- **AND** the item shows `signal SIGINT`
- **AND** `lott` sends no `session/cancel`

#### Scenario: Ctrl+C with a draft
- **WHEN** the command `sleep 60` runs, the draft is `abc` and the user presses `Ctrl+C`
- **THEN** the process group of the command gets `SIGINT`
- **AND** the draft is `abc`
- **AND** `lott` continues to run

#### Scenario: Children of the command
- **WHEN** the command `sh -c 'sleep 60'` runs and the user presses `Esc`
- **THEN** no `sleep` process of that command remains

### Requirement: Kill of a command
After the `SIGINT`, `lott` SHALL wait 2 seconds for the end of the command. This is the time of the agent shutdown.
When the command still runs after that time, `lott` SHALL send `SIGKILL` to its process group.
A second `app.interrupt` or `app.cancel_or_quit` within that time SHALL send the `SIGKILL` at once.

#### Scenario: Command that ignores the interrupt
- **WHEN** the command `trap '' INT; sleep 60` runs and the user presses `Esc` one time
- **THEN** the process group gets `SIGKILL` after 2 seconds
- **AND** the item shows `signal SIGKILL`

#### Scenario: Second Esc
- **WHEN** the command `trap '' INT; sleep 60` runs and the user presses `Esc` two times within 1 second
- **THEN** the process group gets `SIGKILL` at the second key

### Requirement: End of a command
A command SHALL end when its shell process exits.
`lott` SHALL then read the output that is ready and SHALL stop to read the pipe.
`lott` MUST NOT stop a process that the command left in the background.

#### Scenario: Command with a background process
- **WHEN** the user runs `!sleep 60 & echo started`
- **THEN** the item shows `started` and `✓` at once
- **AND** the `sleep` process continues to run

### Requirement: Shell chip
With `shell.attach_output` true, each command that ends SHALL add one shell chip to the composer of its session.
The chip SHALL show `[Shell: <command>]`, with the first line of the command.
A command line of more than 30 characters SHALL show as its first 30 characters and `…`. A chip of this size fits the composer.
Shell chips SHALL show on rows of their own above the text of the draft, oldest first.

#### Scenario: Chip of a short command
- **WHEN** the user runs `!git status` and the command ends
- **THEN** the composer shows the chip `[Shell: git status]`

#### Scenario: Chip of a long command
- **WHEN** the user runs a command of 50 characters `a` and the command ends
- **THEN** the composer shows `[Shell: `, 30 characters `a`, `…` and `]`

#### Scenario: Two commands
- **WHEN** the user runs `!echo 1` and then `!echo 2`
- **THEN** the composer shows `[Shell: echo 1]` and then `[Shell: echo 2]`

### Requirement: Shell chips and the draft
A shell chip SHALL NOT be a part of the draft text.
The trigger characters, the placeholder, the history, the stash and the external editor SHALL work as with no shell chip.
A clear of the draft SHALL keep the shell chips. Their rows SHALL count as text rows for the row limit of the composer.
`edit.delete_back` with the cursor at the start of the draft, outside shell mode, SHALL remove the newest shell chip.

#### Scenario: Slash list with a shell chip
- **WHEN** the composer shows the chip `[Shell: ls]`, the draft is empty and the user types `/`
- **THEN** the slash popup shows

#### Scenario: Remove a chip
- **WHEN** the composer shows the chips `[Shell: echo 1]` and `[Shell: echo 2]`, the draft is empty and the user presses `Backspace`
- **THEN** the composer shows `[Shell: echo 1]`
- **AND** the composer does not show `[Shell: echo 2]`

#### Scenario: Chip across a clear
- **WHEN** the composer shows the chip `[Shell: ls]`, the draft is `abc` and the user presses `Ctrl+C`
- **THEN** the draft is empty
- **AND** the composer shows the chip `[Shell: ls]`

### Requirement: Shell output in the prompt
When a draft becomes a prompt, each shell chip of the session SHALL become one `text` block. The chips SHALL then go.
These blocks SHALL come before all other blocks of the prompt, in the order of the chips.
The text SHALL have the line `Shell command: <command>`, the line `Exit status: <status>` and then the output in a fenced block.
The status SHALL be the exit number, or `signal <NAME>`.

#### Scenario: Prompt after a command
- **WHEN** the user runs `!echo hi`, the command ends, and the user sends the prompt `explain`
- **THEN** the prompt has two `text` blocks
- **AND** the first block has these lines in order: `Shell command: echo hi`, `Exit status: 0`, a line of three backticks, `hi`, a line of three backticks
- **AND** the second block is `explain`
- **AND** the composer shows no shell chip after the submit

#### Scenario: Command that a signal ended
- **WHEN** the user runs `!sleep 60`, stops it with `Esc`, and sends the prompt `why`
- **THEN** the first block has the line `Exit status: signal SIGINT`

#### Scenario: Client command keeps the chips
- **WHEN** the composer shows the chip `[Shell: ls]` and the user sends the draft `/sessions`
- **THEN** the composer shows the chip `[Shell: ls]`

### Requirement: Fence of the attached output
The fence SHALL be a line of three backticks before the output and after it.
Output can have a run of three or more backticks. The fence SHALL then be one backtick longer than the longest run.
A command with no output SHALL have the line `(no output)` in place of the fenced block.

#### Scenario: Output with a code fence
- **WHEN** the output of an attached command has a line of three backticks
- **THEN** the fence of the block is a line of four backticks

#### Scenario: Attached command with no output
- **WHEN** the user runs `!true`, the command ends, and the user sends the prompt `next`
- **THEN** the first block has these lines in order: `Shell command: true`, `Exit status: 0`, `(no output)`

### Requirement: Size of the attached output
The attached output SHALL be the text that the full detail of the item shows. It SHALL have no colour and no control sequence.
`lott` SHALL attach only the last `shell.attach_max_chars` characters of that text.
When characters are left out, the first line inside the fence SHALL be `[output cut]`. This also applies to dropped earlier output.

#### Scenario: Output over the limit
- **WHEN** `shell.attach_max_chars` is 30000, a command writes 50 000 characters, and the user sends a prompt
- **THEN** the fenced block starts with the line `[output cut]`
- **AND** it then has the last 30 000 characters of the output

#### Scenario: Colour in attached output
- **WHEN** a command writes `ok` in green with an SGR sequence and the user sends a prompt
- **THEN** the block has `ok`
- **AND** the block has no U+001B character

### Requirement: Command that runs at the submit
A command that still runs when a draft becomes a prompt SHALL NOT be a part of that prompt.
When that command ends, it SHALL add its shell chip for the next prompt.

#### Scenario: Prompt during a long command
- **WHEN** the command `sleep 60` runs and the user sends the prompt `hello`
- **THEN** the prompt has the one `text` block `hello`
- **AND** the composer shows `[Shell: sleep 60]` after the command ends

### Requirement: Attach turned off
With `shell.attach_output` false, a command SHALL add no shell chip.
`lott` SHALL then send no output of a shell command to the agent.

#### Scenario: No chip
- **WHEN** `shell.attach_output` is false, the user runs `!echo hi`, and then sends the prompt `explain`
- **THEN** the composer showed no shell chip
- **AND** the prompt has the one `text` block `explain`

### Requirement: Commands at a quit and at a close
When `lott` quits, it SHALL send `SIGKILL` to the process group of each command that runs. It SHALL do this before it exits.
This SHALL apply to each exit that restores the terminal, also after `SIGTERM` and `SIGHUP`.
When a session closes, `lott` SHALL send `SIGKILL` to the process group of its command.

#### Scenario: Quit with a command
- **WHEN** the command `sleep 600` runs and the user quits `lott`
- **THEN** no `sleep` process of that command remains after `lott` exits

#### Scenario: Close of the session
- **WHEN** the command `sleep 600` runs in a session and the user runs `session.close` for it
- **THEN** the process group of the command gets `SIGKILL`

### Requirement: Shell commands stay local
A shell command MUST NOT be a tool call. `lott` MUST NOT send a message to the agent when a command starts or ends.
The command and its output SHALL go to the agent only as the `text` block of a shell chip.

#### Scenario: Nothing on the wire
- **WHEN** the user runs `!echo hi` and the command ends
- **THEN** `lott` wrote no line to the standard input of the agent for it

#### Scenario: User removes the chip
- **WHEN** the user runs `!cat secrets.txt`, removes the chip with `Backspace`, and sends the prompt `hello`
- **THEN** the prompt has the one `text` block `hello`

### Requirement: Only the user starts a command
`lott` SHALL start a shell command only from the submit key of the user in shell mode.
Only a typed `!` SHALL start shell mode. A `!` from a paste, from the history, from a suggestion or from the external editor MUST NOT start it.
Agent text MUST NOT start a command and MUST NOT start shell mode.

#### Scenario: Agent message with a command
- **WHEN** the agent sends `agent_message_chunk` with the text `!rm -rf build`
- **THEN** no local process starts

#### Scenario: Suggestion with an exclamation mark
- **WHEN** the agent suggests the prompt `!rm -rf build`, and the user presses `Tab` and then `Enter`
- **THEN** no local process starts
- **AND** `lott` sends `session/prompt` with the text `!rm -rf build`

#### Scenario: Pasted command
- **WHEN** the draft is empty and the terminal sends a paste with `!ls` and a line break
- **THEN** no local process starts
- **AND** the top border of the composer does not show `shell`
