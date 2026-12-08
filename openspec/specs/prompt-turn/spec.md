# prompt-turn Specification

## Purpose

The prompt-turn capability sends the prompts of the user, shows the activity of a session, interrupts a turn, and holds the queue of each session.

## Requirements

### Requirement: Submit in an idle session
In an idle session, `prompt.submit` SHALL send a draft that is not empty as a prompt at once.
`lott` SHALL add the user message to the end of the timeline when it sends the prompt.
The draft SHALL become empty. In v1, the activity SHALL become `running`. In v2, `state_update` sets the activity, as `acp-v2` defines.
The capabilities `composer`, `prompt-attachments` and `shell-commands` give the content blocks of the draft.

#### Scenario: Send a prompt
- **WHEN** the session `s1` is idle, the draft is `fix the test`, and the user presses `Enter`
- **THEN** `lott` sends `session/prompt` with the `sessionId` `s1` and one text block `fix the test`
- **AND** the last item of the timeline is the user message `fix the test`
- **AND** the draft is empty
- **AND** the status row shows `Working`

### Requirement: Empty draft
A draft with only white space and no attachment SHALL count as empty.
`prompt.submit` with an empty draft SHALL send nothing and SHALL change nothing.

#### Scenario: Draft with only spaces
- **WHEN** the draft is three spaces and the user presses `Enter`
- **THEN** `lott` sends no `session/prompt`
- **AND** the draft is three spaces
- **AND** the timeline does not change

#### Scenario: Draft with only an image
- **WHEN** the draft has one image and no text, and the user presses `Enter` in an idle session
- **THEN** `lott` sends `session/prompt`

### Requirement: Sessions that take no prompt
In each state of the reason table, `prompt.submit` and `prompt.send_now` SHALL send nothing and SHALL keep the draft.
The footer message SHALL be the reason of the row.

#### Scenario: Reason table
- **WHEN** the screen is in the state of a row of this table and the user runs `prompt.submit`
- **THEN** `lott` sends no `session/prompt`
- **AND** the footer shows the reason of that row

| State | Reason |
| --- | --- |
| No session is visible. | `There is no session` |
| The visible session is disconnected. | `The session is disconnected` |
| A child view is open. | `Not possible for a subagent` |

#### Scenario: Agent exited
- **WHEN** the agent process ended, the draft is `hello`, and the user presses `Enter`
- **THEN** the footer shows `The session is disconnected`
- **AND** the draft is `hello`

### Requirement: Prompt for a session that is not ready
`prompt.submit` in a starting or loading session SHALL put the draft in the queue of that session.
When the session becomes ready and its activity is `idle`, `lott` SHALL send the first queued prompt. A paused queue SHALL stay paused.
The capability `sessions` says what happens to the queue when the setup fails.

#### Scenario: Prompt while the session starts
- **WHEN** the `session/new` request is pending, the draft is `hello`, and the user presses `Enter`
- **THEN** `lott` sends no `session/prompt`
- **AND** the live area shows the queue row `hello`

#### Scenario: Session becomes ready
- **WHEN** the queue of a starting session has the prompt `hello` and the agent answers `session/new` with the `sessionId` `s1`
- **THEN** `lott` sends `session/prompt` with the `sessionId` `s1` and the text `hello`
- **AND** the queue is empty

### Requirement: Status row
The first row of the live area SHALL be the status row of the visible session. An `idle` session SHALL have no status row.
The row SHALL show the content of the status table for the activity, from column 4. The spinner SHALL be in column 1.
The key of `app.interrupt` SHALL show in the footer hints, by the rule of the capability `status-line`, and not in the status row.

#### Scenario: Status table
- **WHEN** the visible session has the activity of a row of this table, the act of the turn is `Running cargo test`, and the turn started 12 seconds before
- **THEN** the status row shows the content of that row

| Activity | Status row |
| --- | --- |
| `running` | The spinner and `Running cargo test · 12s` |
| `requires action` | `Waiting for you · 12s` |
| `unknown` | `State unknown` |
| `busy` with the state name `_review` | The spinner and `Running cargo test (_review) · 12s` |
| `idle` | No row |

#### Scenario: Changed interrupt key
- **WHEN** the configuration has `[keys.global]` with `"app.interrupt" = ["ctrl+q"]` and the visible session is `running`
- **THEN** the footer shows `Ctrl+Q interrupt`
- **AND** the status row does not show `Ctrl+Q`

#### Scenario: Status row during an interrupt
- **WHEN** `ui.animations` is false, the visible session ran for 48 seconds, and the user presses `Esc` and the agent does not answer yet
- **THEN** the status row shows `Interrupting · 48s`

