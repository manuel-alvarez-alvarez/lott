# subagents Specification

## Purpose

The subagents capability shows the child sessions that the agent starts for a session: their state, their timelines, their requests and the messages between sessions.

## Requirements

### Requirement: Announcement of a child session
A `subagent_update` on a session SHALL announce or change a child session of that session. That session is the parent.
A `subagent_update` on a child session SHALL announce a child of that child.
The update gives the child session ID. It can also give the title, the description, the cancel permission, the state, the working directory and the additional directories.

#### Scenario: First announcement
- **WHEN** the agent sends a `subagent_update` on the session `s1` with the `sessionId` `c1` and the `title` `Explore`
- **THEN** `c1` is a child session of `s1` with the title `Explore`

#### Scenario: Child of a child
- **WHEN** the agent sends a `subagent_update` on the child session `c1` with the `sessionId` `c2`
- **THEN** `c2` is a child session of `c1`

### Requirement: Fields of an announcement
For each field of a `subagent_update`, `lott` SHALL keep the old value when the update does not give the field.
`lott` SHALL clear the value when the field is `null`, and SHALL replace it when the field has a value.
The cancel permission SHALL be present only while the newest value of `capabilities` has `cancel` as an object.

#### Scenario: Field that the update does not give
- **WHEN** the child `c1` has the title `Explore` and the agent sends a `subagent_update` for `c1` with only the `description` `Reads the parser`
- **THEN** the item of `c1` shows `Explore` and `Reads the parser`

#### Scenario: Field with null
- **WHEN** the child `c1` has the title `Explore` and the agent sends a `subagent_update` for `c1` with `"title": null`
- **THEN** the item of `c1` shows `Subagent`

#### Scenario: Cancel permission goes away
- **WHEN** the child `c1` had `"capabilities": {"cancel": {}}` and the agent sends a `subagent_update` for `c1` with `"capabilities": {}`
- **THEN** `c1` has no cancel permission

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

### Requirement: Timeline of a child session
A child session SHALL have its own timeline, plans, config options and use data.
`lott` SHALL apply each update with the child session ID to the child session.
Such an update SHALL make no item in the timeline of the parent.
An ID of a tool call or of a message SHALL be valid only in its own session.

#### Scenario: Update of a child
- **WHEN** the agent sends a `tool_call` with the title `Read parser.rs` in a `session/update` with the `sessionId` `c1`
- **THEN** the timeline of `c1` has the tool call `Read parser.rs`
- **AND** the timeline of `s1` has no tool call `Read parser.rs`

#### Scenario: Same tool call ID in two sessions
- **WHEN** the parent `s1` and the child `c1` each get a `tool_call` with the `toolCallId` `call_1`, and then `c1` gets a `tool_call_update` for `call_1` with the status `completed`
- **THEN** the tool call of `c1` has the status `completed`
- **AND** the tool call of `s1` does not change

### Requirement: State of a child session
The state mark of a child session SHALL be the mark of the child state table. The symbols are the session marks of the capability `sessions`.
A state that the agent did not give, or gave as `null`, SHALL count as `unknown`.

#### Scenario: Child state table
- **WHEN** the newest state of a child session is the state of a row of this table
- **THEN** the item and the row of the child show the mark of that row

| State | Mark | Symbol | ASCII |
| --- | --- | --- | --- |
| `running` | Working | `●` | `*` |
| `requires_action` | Needs the user | `!` | `!` |
| `idle` with the stop reason `error` | Failed | `✗` | `x` |
| `idle` with a different stop reason or with none | Idle | `○` | `o` |
| `unknown`, `null` or not given | State unknown | `?` | `?` |
| The unknown state `_paused` | Working | `●` | `*` |

### Requirement: Stop reason of a child session
When a child session becomes `idle` with a stop reason, the timeline of the child SHALL get a note.
The note SHALL be the note of the stop reason table of the capability `prompt-turn`.
A second `idle` state with no work between SHALL write no second note.

#### Scenario: Child ends with an error
- **WHEN** the agent sends a `subagent_update` for `c1` with the state `idle`, the `stopReason` `error` and an `error` with the code -32603 and the message `boom`
- **THEN** the timeline of `c1` has the note `Error -32603: boom`

#### Scenario: Child ends with no stop reason
- **WHEN** the agent sends a `subagent_update` for `c1` with the state `idle` and no `stopReason`
- **THEN** the timeline of `c1` gets no note

