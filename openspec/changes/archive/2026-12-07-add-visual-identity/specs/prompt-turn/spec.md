## MODIFIED Requirements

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
This sending row SHALL be the first line of the prompt on the user plane from column 4, with the fact `sending`. It SHALL be above the queue rows.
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

### Requirement: Agent command as a prompt
A draft that is an agent command SHALL follow the rules of this capability with no change.
`lott` SHALL send it in an idle session and SHALL put it in the queue in a busy session.

#### Scenario: Agent command in a busy session
- **WHEN** the agent offers the command `compact`, a turn runs, and the user sends the draft `/compact`
- **THEN** `lott` sends no `session/prompt`
- **AND** the live area shows the queue row `/compact`


### Requirement: Status row
The first row of the live area SHALL be the status row of the visible session.
The row SHALL show the content of the status table for the activity, from column 4. An `idle` session SHALL have no status row.
The spinner SHALL be in column 1. The key of `app.interrupt` SHALL show in the footer hints, by the rule of the capability `status-line`, and not in the status row.

#### Scenario: Status table
- **WHEN** the visible session has the activity of a row of this table and the turn started 12 seconds before
- **THEN** the status row shows the content of that row

| Activity | Status row |
| --- | --- |
| `running` | The spinner and `Working 12s` |
| `requires action` | `Waiting for you` |
| `unknown` | `State unknown` |
| `busy` with the state name `_review` | The spinner and `Working (_review) 12s` |
| `idle` | No row |

#### Scenario: Changed interrupt key
- **WHEN** the configuration has `[keys.global]` with `"app.interrupt" = ["ctrl+q"]` and the visible session is `running`
- **THEN** the footer shows `Ctrl+Q interrupt`
- **AND** the status row does not show `Ctrl+Q`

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
- **WHEN** the status row, a run row with a tool call in progress and a compaction item in progress show at the same time
- **THEN** the three spinners show the same frame in each draw

### Requirement: Queue rows
The live area SHALL show the queue of the visible session in its last rows: one queue row for each of the first 3 queued prompts, oldest first.
A row SHALL be the first line of the prompt text that is not blank, on the user plane from column 4, with the fact `queued`.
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
