## ADDED Requirements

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

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Turn summary
**Reason**: Each turn end now writes one row, with the stop reason, the time and the tokens.
**Migration**: Cite the scenarios of `Note at the turn end` and `Time and tokens of the turn end row`.