### Requirement: Child session with an unknown state
While the state of a child session is `unknown`, the status row of its child view SHALL show `State unknown`.
`lott` SHALL NOT change the status of the tool calls of that child.

#### Scenario: Agent loses sight of a child
- **WHEN** the child `c1` has a tool call with the status `in_progress` and the agent sends a `subagent_update` for `c1` with the state `unknown`
- **THEN** the child view of `c1` shows `State unknown`
- **AND** the tool call has the status `in_progress`

### Requirement: Subagents row
While a child of the visible session is not `idle`, the live area SHALL show a row: `Subagents: ` and the counts. A child at each depth SHALL count.
The counts SHALL be `<n> working`, `<n> waiting` and `<n> unknown`, in this order, with `, ` between them.
They SHALL count the children with the mark working, needs the user and state unknown. A count of 0 SHALL NOT show.
When each child is `idle`, the row SHALL NOT show.

#### Scenario: Children that work and wait
- **WHEN** the visible session has two children with the state `running`, one with `requires_action` and one with `idle`
- **THEN** the live area shows `Subagents: 2 working, 1 waiting`

#### Scenario: Child with an unknown state
- **WHEN** the visible session has one child with the state `unknown`
- **THEN** the live area shows `Subagents: 1 unknown`

#### Scenario: All children are idle
- **WHEN** each child of the visible session has the state `idle`
- **THEN** the live area shows no `Subagents` row

### Requirement: Subagent list
The action `subagent.view` SHALL open an overlay with the context `list`. It SHALL have one row for each child session of the visible session.
The rows SHALL be in the order of the announcements. A child of a child SHALL come after its parent, with 2 more columns before the row for each depth.
A row SHALL show the state mark, the title or `Subagent`, and the description.
With no child session, no overlay SHALL open, and the footer message SHALL be `This session has no subagents`.

#### Scenario: List with a child of a child
- **WHEN** the session `s1` has the children `Explore` and `Test`, and `Explore` has the child `Grep`
- **THEN** the rows are `Explore`, `Grep` and `Test`, in this order
- **AND** the row `Grep` starts 2 columns after the row `Explore`

#### Scenario: Session with no child
- **WHEN** the visible session has no child session and the user sends the draft `/subagents`
- **THEN** no overlay opens
- **AND** the footer shows `This session has no subagents`

### Requirement: Open a child view
`list.accept` in the subagent list SHALL close the list and open the child view of the selected child.
In the viewer, `view.open_subagent` on a Subagent item SHALL open the child view of that child.
On a tool call with a content of the type `session`, it SHALL open the child view of that session.
When that session is not a known child, the footer message SHALL be `Subagent not known`.
On each other item, `view.open_subagent` SHALL have no effect.

#### Scenario: Open from the list
- **WHEN** the subagent list is open, the user selects `Explore` and presses `Enter`
- **THEN** the transcript region shows the timeline of the child `Explore`

#### Scenario: Open from a tool call
- **WHEN** the item cursor of the viewer is on a tool call with the content `{"type": "session", "sessionId": "c1"}` and the user presses `o`
- **THEN** the child view of `c1` opens

#### Scenario: Unknown session in a tool call
- **WHEN** the tool call has the content `{"type": "session", "sessionId": "zz"}`, no child has the ID `zz`, and the user presses `o`
- **THEN** no child view opens
- **AND** the footer shows `Subagent not known`

### Requirement: Child view
A child view SHALL show the timeline of the child session in the transcript region. The live area SHALL show the rows of the child session.
The composer rule SHALL stay. One row SHALL replace the composer text rows: `Subagent <title> · read only`, dim, and the fact `<key> back` for `app.interrupt`. With no title, `<title>` SHALL be absent.
The child view SHALL take no text. It SHALL show no slash list and no prompt suggestion.

#### Scenario: Row of the child view
- **WHEN** the configuration changes no key and the child view of the child with the title `Explore` is open
- **THEN** the row under the composer rule shows `Subagent Explore · read only` and ends with `Esc back`
- **AND** the screen shows no composer text row

#### Scenario: Text in a child view
- **WHEN** a child view is open and the user types `/he`
- **THEN** no slash list opens
- **AND** no draft changes