### Requirement: Spinner
The spinner SHALL be one column wide.
It SHALL show these frames in turn: `⠋`, `⠙`, `⠹`, `⠸`, `⠼`, `⠴`, `⠦`, `⠧`, `⠇`, `⠏`. The ASCII frames SHALL be `|`, `/`, `-`, `\`.
The frame SHALL change each 100 ms. This gives a smooth motion with 10 draws of one cell each second.
All spinners of the screen SHALL take their frame from one clock, so that they show the same frame at the same time. The capability `accessibility` owns the display with no motion.

#### Scenario: Spinner moves
- **WHEN** the visible session is `running` and the status row shows the frame `⠋`
- **THEN** 100 ms later the status row shows the frame `⠙`

#### Scenario: ASCII spinner
- **WHEN** the configuration sets `ui.ascii = true` and the visible session is `running`
- **THEN** the character in column 1 of the status row is one of `|`, `/`, `-`, `\`

#### Scenario: Spinners in phase
- **WHEN** the status row, a tool row with a tool call in progress and a compaction item in progress show at the same time
- **THEN** the three spinners show the same frame in each draw

### Requirement: Elapsed time
A turn SHALL start when the activity of the session leaves `idle`.
The elapsed time SHALL be the time since the start of the turn on the clock of `lott`.
The time in which the activity is `requires action` SHALL NOT count.
The format SHALL be `<s>s` under 1 minute, `<m>m <ss>s` under 1 hour and `<h>h <mm>m <ss>s` after that.
The status row SHALL show a new value each second.

#### Scenario: Time format table
- **WHEN** the elapsed time of the turn is the value of a row of this table
- **THEN** the status row shows the text of that row

| Elapsed time | Text |
| --- | --- |
| 0 seconds | `0s` |
| 59 seconds | `59s` |
| 62 seconds | `1m 02s` |
| 3662 seconds | `1h 01m 02s` |

#### Scenario: Time while the session waits for the user
- **WHEN** the session runs for 10 seconds, a permission request then waits for 30 seconds, and the session then runs for 5 seconds
- **THEN** the status row shows `15s`

### Requirement: Note at the turn end
When a turn ends, `lott` SHALL write one turn end row in the timeline of the session: a note of the kind of the stop reason table.
The row SHALL start with the stop note of that table, or with `Done in` when the table gives no note. `Time and tokens of the turn end row` gives the rest of the row.
In v1, a JSON-RPC error on the prompt request SHALL count as the stop reason `error`. A second `idle` state with no work between SHALL NOT count as a turn end.

#### Scenario: Stop reason table
- **WHEN** a turn of 2 seconds ends with the stop reason of a row of this table, and the agent reports no token use
- **THEN** the timeline gets one turn end row of the kind of that row
- **AND** the row is the stop note of that row and ` · 2s`, or `Done in 2s` when the row has no stop note

| Stop reason | Stop note | Kind |
| --- | --- | --- |
| `end_turn` | No note | information |
| `max_tokens` | `Stopped: token limit` | warning |
| `max_turn_requests` | `Stopped: request limit` | warning |
| `refusal` | `The agent refused` | warning |
| `cancelled` | `Interrupted` | information |
| `error` with the code -32603 and the message `boom` | `Error -32603: boom` | error |
| `error` with no error object | `Error` | error |
| The unknown value `paused_for_review` | `Stopped: paused_for_review` | warning |
| Not given | No note | information |

#### Scenario: Error on the prompt request in v1
- **WHEN** a turn of 8 seconds ends when the agent answers `session/prompt` with the error code -32603 and the message `boom`
- **THEN** the timeline gets the one error row `Error -32603: boom · 8s`
- **AND** the stop note of the row is `Error -32603: boom`
- **AND** the activity is `idle`

#### Scenario: Idle state two times
- **WHEN** a v2 agent sends a `state_update` with `idle` and `end_turn`, and then the same update again
- **THEN** the timeline has one turn end row for that turn

### Requirement: Token count format
A token count under 1000 SHALL show as an integer.
A count under 1 000 000 SHALL show as thousands with one decimal digit and `k`.
A larger count SHALL show as millions with one decimal digit and `M`.
`lott` SHALL round the decimal digit down.

#### Scenario: Count format table
- **WHEN** a token count has the value of a row of this table
- **THEN** `lott` shows the text of that row

| Count | Text |
| --- | --- |
| 0 | `0` |
| 950 | `950` |
| 1000 | `1.0k` |
| 12345 | `12.3k` |
| 999999 | `999.9k` |
| 1234567 | `1.2M` |

### Requirement: Refusal in v1
In v1, when a turn ends with the stop reason `refusal`, its user message SHALL show dim.
Each item after that message in the same turn SHALL also show dim.
The agent drops these items from its context.
In v2, `lott` SHALL NOT change these items.

#### Scenario: Refused prompt in v1
- **WHEN** the user sends `do it`, the agent sends the message `I cannot`, and the v1 response has the stop reason `refusal`
- **THEN** the user message `do it` and the agent message `I cannot` show dim
- **AND** the timeline has a turn end row that starts with `The agent refused · `

#### Scenario: Refused prompt in v2
- **WHEN** a v2 agent sends a `state_update` with `idle` and the stop reason `refusal`
- **THEN** no item of the turn shows dim

### Requirement: Prompt that the agent did not take
This rule applies when the agent answers the prompt request of an idle session with an error.
In v2, `lott` SHALL write the error note with the error text, and the user message SHALL get the text mark `not sent`.
In v1, the turn end row is the only note. The user message SHALL get no mark, and the activity SHALL become `idle`.
The prompt SHALL stay in the prompt history of the capability `composer`.
The capability `authentication` also handles the error `-32000`.

#### Scenario: Error in v2
- **WHEN** the user sends `fix it` and a v2 agent answers `session/prompt` with the error code -32603 and the message `boom`
- **THEN** the user message `fix it` shows `not sent`
- **AND** the timeline has the note `Error -32603: boom`

#### Scenario: Error in v1
- **WHEN** the user sends `fix it` and a v1 agent answers `session/prompt` with the error code -32603 and the message `boom`
- **THEN** the timeline has a turn end row that starts with `Error -32603: boom · `
- **AND** the user message `fix it` does not show `not sent`

#### Scenario: Prompt comes back from the history
- **WHEN** the prompt `fix it` failed, the draft is empty, and the user presses `Up`
- **THEN** the draft is `fix it`

### Requirement: Interrupt layers
The action `app.interrupt` SHALL do the first step of the interrupt table that applies, and no other step.
In vim mode, the step from insert mode to normal mode comes first (capability `vim-mode`).

#### Scenario: Interrupt table
- **WHEN** the user presses `Esc`
- **THEN** `lott` does the step of the first row that applies

| Step | When it applies | Owner |
| --- | --- | --- |
| Close the view | A popup, an overlay or a dialog that `Esc` closes is open. | That view |
| Leave the child view | A child view is open. | `subagents` |
| Leave shell mode | The composer is in shell mode. | `shell-commands` |
| Stop the `!` command | A `!` command of the visible session runs. | `shell-commands` |
| Interrupt the turn | The visible session is busy. | `prompt-turn` |
| Nothing | Each other case. | |

#### Scenario: Overlay in a busy session
- **WHEN** the visible session is `running`, the session list is open, and the user presses `Esc`
- **THEN** the session list closes
- **AND** `lott` sends no `session/cancel`

#### Scenario: Shell command in a busy session
- **WHEN** the visible session is `running`, a `!` command of that session runs, and the user presses `Esc`
- **THEN** the `!` command stops
- **AND** `lott` sends no `session/cancel`

#### Scenario: Busy session
- **WHEN** the visible session is `running`, no other view is open, and the user presses `Esc`
- **THEN** `lott` sends `session/cancel`

#### Scenario: Idle session
- **WHEN** the visible session is idle, no other view is open, and the user presses `Esc`
- **THEN** `lott` sends nothing
- **AND** the screen does not change

### Requirement: Interrupt of a turn
To interrupt a turn, `lott` SHALL send `session/cancel`. Until the activity is `idle`, the status row SHALL show the act `Interrupting` and the elapsed time.
Each tool call of the turn that is not final SHALL get the local status `cancelled`.
`lott` SHALL close each pending permission request and question that `acp-v1` or `acp-v2` answers at the interrupt. Those capabilities give the wire rules.
`lott` SHALL still apply each update that arrives after the interrupt.

#### Scenario: Interrupt a running turn
- **WHEN** `ui.animations` is false, the session `s1` is `running` for 5 seconds, the tool call `t1` has the status `in_progress`, and the user presses `Esc`
- **THEN** `lott` sends `session/cancel` with the `sessionId` `s1`
- **AND** the status row shows `Interrupting · 5s`
- **AND** the tool call `t1` shows the status `cancelled`

#### Scenario: Update after the interrupt
- **WHEN** the user interrupted the turn and the agent then sends a `tool_call_update` for `t1` with the status `completed`
- **THEN** the tool call `t1` shows the status `completed`

#### Scenario: Turn ends after the interrupt
- **WHEN** the status row shows `Interrupting` and the agent answers `session/prompt` with the stop reason `cancelled`
- **THEN** the live area has no status row
- **AND** the timeline has a turn end row that starts with `Interrupted · `

#### Scenario: Permission request at the interrupt
- **WHEN** a permission request of the session `s1` waits and the user interrupts the turn of `s1`
- **THEN** the dialog closes
- **AND** the request gets the cancelled outcome

### Requirement: Second interrupt
While the status row shows `Interrupting`, a second interrupt SHALL send nothing. The footer message SHALL be `Waiting for the agent to stop`.
`lott` SHALL set no time limit on the end of an interrupted turn.

#### Scenario: Two interrupts
- **WHEN** the status row shows `Interrupting` and the user presses `Esc`
- **THEN** `lott` sent `session/cancel` one time in total
- **AND** the footer shows `Waiting for the agent to stop`

#### Scenario: Agent does not stop
- **WHEN** the user interrupted the turn and the agent sends nothing for 60 seconds
- **THEN** the status row shows `Interrupting`
- **AND** the activity is not `idle`

### Requirement: Queue a prompt
A session SHALL be busy when its activity is not `idle`.
In a busy session, `prompt.submit` SHALL add a draft that is not empty to the end of the queue. The attachments SHALL go with it.
The draft SHALL become empty. `lott` SHALL send no prompt.
The queue SHALL have no limit of length.

#### Scenario: Enter in a busy session
- **WHEN** a `session/prompt` of the visible session is pending, the draft is `then run the tests`, and the user presses `Enter`
- **THEN** `lott` sends no `session/prompt`
- **AND** the live area shows the queue row `then run the tests`
- **AND** the draft is empty

#### Scenario: Enter while the session waits for the user
- **WHEN** the activity is `requires action`, the draft is `next`, and the user runs `prompt.submit`
- **THEN** the queue has the prompt `next`

### Requirement: Queue rows
The live area SHALL show the queue of the visible session in its last rows: one queue row for each of the first 3 queued prompts, oldest first.
A row SHALL be the first line of the prompt text that is not blank, from column 4, with the fact `queued`.
The fact of the last queued prompt SHALL be `queued · <key> edit`, with the key of `queue.pull_last`.
A prompt with no text SHALL show `(no text)`. With more than 3 queued prompts, one more row SHALL show `+<N> more`.

#### Scenario: Two queued prompts
- **WHEN** the configuration changes no key and the queue has the prompts `a` and `b`, in this order
- **THEN** the live area shows `a` with the fact `queued`, and then `b` with the fact `queued · Alt+Up edit`

#### Scenario: Five queued prompts
- **WHEN** the queue has five prompts
- **THEN** the live area shows three rows with the fact `queued` and then `+2 more`

#### Scenario: Prompt with many lines
- **WHEN** the queue has one prompt with a blank first line, the second line `fix the bug` and a third line
- **THEN** the live area shows the row `fix the bug`

#### Scenario: Prompt with only an image
- **WHEN** the queue has one prompt with one image and no text
- **THEN** the live area shows the row `(no text)`

### Requirement: Queue after a normal end
When a turn ends with the stop reason `end_turn`, `lott` SHALL send the first queued prompt of that session.
`lott` SHALL remove that prompt from the queue.
A stop reason that is not given SHALL count as `end_turn` for this rule.
The rule SHALL apply also when the session is not visible.
`lott` SHALL write the notes of the turn end before it adds the user message of the queued prompt.

#### Scenario: Turn ends with a queue
- **WHEN** the queue of `s1` has the prompts `a` and `b`, and the agent answers `session/prompt` with the stop reason `end_turn`
- **THEN** `lott` sends `session/prompt` with the text `a`
- **AND** the timeline has `Done in` and then the user message `a`
- **AND** the live area shows the queue row `b`

#### Scenario: Session that is not visible
- **WHEN** the session `s2` is visible, the queue of `s1` has the prompt `a`, and the turn of `s1` ends with `end_turn`
- **THEN** `lott` sends `session/prompt` with the `sessionId` `s1` and the text `a`

#### Scenario: Idle state with no stop reason in v2
- **WHEN** the queue has the prompt `a` and a v2 agent sends a `state_update` with `idle` and no `stopReason`
- **THEN** `lott` sends `session/prompt` with the text `a`

### Requirement: Paused queue
When a turn ends with a different stop reason, the queue of the session SHALL become paused.
`lott` SHALL send no prompt from a paused queue by itself.
While a paused queue has a prompt, the row `Queue paused` SHALL show above the queue rows, from column 4, with the fact `<key> send` at the right edge.
The key SHALL be the key of `prompt.send_now`, by the key rule of the capability `status-line`. With no key for that action, the row SHALL have no fact.

#### Scenario: Turn ends with an interrupt
- **WHEN** the queue has the prompt `a` and the turn ends with the stop reason `cancelled`
- **THEN** `lott` sends no `session/prompt`
- **AND** the live area shows the row `Queue paused` with the fact `Ctrl+X send` and then the queue row `a`

#### Scenario: Turn ends with an error
- **WHEN** the queue has the prompt `a` and the agent answers `session/prompt` with the error code -32603
- **THEN** `lott` sends no `session/prompt`
- **AND** the live area shows the row `Queue paused` with the fact `Ctrl+X send`

#### Scenario: Paused and empty
- **WHEN** a turn with an empty queue ends with the stop reason `max_tokens`
- **THEN** the live area shows no row `Queue paused`

### Requirement: Continue a paused queue
A paused queue SHALL stop being paused when `lott` sends a prompt of that session.
With an empty draft, `prompt.send_now` SHALL take the first queued prompt from the queue in place of the draft.
`prompt.submit` with a draft in an idle session SHALL send that draft first. The queue SHALL then continue after `end_turn`.
`prompt.send_now` with an empty draft and an empty queue SHALL have no effect.

#### Scenario: Send the first queued prompt
- **WHEN** the session is idle, the paused queue has `a` and `b`, the draft is empty, and the user presses `Ctrl+X`
- **THEN** `lott` sends `session/prompt` with the text `a`
- **AND** after that turn ends with `end_turn`, `lott` sends `session/prompt` with the text `b`

#### Scenario: New prompt goes first
- **WHEN** the session is idle, the paused queue has `a`, the draft is `first`, and the user presses `Enter`
- **THEN** `lott` sends `session/prompt` with the text `first`
- **AND** after that turn ends with `end_turn`, `lott` sends `session/prompt` with the text `a`

#### Scenario: Nothing to send
- **WHEN** the draft is empty, the queue is empty, and the user presses `Ctrl+X`
- **THEN** `lott` sends nothing

### Requirement: Pull the last queued prompt
With an empty draft, the action `queue.pull_last` SHALL move the last queued prompt of the visible session to the draft.
The attachments SHALL go with it.
With text in the draft and a prompt in the queue, nothing SHALL move. The footer message SHALL then be `Clear the draft first`.
With an empty queue, the action SHALL have no effect.

#### Scenario: Pull into an empty draft
- **WHEN** the queue has `a` and `b`, the draft is empty, and the user presses `Alt+Up`
- **THEN** the draft is `b`
- **AND** the queue has only `a`

#### Scenario: Draft has text
- **WHEN** the queue has `a`, the draft is `x`, and the user presses `Alt+Up`
- **THEN** the draft is `x`
- **AND** the queue has `a`
- **AND** the footer shows `Clear the draft first`

#### Scenario: Empty queue
- **WHEN** the queue is empty, the draft is `x`, and the user presses `Alt+Up`
- **THEN** the draft is `x`
- **AND** the footer shows no message

### Requirement: Queue overlay
The action `queue.open` SHALL open a sheet with the context `list`.
The sheet SHALL show one row for each queued prompt of the visible session, oldest first: its place in the queue from 1, and the first line of its text that is not blank.
With an empty queue, the sheet SHALL show `The queue is empty`.
`list.accept` SHALL move the selected prompt to the draft by the rule of `queue.pull_last`. When the prompt moves, the sheet SHALL close.

#### Scenario: Open the queue
- **WHEN** the queue has five prompts and the user sends the draft `/queue`
- **THEN** the sheet shows five rows with the places `1` to `5`

#### Scenario: Edit a queued prompt
- **WHEN** the queue has `a`, `b` and `c`, the draft is empty, and the user selects `b` and presses `Enter`
- **THEN** the draft is `b`
- **AND** the queue has `a` and `c`
- **AND** the overlay is closed

#### Scenario: Empty queue
- **WHEN** the queue is empty and the user runs `queue.open`
- **THEN** the overlay shows `The queue is empty`

### Requirement: Remove and move queued prompts
In the queue overlay, `Delete` SHALL run `queue.remove`: it SHALL remove the selected prompt from the queue.
`Alt+Up` SHALL run `queue.move_up`: it SHALL move the selected prompt one place toward the start.
`Alt+Down` SHALL run `queue.move_down`: it SHALL move the selected prompt one place toward the end.
A move past the start or the end SHALL have no effect. The selection SHALL stay on the moved prompt.

#### Scenario: Remove a prompt
- **WHEN** the queue has `a`, `b` and `c`, and the user selects `b` and presses `Delete`
- **THEN** the queue has `a` and `c`
- **AND** the overlay stays open

#### Scenario: Move a prompt up
- **WHEN** the queue has `a`, `b` and `c`, and the user selects `c` and presses `Alt+Up` two times
- **THEN** the queue has `c`, `a` and `b`, in this order
- **AND** the selection is on `c`

#### Scenario: Move past the end
- **WHEN** the queue has `a` and `b`, and the user selects `b` and presses `Alt+Down`
- **THEN** the queue has `a` and `b`, in this order

### Requirement: Send now
`prompt.send_now` in a busy session with a draft that is not empty SHALL send the draft into the turn. The draft SHALL become empty.
In v2, `lott` SHALL send `session/prompt` at once.
In v1 with the steering extension, `lott` SHALL send the steering request. The capability `acp-v1` gives the request.
In v1 with no steering extension, `lott` SHALL use the interrupt path.
In an idle session, `prompt.send_now` SHALL equal `prompt.submit`.

#### Scenario: Agent with steering
- **WHEN** a v1 agent has the steering extension, a turn of `s1` runs, the draft is `use the other file`, and the user presses `Ctrl+X`
- **THEN** `lott` sends `_session/steering` with the `sessionId` `s1` and the text `use the other file`
- **AND** `lott` sends no `session/cancel`

#### Scenario: Agent of v2
- **WHEN** a v2 session is `running`, the draft is `use the other file`, and the user presses `Ctrl+X`
- **THEN** `lott` sends `session/prompt` with the text `use the other file` at once

#### Scenario: Idle session
- **WHEN** the session is idle, the draft is `hello`, and the user presses `Ctrl+X`
- **THEN** `lott` sends `session/prompt` with the text `hello`

### Requirement: Send now with an interrupt
On the interrupt path, `lott` SHALL put the prompt at the front of the queue and SHALL interrupt the turn.
When that turn ends, with each stop reason, `lott` SHALL send the first queued prompt. The queue SHALL NOT become paused at that end.
While the status row shows `Interrupting`, `prompt.send_now` on this path SHALL keep the draft. The footer message SHALL be `Waiting for the agent to stop`.

#### Scenario: Interrupt and send
- **WHEN** a v1 agent has no steering extension, a turn runs, the queue has `later`, the draft is `stop that`, and the user presses `Ctrl+X`
- **THEN** `lott` sends `session/cancel`
- **AND** the live area shows the queue row `stop that` and then the queue row `later`

#### Scenario: Turn ends after the interrupt
- **WHEN** the agent then answers `session/prompt` with the stop reason `cancelled`
- **THEN** `lott` sends `session/prompt` with the text `stop that`
- **AND** the live area shows the queue row `later` and no row `Queue paused`

#### Scenario: Second send now
- **WHEN** the status row shows `Interrupting`, the draft is `and this`, and the user presses `Ctrl+X`
- **THEN** the draft is `and this`
- **AND** the footer shows `Waiting for the agent to stop`

### Requirement: Prompt that waits for the agent
A prompt that `lott` sent into a busy turn SHALL show as one row of the live area.
This sending row SHALL be the first line of the prompt from column 4, with the fact `sending`. It SHALL be above the queue rows.
When the agent takes the prompt, the row SHALL go. The user message SHALL join the timeline at its end, or where `acp-v2` joins it.
When the agent refuses the prompt, it SHALL go to the front of the queue, with the footer message `The agent did not take the message`.

#### Scenario: Agent takes a steered prompt
- **WHEN** `lott` sent `_session/steering` with the text `use the other file` and the agent answers with the outcome `injected`
- **THEN** the last item of the timeline is the user message `use the other file`
- **AND** the live area shows no sending row

#### Scenario: Agent has not answered
- **WHEN** `lott` sent `_session/steering` with the text `use the other file` and the agent has not answered
- **THEN** the live area shows the sending row `use the other file`
- **AND** the timeline has no user message `use the other file`

#### Scenario: Agent refuses the prompt
- **WHEN** the agent answers `_session/steering` with the error code -32603
- **THEN** the live area shows the queue row `use the other file`
- **AND** the footer shows `The agent did not take the message`

#### Scenario: Agent of v2 takes the prompt
- **WHEN** a v2 agent answers the `session/prompt` that `lott` sent into a busy turn with the `messageId` `m7`
- **THEN** the last item of the timeline is the user message of that prompt

### Requirement: One prompt that waits for the agent
A session SHALL have at most one prompt that waits for the agent.
While the sending row shows, `prompt.send_now` with a draft SHALL send nothing and SHALL keep the draft.
The footer message SHALL then be `The agent has not taken the last prompt`.
`prompt.submit` SHALL still add a draft to the queue in that time.

#### Scenario: Second send now before the answer
- **WHEN** the live area shows the sending row `use the other file`, the draft is `and the tests`, and the user presses `Ctrl+X`
- **THEN** `lott` sends no request
- **AND** the draft is `and the tests`
- **AND** the footer shows `The agent has not taken the last prompt`

#### Scenario: Enter before the answer
- **WHEN** the live area shows the sending row `use the other file`, the draft is `and the tests`, and the user presses `Enter`
- **THEN** the live area shows the sending row `use the other file` and then the queue row `and the tests`

### Requirement: Send-now hint
The footer hint of `prompt.send_now` in a busy session SHALL name the effect before the user presses the key.
The hint SHALL be the key in effect, a space and the effect.
In v1 with the steering extension, the effect SHALL be `steer`. In v1 with no steering extension, it SHALL be `interrupt and send`.
In v2, it SHALL be `send now`.
With more than one key, the hint SHALL name the last key of the action.

#### Scenario: Send-now hint table
- **WHEN** the visible session is busy and the agent is the agent of a row of this table
- **THEN** the footer shows the hint of that row

| Agent | Hint |
| --- | --- |
| v1 with the steering extension | `Ctrl+X steer` |
| v1 with no steering extension | `Ctrl+X interrupt and send` |
| v2 | `Ctrl+X send now` |

### Requirement: No prompt without the user
`lott` SHALL send a prompt for a session only in these cases: a `prompt.submit` of the user, a `prompt.send_now` of the user, or the queue of that session.
`lott` MUST NOT send a prompt because a message of the agent arrived.

#### Scenario: Prompt suggestion arrives
- **WHEN** the agent sends a `prompt_suggestions_update` with the suggestion `Run the tests` for an idle session with an empty queue
- **THEN** `lott` sends no `session/prompt`

#### Scenario: Session message arrives
- **WHEN** the agent sends a `session_message` for an idle session
- **THEN** `lott` sends no `session/prompt`

### Requirement: Queue of each session
The queue SHALL belong to its session. A change of the visible session SHALL NOT change a queue.
When a session closes, its queue SHALL be lost. The confirmation of the capability `sessions` names the number of queued prompts.
When a session becomes disconnected, its queued prompts SHALL stay in its queue, and the queue SHALL be paused.

#### Scenario: Change of the visible session
- **WHEN** the queue of `s1` has the prompt `a`, and the user shows `s2` and then `s1` again
- **THEN** the live area of `s2` shows no queue row
- **AND** the live area of `s1` shows the queue row `a`

#### Scenario: Agent exits with a queue
- **WHEN** the queue of the visible session has the prompt `a` and the agent process exits
- **THEN** the live area shows the row `Queue paused` with the fact `Ctrl+X send` and then the queue row `a`
- **AND** `lott` sends nothing

#### Scenario: Pull a prompt back after the agent exited
- **WHEN** the session is disconnected, its queue has the prompt `a`, the draft is empty, and the user presses `Alt+Up`
- **THEN** the draft is `a`

### Requirement: Notification events
`lott` SHALL raise the event `error` when a turn ends with the stop reason `error`.
For each other stop reason, `lott` SHALL raise the event `turn_end`.
It SHALL raise no event in two cases: the stop reason is `cancelled`, or `lott` sends a queued prompt at that end.
An update of a replay SHALL raise no event. The capability `terminal-integration` owns the notification.

#### Scenario: Event table
- **WHEN** a turn of a live session ends as in a row of this table
- **THEN** `lott` raises the event of that row

| End of the turn | Event |
| --- | --- |
| `end_turn` with an empty queue | `turn_end` |
| `end_turn` with a queued prompt | none |
| `max_tokens` | `turn_end` |
| `cancelled` | none |
| An error on the prompt request | `error` |

#### Scenario: Turn end in a replay
- **WHEN** the replay of a v2 session has a `state_update` with `idle` and `end_turn`
- **THEN** `lott` raises no event

### Requirement: Event for a state that needs the user
In v2, a `state_update` can set the activity `requires action` while no request of the session waits.
`lott` SHALL then raise the event `needs_you`.
The capabilities `permissions` and `elicitation` raise `needs_you` for a request.

#### Scenario: State that needs the user in v2
- **WHEN** a v2 agent sends a `state_update` with `requires_action` and no permission request or question of the session waits
- **THEN** `lott` raises the event `needs_you` one time

#### Scenario: State after a request
- **WHEN** a permission request of the session waits and a v2 agent then sends a `state_update` with `requires_action`
- **THEN** `lott` raises no second `needs_you` event

### Requirement: Background work row
In v2, the last state of a session can report background work. The live area SHALL then show a row with the counts by type.
The row SHALL be `Background: ` and the counts, with `, ` between them, in this order: terminals, tool calls, subagents, other.
A type with the count 0 SHALL NOT show.
With an empty list, or with no list, the row SHALL NOT show.

#### Scenario: Three types of background work
- **WHEN** a v2 agent sends a `state_update` with `idle` and a `background` list of two `terminal` items, one `tool_call` item and one `subagent` item
- **THEN** the live area shows `Background: 2 terminals, 1 tool call, 1 subagent`

#### Scenario: Word table
- **WHEN** the `background` list has the items of a row of this table
- **THEN** the row shows the text of that row

| Items | Text |
| --- | --- |
| One `terminal` | `Background: 1 terminal` |
| Two `tool_call` | `Background: 2 tool calls` |
| Two `subagent` | `Background: 2 subagents` |
| One item of the unknown type `_job` | `Background: 1 other` |

#### Scenario: Empty list
- **WHEN** a v2 agent sends a `state_update` with `idle` and `"background": []`
- **THEN** the live area shows no `Background` row

#### Scenario: No report
- **WHEN** a v2 agent sends a `state_update` with `running` and no `background`
- **THEN** the live area shows no `Background` row

### Requirement: Agent command as a prompt
A draft that is an agent command SHALL follow the rules of this capability with no change.
`lott` SHALL send it in an idle session and SHALL put it in the queue in a busy session.

#### Scenario: Agent command in a busy session
- **WHEN** the agent offers the command `compact`, a turn runs, and the user sends the draft `/compact`
- **THEN** `lott` sends no `session/prompt`
- **AND** the live area shows the queue row `/compact`

### Requirement: Plane of the prompt rows of the live area
The sending row, each queue row and the row `+<N> more` SHALL be on the plane of a user message: the role `user_background` from column 0 to the last column.
These rows SHALL have no half row (reason: the live area has at most 8 rows, and a half row would take one of them).
At the colour depth `none` these rows SHALL show no plane.

#### Scenario: Queue rows on the plane
- **WHEN** the screen has 80 columns and the queue has the prompts `a` and `b`
- **THEN** columns 0 to 79 of the two queue rows have the role `user_background`
- **AND** the live area shows no `▄` and no `▀`

#### Scenario: Sending row on the plane
- **WHEN** the screen has 80 columns and the live area shows the sending row `use the other file`
- **THEN** columns 0 to 79 of the sending row have the role `user_background`

#### Scenario: Queue rows at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the configuration changes no key, the session is busy, and the queue has the prompt `run the tests`
- **THEN** the queue row has the user icon in column 1, `run the tests` in columns 4 to 16, and `queued · Alt+Up edit` in columns 19 to 38
- **AND** columns 0 to 39 of the row have the role `user_background`

#### Scenario: Queue rows at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the background is `light` and the queue has the prompt `a`
- **THEN** the cells of the queue row have the ANSI colour white as their background
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Queue rows with no colour
- **WHEN** `ui.colors` is `none` and the queue has the prompt `a`
- **THEN** the live area shows `a` with the fact `queued`
- **AND** the terminal receives no SGR parameter from 40 to 49 and none from 100 to 107

#### Scenario: Queue in the screen reader mode
- **WHEN** a turn runs in the screen reader mode and the user sends `then run it`
- **THEN** the terminal shows `Queued. 1 in the queue.`
- **AND** the terminal receives no `▄` and no `▀`

### Requirement: Act of a turn
The act of a session SHALL be the act of the first row of the act table that applies.
`<name>` SHALL be the name of the tool call, by the rule `Name of a tool call` of `tool-calls`. When the row does not fit, `<name>` SHALL end with `…`.
The capability `subagents` also uses the act, for a child session.

#### Scenario: Act table
- **WHEN** a turn of the visible session runs, and the case of a row of this table is true and no row above it applies
- **THEN** the act of the session is the act of that row

| Case | Act |
| --- | --- |
| The user interrupted the turn, and the turn has not ended | `Interrupting` |
| The activity is `requires action` | `Waiting for you` |
| The newest item is a thought that streams | `Thinking` |
| The newest item is an agent message that streams | `Writing` |
| The newest open tool call has the kind `read`, `search` or `fetch` | `Exploring <name>` |
| The newest open tool call has the kind `edit`, `delete` or `move` | `Editing <name>` |
| The newest open tool call has the kind `execute` | `Running <name>` |
| Each other case | `Working` |

#### Scenario: Command that runs
- **WHEN** the newest open tool call of a running turn has the kind `execute` and the terminal command `cargo test`
- **THEN** the act is `Running cargo test`

#### Scenario: Edit of a file
- **WHEN** the newest open tool call of a running turn has the kind `edit` and a diff of `/work/src/parser.rs`
- **THEN** the act is `Editing parser.rs`

#### Scenario: Open tool call of a different kind
- **WHEN** the only open tool call of a running turn has the kind `other`
- **THEN** the act is `Working`

### Requirement: Time and tokens of the turn end row
After `Done in`, the row SHALL show the elapsed time of the turn. After a stop note, it SHALL show ` · ` and the elapsed time.
When the agent reports the input tokens of the turn, the row SHALL go on with ` · <input> in`. When it reports the output tokens, it SHALL go on with ` · <output> out`.
In v1, the token use is `usage` of the `session/prompt` response, with `inputTokens` and `outputTokens`.

#### Scenario: Summary with no token use
- **WHEN** a turn of 62 seconds ends with `end_turn` and the response has no `usage`
- **THEN** the last item of the timeline is the row `Done in 1m 02s`

#### Scenario: Summary with token use
- **WHEN** a turn of 62 seconds ends with a response that has `usage` with `inputTokens` 12345 and `outputTokens` 950
- **THEN** the last item of the timeline is the row `Done in 1m 02s · 12.3k in · 950 out`

#### Scenario: Summary after an interrupt
- **WHEN** a turn of 8 seconds ends with the stop reason `cancelled`
- **THEN** the last item of the timeline is the one row `Interrupted · 8s`

#### Scenario: Row with input tokens only
- **WHEN** a turn of 190 seconds ends with `max_tokens` and the agent reports 48000 input tokens and no output tokens
- **THEN** the last item of the timeline is the row `Stopped: token limit · 3m 10s · 48.0k in`

#### Scenario: Error with token use
- **WHEN** a turn of 8 seconds ends with the stop reason `error` with the code -32603 and the message `boom`, and the agent reports 950 output tokens
- **THEN** the last item of the timeline is the row `Error -32603: boom · 8s · 950 out`
