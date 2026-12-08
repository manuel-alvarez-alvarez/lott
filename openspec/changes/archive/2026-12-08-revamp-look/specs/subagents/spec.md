## ADDED Requirements

### Requirement: Act row of a subagent
While the mark of a child session is Working or Needs the user, one dim row SHALL show under its Subagent item, from column 4: the act of the child, by `Act of a turn` of `prompt-turn`.
With each other mark, the item SHALL show no act row.
After the first `idle` state, the item SHALL show the fact ` · <N> tool calls` (or ` · 1 tool call`), dim, after the description, or after the title with no description. N counts the tool calls of the timeline of the child.

#### Scenario: Child that runs a command
- **WHEN** the child `c1` is `running` and its newest open tool call has the kind `execute` and the terminal command `cargo test`
- **THEN** the row under the item of `c1` shows `Running cargo test`, dim, from column 4

#### Scenario: Child that waits for the user
- **WHEN** the child `c1` has the state `requires_action`
- **THEN** the row under the item of `c1` shows `Waiting for you`

#### Scenario: Child with an unknown state
- **WHEN** a replay of the parent has the child `c1` with no state
- **THEN** the item of `c1` has no act row

#### Scenario: Child that ended
- **WHEN** the child `c1` with the title `Explore` and the description `Reads the parser` had 9 tool calls and gets the state `idle`
- **THEN** the item of `c1` shows `Explore · Reads the parser · 9 tool calls`
- **AND** the item has no act row

### Requirement: Duration of a subagent
The Subagent item SHALL show the duration of the child after its state mark, by `Duration format` of `tool-calls`. It SHALL start at the first announcement, on the clock of `lott`, and stop at the first `idle` state.
While the mark is Working or Needs the user, the duration SHALL be the elapsed time in whole seconds.
With the mark State unknown before an `idle` state, and for a child from a replay, the item SHALL show no duration.

#### Scenario: Ended child
- **WHEN** the agent announces the child `c1` at 0 s and sends the state `idle` for `c1` at 62 s
- **THEN** the item of `c1` ends with `○ 1m 02s`

#### Scenario: Running child
- **WHEN** `ui.animations` is false and the child `c1` was announced 5 seconds before and is `running`
- **THEN** the item of `c1` ends with `● 5s`

#### Scenario: Child after the agent exits
- **WHEN** the child `c1` is `running` for 5 seconds and then gets the state `unknown`
- **THEN** the item of `c1` ends with `?` and shows no duration

## MODIFIED Requirements

### Requirement: Subagent item
The first `subagent_update` of a child session SHALL add one Subagent item at the end of the parent timeline. Later updates SHALL change the item in place.
The item SHALL be a row: the Subagent icon in column 1, the title from column 4, and with a description ` · ` and the description as inline Markdown. The state mark and the duration SHALL be at the right edge.
With no title: `Subagent`. Full detail SHALL add one dim line: the last line of the newest agent message of the child.

#### Scenario: Item of a running child
- **WHEN** the icon form is `unicode`, and the agent announces the child `c1` on `s1` with the title `Explore`, the description `Reads the parser` and the state `running`
- **THEN** the last item of the timeline of `s1` shows `◈` in column 1 and `Explore · Reads the parser` from column 4
- **AND** the row ends with `●` and the duration

#### Scenario: Later update does not move the item
- **WHEN** the item of `c1` is before an agent message in the timeline of `s1` and the agent sends a `subagent_update` for `c1` with the state `idle`
- **THEN** the item of `c1` is still before that agent message
- **AND** the item shows `Explore · Reads the parser` and its row has `○` at the right edge

#### Scenario: Preview in full detail
- **WHEN** the transcript of `s1` shows full detail and the child `c1` gets an `agent_message_chunk` with the two lines `Reading` and `Found 3 files`
- **THEN** the item of `c1` shows `Found 3 files` as dim text

#### Scenario: No preview in compact detail
- **WHEN** the transcript of `s1` shows compact detail and the child `c1` gets an `agent_message_chunk` with the text `Found 3 files`
- **THEN** the transcript of `s1` does not show `Found 3 files`

#### Scenario: Child with no description
- **WHEN** the agent announces the child `c1` with the title `Explore`, no description and the state `running`
- **THEN** the item of `c1` shows `Explore` with no ` · ` after it

#### Scenario: Item in ASCII
- **WHEN** `ui.ascii` is true and the agent announces the child `c1` with the title `Explore` and the state `running`
- **THEN** the item of `c1` has `&` in column 1 and ends with `*` and the duration

### Requirement: Child session that stops
After `lott` sends `session/cancel` for a child, `stopping` SHALL show after the title in its item and its row.
`stopping` SHALL show until a new state of the child arrives.
`lott` SHALL NOT change the state of the child by itself. The agent confirms the stop with the state `idle` and the stop reason `cancelled`.
While `stopping` shows, a second stop SHALL send nothing.

#### Scenario: Wait for the agent
- **WHEN** `lott` sent `session/cancel` for the running child `Explore` with no description, and the agent has sent no new state
- **THEN** the item shows `Explore stopping` from column 4 and `●` at the right edge

#### Scenario: Agent confirms the stop
- **WHEN** the agent then sends a `subagent_update` for that child with the state `idle` and the `stopReason` `cancelled`
- **THEN** the item shows `Explore` and `○` at the right edge, with no `stopping`
- **AND** the timeline of the child has the note `Interrupted`

#### Scenario: Second stop
- **WHEN** the item shows `stopping` and the user presses `x` again
- **THEN** `lott` sent `session/cancel` for the child one time in total