### Requirement: Leave a child view
In a child view with no open overlay or dialog, `app.interrupt` SHALL close the child view. The parent of that child SHALL then show.
It SHALL NOT interrupt a turn.
An action that changes the visible session SHALL close an open child view first.

#### Scenario: Back to the parent
- **WHEN** the child view of `c1` is open, the parent `s1` is `running`, and the user presses `Esc`
- **THEN** the transcript region shows the timeline of `s1`
- **AND** `lott` sends no `session/cancel`

#### Scenario: Back from a child of a child
- **WHEN** the child view of `c2` is open, `c2` is a child of `c1`, and the user presses `Esc`
- **THEN** the child view of `c1` is open

#### Scenario: Next session from a child view
- **WHEN** the child view of a child of `s1` is open, the sessions `s1` and `s2` are live, and the user presses `Alt+.`
- **THEN** the visible session is `s2`
- **AND** no child view is open

### Requirement: Transcript actions in a child view
In a child view, the actions of the capability `transcript` SHALL work on the timeline of the child session.
These are the viewer, the search, the detail, the scroll, the copy and the export.

#### Scenario: Copy in a child view
- **WHEN** the child view of `c1` is open, the last agent message of `c1` is `Found 3 files`, and the user presses `Alt+C`
- **THEN** the clipboard gets `Found 3 files`

#### Scenario: Viewer in a child view
- **WHEN** the child view of `c1` is open and the user presses `F3`
- **THEN** the viewer shows the items of the timeline of `c1`

### Requirement: Actions that are not possible for a child session
For a child session, these actions SHALL NOT be available: `prompt.submit`, `prompt.send_now`, `session.close`, `session.delete`, `session.fork` and `session.rename`.
The reason SHALL be `Not possible for a subagent`.
`lott` MUST NOT send these methods with the ID of a child session: `session/prompt`, `session/close`, `session/delete`, `session/fork`, `session/set_title`, `session/load`, `session/resume`.
The capability `session-config` owns the actions that set a config option.

#### Scenario: Close in a child view
- **WHEN** the child view of `c1` is open and the user presses `Enter` on the row of `session.close` in the command palette
- **THEN** `lott` sends nothing
- **AND** the palette row shows `Not possible for a subagent`

#### Scenario: Fork in a child view
- **WHEN** the agent can fork sessions, the child view of `c1` is open, and the user runs `session.fork`
- **THEN** `lott` sends no `session/fork`
- **AND** the footer shows `Not possible for a subagent`

### Requirement: Child sessions and the live sessions
A child session SHALL NOT have a row in the session list.
A child session SHALL NOT count for `sessions.max_live`.
`session.next`, `session.previous` and `session.next_waiting` SHALL NOT show a child session.

#### Scenario: Session list with a child
- **WHEN** the session `s1` has the child `c1` and the user opens the session list
- **THEN** the list has a row for `s1` and no row for `c1`

#### Scenario: Limit with children
- **WHEN** `sessions.max_live` is 2, the session `s1` is live with 5 children, and the user presses `Ctrl+N`
- **THEN** `lott` sends `session/new`

### Requirement: Requests of a child session
The root session of a child session SHALL be the live session at the top of its chain of parents.
A permission request or a question of a child session SHALL show in the dialog of its root session. It SHALL show also while a child view of that root is open.
The first line of the dialog SHALL be `Subagent <title>`.
`lott` SHALL answer each such request with the choice of the user.
While the request waits, the root session SHALL have the mark needs the user.

#### Scenario: Permission request of a child
- **WHEN** the session `s1` is visible and the agent sends `session/request_permission` with the `sessionId` `c1` of the child `Explore`
- **THEN** the dialog opens with the first line `Subagent Explore`

#### Scenario: Answer for a child
- **WHEN** the user selects the option with the `optionId` `allow` in that dialog
- **THEN** `lott` answers the request with the outcome `selected` and the `optionId` `allow`

#### Scenario: Root session that is not visible
- **WHEN** the session `s2` is visible and a permission request of the child `c1` of `s1` waits
- **THEN** the session list shows `!` for `s1`
- **AND** no dialog shows for that request

### Requirement: Stop a child session
`view.cancel_item` on a Subagent item SHALL stop that child. In the subagent list, `Ctrl+X` SHALL run `subagent.cancel`, which SHALL stop the selected child.
While the child has the cancel permission, `lott` SHALL send `session/cancel` with the child session ID.
`lott` SHALL then close the pending requests of that child with the cancelled outcome.
With no cancel permission, `lott` SHALL send nothing, and the footer message SHALL be `The agent does not let you stop this subagent`.

#### Scenario: Stop a child from the list
- **WHEN** the child `c1` was announced with `"capabilities": {"cancel": {}}` and the user presses `Ctrl+X` on its row
- **THEN** `lott` sends `session/cancel` with the `sessionId` `c1`
- **AND** `lott` sends no `session/cancel` with the ID of the parent

#### Scenario: Stop a child from the viewer
- **WHEN** the item cursor of the viewer is on the Subagent item of `c1`, `c1` has the cancel permission, and the user presses `x`
- **THEN** `lott` sends `session/cancel` with the `sessionId` `c1`

#### Scenario: Child that the user cannot stop
- **WHEN** the child `c1` was announced with no `capabilities` and the user presses `Ctrl+X` on its row
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent does not let you stop this subagent`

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

### Requirement: Interrupt of a parent
An interrupt of the turn of a session SHALL NOT close the pending requests of its child sessions.
A child confirms a cancel with the state `idle` and the stop reason `cancelled`.
`lott` SHALL then close the pending requests of that child with the cancelled outcome.

#### Scenario: Request of a child at the interrupt of the parent
- **WHEN** a permission request of the child `c1` waits and the user interrupts the turn of the parent `s1`
- **THEN** `lott` sends `session/cancel` with the `sessionId` `s1`
- **AND** the request of `c1` still waits

#### Scenario: Child reports the cancel
- **WHEN** the agent then sends a `subagent_update` for `c1` with the state `idle` and the `stopReason` `cancelled`
- **THEN** `lott` answers the request of `c1` with the outcome `cancelled`
- **AND** the dialog closes

### Requirement: Session messages
A `session_message` or a `session_message_chunk` SHALL make or change one Session message item. The key SHALL be the message ID.
The item SHALL be in the timeline of the session of the update.
A `content` list of a `session_message` SHALL replace the content of the item. An empty list or `null` SHALL clear it.
A chunk SHALL add one block at the end of the content.
The item SHALL show its content as Markdown. `lott` MUST NOT show it as a user message.

#### Scenario: Message to a child
- **WHEN** the agent sends a `session_message` in the timeline of `c1` with the `messageId` `m1`, the `senderSessionId` `s1` and the text `Find the parser`
- **THEN** the timeline of `c1` has one Session message item with `Find the parser`
- **AND** the timeline of `c1` has no user message `Find the parser`

#### Scenario: Chunks and a replacement
- **WHEN** the agent sends two `session_message_chunk` updates for `m1` with `Find ` and `it`, and then a `session_message` for `m1` with the content `Stop`
- **THEN** the item shows `Find it` after the chunks
- **AND** the same item shows only `Stop` after the `session_message`

#### Scenario: Chunk before the message
- **WHEN** the agent sends a `session_message_chunk` for the unknown `messageId` `m2`
- **THEN** the timeline gets a new Session message item with the content of the chunk

### Requirement: Label of a session message
A Session message item SHALL have a label. The label SHALL name the sender and the recipient that are not the session of the timeline.
For the sender, the label SHALL be `From <name>`. For the recipient, it SHALL be `To <name>`.
With the two, the label SHALL be `From <name> · To <name>`. With none, the label SHALL be `Session message`.
`<name>` SHALL be the title of the session. With no title, it SHALL be the first 8 characters of the session ID.

#### Scenario: Label table
- **WHEN** a `session_message` in the timeline of the child `c1` has the fields of a row of this table, `s1` has the title `Port race`, and no session has the ID `0123456789abcdef`
- **THEN** the item shows the label of that row

| `senderSessionId` | `recipientSessionId` | Label |
| --- | --- | --- |
| `s1` | `c1` | `From Port race` |
| `c1` | `s1` | `To Port race` |
| `s1` | `0123456789abcdef` | `From Port race · To 01234567` |
| not given | not given | `Session message` |
| `c1` | not given | `Session message` |

### Requirement: Use data of a child session
`lott` SHALL keep the context use and the cost of a child session with that child session.
`lott` MUST NOT add the cost or the context use of a child session to a different session. The cost of a session already has the cost of its children.
A child session with no reported cost SHALL have no cost. It SHALL NOT have the cost 0.

#### Scenario: Cost of a child
- **WHEN** the parent `s1` has the cost 1.00 USD and the child `c1` gets a `usage_update` with the cost 0.25 USD
- **THEN** the footer of `s1` shows `$1.00`
- **AND** the footer of the child view of `c1` shows `$0.25`

#### Scenario: Child with no cost
- **WHEN** the child `c1` gets a `usage_update` with `used` 1000, `size` 10000 and no `cost`
- **THEN** the footer of the child view of `c1` shows `ctx 10%` and no cost

### Requirement: Directories of a child session
The working directory of a child session SHALL be the value of its announcement. With no value, it SHALL be the working directory of its parent.
The additional directories SHALL follow the same rule, apart from the working directory.

#### Scenario: Child takes the directory of the parent
- **WHEN** the parent has the working directory `/work/app` and the child `c1` was announced with no `cwd`
- **THEN** the working directory of `c1` is `/work/app`

#### Scenario: Child with its own directory
- **WHEN** the agent sends a `subagent_update` for `c1` with the `cwd` `/work/lib` and no `additionalDirectories`
- **THEN** the working directory of `c1` is `/work/lib`
- **AND** the additional directories of `c1` are those of its parent

### Requirement: Parent that opens again
When `lott` sends `session/load` or `session/resume` for a parent, each child of it SHALL lose its state and cancel permission.
Each such child SHALL have the state `unknown` until a new announcement gives a state.
`lott` SHALL NOT send `session/cancel` for a child before a new announcement gives the cancel permission.
Before a replay builds the timeline of a parent again, `lott` SHALL drop the child sessions of that parent. The replay makes them again.

#### Scenario: Resume after a restart of the agent
- **WHEN** the child `c1` of `s1` had the state `running` and the cancel permission, and `lott` sends `session/resume` for `s1`
- **THEN** the item of `c1` shows the mark `?`
- **AND** `Ctrl+X` on the row of `c1` in the subagent list sends nothing

#### Scenario: Parent that loads again
- **WHEN** the child `c1` of `s1` has a timeline with the agent message `Found 3 files`, and `lott` sends `session/load` for `s1`
- **THEN** after the replay, the timeline of `c1` has only the items of the replay

#### Scenario: New announcement after the resume
- **WHEN** the agent then sends a `subagent_update` for `c1` with the state `running` and `"capabilities": {"cancel": {}}`
- **THEN** the item of `c1` shows the mark `●`
- **AND** `Ctrl+X` on the row of `c1` in the subagent list sends `session/cancel` with the `sessionId` `c1`

### Requirement: Announcements in a replay
A `subagent_update` that arrives in a replay SHALL make or change its Subagent item.
It SHALL give no state and no cancel permission, as the capabilities `acp-v1` and `acp-v2` define.
The child SHALL have the state `unknown` until an announcement arrives after the replay.

#### Scenario: Replay of a running child
- **WHEN** the replay of `s1` has a `subagent_update` for `c1` with the state `running` and `"capabilities": {"cancel": {}}`
- **THEN** the timeline of `s1` has a Subagent item for `c1` with the mark `?`
- **AND** `c1` has no cancel permission

#### Scenario: Announcement after the replay
- **WHEN** the replay of `s1` ended and the agent then sends a `subagent_update` for `c1` with the state `idle`
- **THEN** the item of `c1` shows the mark `○`

### Requirement: End of a child session with its parent
When a session leaves the live set, each child session of it SHALL go with it. An open child view of such a child SHALL close.
When a session becomes disconnected, each child session of it SHALL lose its cancel permission. Each child state other than `idle` SHALL become `unknown`.
Each tool call of such a child that is not final SHALL get the local status `stopped`. Each pending request of the child SHALL close with no answer.
The timeline of the child SHALL stay.

#### Scenario: Parent closes
- **WHEN** the child view of `c1` is open and its root session `s1` leaves the live set
- **THEN** no child view is open
- **AND** `lott` has no child session `c1`

#### Scenario: Agent exits
- **WHEN** the child `c1` has the state `running` and a tool call with the status `in_progress`, and the agent process exits
- **THEN** the item of `c1` shows the mark `?`
- **AND** the tool call of `c1` has the status `stopped`
- **AND** the child view of `c1` still shows its timeline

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
